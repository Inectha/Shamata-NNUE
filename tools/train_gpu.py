#!/usr/bin/env python3
"""GPU-accelerated NNUE trainer for Shamata NNUE (`SHNN` v1, v2 & v3).

Architectures:
- v1 (`ARCH_ID = 1`): `(768 -> 512)x2 -> 1` (`Chess768`, `SCReLU`, `789,570` B)
- v2 (`ARCH_ID = 2`): `(9216 -> 768)x2 -> 8` (`HalfKAv2-hm`, `12` king-buckets,
  `8` output-buckets, fused factorizers, `14,181,968` B)
- v3 (`ARCH_ID = 3`): `SHNN` v2 core + residual `L2(768 -> 16 -> 1)` +
  stop-gradient root-only `WDL(3)` and `Sharpness(1)` heads (`14,282,128` B)

Features:
- Automatic or forced (`--streaming`) multi-shard `np.memmap` superbatch loader
  with background prefetch thread for `100M+` position datasets on 6 GB VRAM / 16 GB RAM.
- Exact `[-127/64, 127/64]` (and `[-1, 1]` `i8` `L2`) clamping for AVX2/AVX-512 safety.
- Block-wise deterministic validation split (`block_size = 2048`, `[L07]`).
- `.pt` checkpoint save/resume (`--save-ckpt`, `--resume`) + `--grad-accum`.
- Reproducible `<out>.manifest.json` provenance sidecar (SHA-256, git hash, shards,
  bucket stats, `wdl_val_brier`, and `hard_lichess.epd` centipawn sample).
"""

from __future__ import annotations

import argparse
import concurrent.futures
import hashlib
import json
import math
import os
import shutil
import struct
import subprocess
import sys
import time
from dataclasses import dataclass
from pathlib import Path

import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F

MAGIC = b"SHNN"
QA = 255
QB = 64
OUT_WEIGHT_MAX = 127
L2_HIDDEN = 16
L2_INPUT = 768
L2_WEIGHT_MAX = 64
L2_EVAL_MAX = 127
EVAL_SCALE = 400
HEADER_SIZE = 64
BLOCK_SIZE = 2048
PAIR_SCALE = (255.0 * 255.0 / 512.0) / 127.0

# Exact copy of KING_BUCKET_TABLE in src/nnue/v2.rs (own king on files A..D)
KING_BUCKET_TABLE = [
    0, 1, 2, 3,      # Rank 1
    4, 5, 6, 7,      # Rank 2
    8, 8, 9, 9,      # Rank 3
    8, 8, 9, 9,      # Rank 4
    10, 10, 11, 11,  # Rank 5
    10, 10, 11, 11,  # Rank 6
    10, 10, 11, 11,  # Rank 7
    10, 10, 11, 11,  # Rank 8
]


@dataclass(frozen=True)
class ArchConfig:
    name: str
    format_version: int
    arch_id: int
    king_buckets: int
    hl: int
    output_buckets: int
    has_l2: bool = False

    @property
    def input_features(self) -> int:
        return self.king_buckets * 768

    @property
    def base_payload_size(self) -> int:
        return (
            self.input_features * self.hl
            + self.hl
            + self.output_buckets * 2 * self.hl
            + self.output_buckets
        ) * 2

    @property
    def l2_payload_size(self) -> int:
        if not self.has_l2:
            return 0
        ob = self.output_buckets
        return (
            ob * L2_HIDDEN * L2_INPUT        # l2_weights (i8)
            + ob * L2_HIDDEN * 4             # l2_biases (i32)
            + ob * L2_HIDDEN * 2             # l2_eval_weights (i16)
            + ob * 3 * L2_HIDDEN * 2         # wdl_weights (i16)
            + ob * 3 * 2                     # wdl_biases (i16)
            + ob * L2_HIDDEN * 2             # sharpness_weights (i16)
            + ob * 2                         # sharpness_biases (i16)
        )

    @property
    def expected_file_size(self) -> int:
        return HEADER_SIZE + self.base_payload_size + self.l2_payload_size


ARCH_V1 = ArchConfig("v1", 1, 1, 1, 512, 1, False)
ARCH_V2 = ArchConfig("v2", 2, 2, 12, 768, 8, False)
ARCH_V3 = ArchConfig("v3", 3, 3, 12, 768, 8, True)


def build_byte_to_bits(device: torch.device) -> torch.Tensor:
    table = np.zeros((256, 8), dtype=np.uint8)
    for b in range(256):
        for bit in range(8):
            table[b, bit] = (b >> bit) & 1
    return torch.from_numpy(table).to(device)


def build_king_bucket_lut(device: torch.device) -> torch.Tensor:
    return torch.tensor(KING_BUCKET_TABLE, dtype=torch.long, device=device)


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while chunk := f.read(1 << 20):
            h.update(chunk)
    return h.hexdigest()


def git_commit_short() -> str:
    candidates: list[str] = []
    if found := shutil.which("git"):
        candidates.append(found)
    local_app = os.environ.get("LOCALAPPDATA", "")
    if local_app:
        ghd = Path(local_app) / "GitHubDesktop"
        if ghd.is_dir():
            for p in sorted(ghd.glob("app-*/resources/app/git/cmd/git.exe"), reverse=True):
                candidates.append(str(p))
    for git_bin in candidates:
        try:
            out = subprocess.check_output(
                [git_bin, "rev-parse", "--short", "HEAD"], stderr=subprocess.DEVNULL
            )
            return out.decode("ascii").strip()
        except Exception:
            continue
    return "unknown"


def log_bucket_distribution(records: np.ndarray) -> dict[str, object]:
    """Logs pre-epoch-1 sample coverage across output buckets, king buckets, halfmove & FRC."""
    n = len(records)
    popcount_lut = np.array([bin(i).count("1") for i in range(256)], dtype=np.int32)
    out_hist = np.zeros(8, dtype=np.int64)
    king_hist = np.zeros(12, dtype=np.int64)
    hm_low = hm_mid = hm_high = frc_cnt = sharp_nz = 0

    step = 2_000_000
    for s in range(0, n, step):
        chunk = records[s : s + step]
        piece_counts = popcount_lut[chunk[:, :8]].sum(axis=1)
        ob = np.clip((np.maximum(piece_counts - 2, 0)) // 4, 0, 7)
        out_hist += np.bincount(ob, minlength=8)

        stm_ksq = chunk[:, 27].astype(np.int32)
        fl = stm_ksq & 7
        rk = stm_ksq >> 3
        mf = np.where(fl >= 4, fl ^ 7, fl)
        kb_lut = np.array(KING_BUCKET_TABLE, dtype=np.int32)
        king_hist += np.bincount(kb_lut[rk * 4 + mf], minlength=12)

        hm = chunk[:, 29]
        hm_low += int((hm < 24).sum())
        hm_mid += int(((hm >= 24) & (hm < 50)).sum())
        hm_high += int((hm >= 50).sum())
        sharp_nz += int((chunk[:, 30] > 0).sum())
        frc_cnt += int((chunk[:, 31] > 0).sum())

    print("Output-bucket distribution (0=2..5 .. 7=30..32 pcs):")
    print("  " + " | ".join(f"b{i}:{out_hist[i]:,} ({100.0 * out_hist[i] / max(n,1):.1f}%)" for i in range(8)))
    print("STM King-bucket distribution (0..11):")
    print("  " + " | ".join(f"k{i}:{king_hist[i]:,}" for i in range(12)))
    print(
        f"Extra bytes: hm 0..23={hm_low:,} | 24..49={hm_mid:,} | 50+={hm_high:,} | "
        f"sharp>0={sharp_nz:,} ({100.0 * sharp_nz / max(n,1):.1f}%) | "
        f"frc={frc_cnt:,} ({100.0 * frc_cnt / max(n,1):.1f}%)"
    )
    return {
        "output_buckets": [int(x) for x in out_hist],
        "king_buckets": [int(x) for x in king_hist],
        "halfmove_low": hm_low,
        "halfmove_mid": hm_mid,
        "halfmove_high": hm_high,
        "sharpness_nonzero": sharp_nz,
        "frc_records": frc_cnt,
    }


class ShamataNNUE(nn.Module):
    def __init__(self, arch: ArchConfig, seed: int = 0, use_factorizer: bool = True) -> None:
        super().__init__()
        self.arch = arch
        gen = torch.Generator().manual_seed(seed)
        self.use_in_factorizer = use_factorizer and arch.king_buckets > 1
        self.use_out_factorizer = use_factorizer and arch.output_buckets > 1

        if self.use_in_factorizer:
            base_scale = math.sqrt(2.0 / 768) * 0.5
            self.ft_base: nn.Parameter | None = nn.Parameter(
                (torch.rand(768, arch.hl, generator=gen) * 2.0 - 1.0) * base_scale
            )
            self.ft_weights = nn.Parameter(torch.zeros(arch.input_features, arch.hl))
        else:
            self.ft_base = None
            scale = math.sqrt(2.0 / arch.input_features) * 0.5
            self.ft_weights = nn.Parameter(
                (torch.rand(arch.input_features, arch.hl, generator=gen) * 2.0 - 1.0) * scale
            )

        self.ft_bias = nn.Parameter(torch.zeros(arch.hl))

        if self.use_out_factorizer:
            self.out_stm_base: nn.Parameter | None = nn.Parameter(
                (torch.rand(arch.hl, generator=gen) * 2.0 - 1.0) * 0.05
            )
            self.out_ntm_base: nn.Parameter | None = nn.Parameter(
                (torch.rand(arch.hl, generator=gen) * 2.0 - 1.0) * 0.05
            )
            self.out_bias_base: nn.Parameter | None = nn.Parameter(torch.zeros(1))
            self.out_stm = nn.Parameter(torch.zeros(arch.output_buckets, arch.hl))
            self.out_ntm = nn.Parameter(torch.zeros(arch.output_buckets, arch.hl))
            self.out_bias = nn.Parameter(torch.zeros(arch.output_buckets))
        elif arch.output_buckets > 1:
            self.out_stm_base = None
            self.out_ntm_base = None
            self.out_bias_base = None
            self.out_stm = nn.Parameter(
                (torch.rand(arch.output_buckets, arch.hl, generator=gen) * 2.0 - 1.0) * 0.05
            )
            self.out_ntm = nn.Parameter(
                (torch.rand(arch.output_buckets, arch.hl, generator=gen) * 2.0 - 1.0) * 0.05
            )
            self.out_bias = nn.Parameter(torch.zeros(arch.output_buckets))
        else:
            self.out_stm_base = None
            self.out_ntm_base = None
            self.out_bias_base = None
            self.out_stm = nn.Parameter((torch.rand(arch.hl, generator=gen) * 2.0 - 1.0) * 0.05)
            self.out_ntm = nn.Parameter((torch.rand(arch.hl, generator=gen) * 2.0 - 1.0) * 0.05)
            self.out_bias = nn.Parameter(torch.zeros(1))

        if arch.has_l2:
            ob = arch.output_buckets
            self.l2_w = nn.Parameter(
                (torch.rand(ob, L2_HIDDEN, L2_INPUT, generator=gen) * 2.0 - 1.0) * 0.12
            )
            self.l2_b = nn.Parameter(torch.zeros(ob, L2_HIDDEN))
            self.l2_eval_w = nn.Parameter(torch.zeros(ob, L2_HIDDEN))
            self.wdl_w = nn.Parameter(torch.zeros(ob, 3, L2_HIDDEN))
            self.wdl_b = nn.Parameter(torch.zeros(ob, 3))
            self.sharp_w = nn.Parameter(torch.zeros(ob, L2_HIDDEN))
            self.sharp_b = nn.Parameter(torch.zeros(ob))
        else:
            self.l2_w = None
            self.l2_b = None
            self.l2_eval_w = None
            self.wdl_w = None
            self.wdl_b = None
            self.sharp_w = None
            self.sharp_b = None

    def effective_output_weights(self) -> tuple[torch.Tensor, torch.Tensor, torch.Tensor]:
        if self.use_out_factorizer:
            assert self.out_stm_base is not None
            assert self.out_ntm_base is not None
            assert self.out_bias_base is not None
            return (
                self.out_stm_base.unsqueeze(0) + self.out_stm,
                self.out_ntm_base.unsqueeze(0) + self.out_ntm,
                self.out_bias_base + self.out_bias,
            )
        return self.out_stm, self.out_ntm, self.out_bias

    def forward(
        self,
        stm_feats: torch.Tensor,
        ntm_feats: torch.Tensor,
        offsets: torch.Tensor,
        out_buckets: torch.Tensor | None = None,
        skip_ft_delta: bool = False,
        return_heads: bool = False,
    ) -> torch.Tensor | tuple[torch.Tensor, torch.Tensor, torch.Tensor]:
        if skip_ft_delta and self.ft_base is not None:
            acc_stm = (
                F.embedding_bag(stm_feats % 768, self.ft_base, offsets=offsets, mode="sum")
                + self.ft_bias
            )
            acc_ntm = (
                F.embedding_bag(ntm_feats % 768, self.ft_base, offsets=offsets, mode="sum")
                + self.ft_bias
            )
        else:
            acc_stm = (
                F.embedding_bag(stm_feats, self.ft_weights, offsets=offsets, mode="sum")
                + self.ft_bias
            )
            acc_ntm = (
                F.embedding_bag(ntm_feats, self.ft_weights, offsets=offsets, mode="sum")
                + self.ft_bias
            )
            if self.ft_base is not None:
                acc_stm = acc_stm + F.embedding_bag(
                    stm_feats % 768, self.ft_base, offsets=offsets, mode="sum"
                )
                acc_ntm = acc_ntm + F.embedding_bag(
                    ntm_feats % 768, self.ft_base, offsets=offsets, mode="sum"
                )

        c_stm = acc_stm.clamp(0.0, 1.0)
        c_ntm = acc_ntm.clamp(0.0, 1.0)
        act_stm = c_stm.square()
        act_ntm = c_ntm.square()

        w_stm, w_ntm, b_out = self.effective_output_weights()
        if self.arch.output_buckets == 1:
            return act_stm @ w_stm + act_ntm @ w_ntm + b_out

        assert out_buckets is not None
        linear = (act_stm * w_stm[out_buckets]).sum(dim=1) + (
            act_ntm * w_ntm[out_buckets]
        ).sum(dim=1) + b_out[out_buckets]

        if not self.arch.has_l2:
            return linear

        assert (
            self.l2_w is not None
            and self.l2_b is not None
            and self.l2_eval_w is not None
            and self.wdl_w is not None
            and self.wdl_b is not None
            and self.sharp_w is not None
            and self.sharp_b is not None
        )
        half = self.arch.hl // 2
        p_stm = c_stm[:, :half] * c_stm[:, half:]
        p_ntm = c_ntm[:, :half] * c_ntm[:, half:]
        p = torch.cat([p_stm, p_ntm], dim=1) * PAIR_SCALE
        l2_raw = torch.bmm(self.l2_w[out_buckets], p.unsqueeze(2)).squeeze(2) + self.l2_b[out_buckets]
        act = l2_raw.clamp(0.0, 1.0)
        l2_delta = (act.square() * self.l2_eval_w[out_buckets]).sum(dim=1)
        eval_logit = linear + l2_delta

        if not return_heads:
            return eval_logit

        # Strictly stop-gradient auxiliary heads (`act.detach()`) so WDL/sharpness noise
        # never corrupts centipawn evaluation accuracy (`[L12]`).
        act_d = act.detach()
        wdl_logits = (
            torch.bmm(self.wdl_w[out_buckets], act_d.unsqueeze(2)).squeeze(2)
            + self.wdl_b[out_buckets]
        )
        sharp_logit = (self.sharp_w[out_buckets] * act_d).sum(dim=1) + self.sharp_b[out_buckets]
        return eval_logit, wdl_logits, sharp_logit

    @torch.no_grad()
    def clamp_output_weights(self) -> None:
        limit = OUT_WEIGHT_MAX / float(QB)
        if self.use_out_factorizer:
            assert self.out_stm_base is not None and self.out_ntm_base is not None
            self.out_stm_base.clamp_(-limit, limit)
            self.out_ntm_base.clamp_(-limit, limit)
            eff_s = (self.out_stm_base.unsqueeze(0) + self.out_stm).clamp(-limit, limit)
            eff_n = (self.out_ntm_base.unsqueeze(0) + self.out_ntm).clamp(-limit, limit)
            self.out_stm.copy_(eff_s - self.out_stm_base.unsqueeze(0))
            self.out_ntm.copy_(eff_n - self.out_ntm_base.unsqueeze(0))
        else:
            self.out_stm.clamp_(-limit, limit)
            self.out_ntm.clamp_(-limit, limit)

        if self.arch.has_l2:
            assert self.l2_w is not None and self.l2_eval_w is not None
            self.l2_w.clamp_(-1.0, 1.0)
            self.l2_eval_w.clamp_(-L2_EVAL_MAX / float(QB), L2_EVAL_MAX / float(QB))


def open_shards_memmap(paths: list[Path]) -> tuple[list[np.memmap], list[int]]:
    mmaps: list[np.memmap] = []
    counts: list[int] = []
    for p in paths:
        if not p.is_file():
            raise FileNotFoundError(f"Data file not found: {p}")
        size = p.stat().st_size
        if size == 0 or size % 32 != 0:
            raise ValueError(f"File {p} size {size} B is not a positive multiple of 32")
        n = size // 32
        mm = np.memmap(p, dtype=np.uint8, mode="r", shape=(n, 32))
        mmaps.append(mm)
        counts.append(n)
        print(f"Mapped {n:,} positions from {p}")
    return mmaps, counts


def load_bullet_records(paths: list[Path]) -> tuple[np.ndarray, list[int]]:
    counts: list[int] = []
    for p in paths:
        if not p.is_file():
            raise FileNotFoundError(f"Data file not found: {p}")
        size = p.stat().st_size
        if size == 0 or size % 32 != 0:
            raise ValueError(f"File {p} size {size} B is not a positive multiple of 32")
        counts.append(size // 32)
    total_n = sum(counts)
    records = np.empty((total_n, 32), dtype=np.uint8)
    offset = 0
    for p, n in zip(paths, counts):
        buf = np.fromfile(p, dtype=np.uint8, count=n * 32)
        if buf.size != n * 32:
            raise ValueError(f"Short read from {p}")
        records[offset : offset + n] = buf.reshape(n, 32)
        del buf
        offset += n
        print(f"Loaded {n:,} positions from {p}")
    return records, counts


def decode_batch(
    batch_u8: torch.Tensor,
    byte_to_bits: torch.Tensor,
    kb_lut: torch.Tensor,
    arch: ArchConfig,
    wdl_lambda: float,
) -> tuple[torch.Tensor, torch.Tensor, torch.Tensor, torch.Tensor, torch.Tensor, torch.Tensor, torch.Tensor]:
    occ_bytes = batch_u8[:, :8].long()
    bits = byte_to_bits[occ_bytes].reshape(-1, 64)

    sample_idx, sq = torch.nonzero(bits, as_tuple=True)
    counts = bits.sum(dim=1, dtype=torch.long)
    offsets = torch.empty(len(counts), device=batch_u8.device, dtype=torch.long)
    offsets[0] = 0
    if len(counts) > 1:
        offsets[1:] = counts[:-1].cumsum(dim=0)

    k = (bits.cumsum(dim=1, dtype=torch.long) - 1)[sample_idx, sq]
    pcs_bytes = batch_u8[sample_idx, 8 + (k >> 1)]
    nibbles = ((pcs_bytes >> ((k & 1) * 4)) & 0x0F).long()
    rel_color = (nibbles >> 3) & 1
    piece_idx = nibbles & 0x07

    if arch.king_buckets == 1:
        stm_feats = 384 * rel_color + 64 * piece_idx + sq
        ntm_feats = 384 * (rel_color ^ 1) + 64 * piece_idx + (sq ^ 56)
    else:
        stm_ksq = batch_u8[:, 27].long()
        ntm_ksq = batch_u8[:, 28].long()
        stm_file = stm_ksq & 7
        ntm_file = ntm_ksq & 7
        stm_mirror = torch.where(stm_file >= 4, 7, 0)
        ntm_mirror = torch.where(ntm_file >= 4, 7, 0)
        stm_mfile = stm_file ^ stm_mirror
        ntm_mfile = ntm_file ^ ntm_mirror
        stm_bucket = kb_lut[(stm_ksq >> 3) * 4 + stm_mfile]
        ntm_bucket = kb_lut[(ntm_ksq >> 3) * 4 + ntm_mfile]
        stm_feats = (
            stm_bucket[sample_idx] * 768
            + 384 * rel_color
            + 64 * piece_idx
            + (sq ^ stm_mirror[sample_idx])
        )
        ntm_feats = (
            ntm_bucket[sample_idx] * 768
            + 384 * (rel_color ^ 1)
            + 64 * piece_idx
            + ((sq ^ 56) ^ ntm_mirror[sample_idx])
        )

    out_buckets = ((counts - 2).clamp(min=0) // 4).clamp(max=arch.output_buckets - 1)
    score_cp = batch_u8[:, 24:26].contiguous().view(torch.int16).squeeze(1).float()
    result_u8 = batch_u8[:, 26].long().clamp(0, 2)
    game_wdl = result_u8.float() * 0.5
    score_wdl = torch.sigmoid(score_cp / float(EVAL_SCALE))
    target = (1.0 - wdl_lambda) * score_wdl + wdl_lambda * game_wdl
    sharp_target = (batch_u8[:, 30].float() / 64.0).clamp(0.0, 1.0)
    return stm_feats, ntm_feats, offsets, out_buckets, target, result_u8, sharp_target


def load_shnn_into_model(model: ShamataNNUE, path: Path) -> None:
    arch = model.arch
    data = path.read_bytes()
    if len(data) < HEADER_SIZE:
        raise ValueError(f"File {path} too small")
    magic, fmt_ver, arch_id, in_feat, hl_size, out_buckets, qa, qb, eval_scale, _ = struct.unpack(
        "<4sIIIIIHHI32s", data[:HEADER_SIZE]
    )
    if magic != MAGIC:
        raise ValueError(f"Invalid magic {magic!r} in {path}")
    if (qa, qb, eval_scale) != (QA, QB, EVAL_SCALE):
        raise ValueError(f"Quantization mismatch in {path}")
    if (in_feat, hl_size, out_buckets) != (arch.input_features, arch.hl, arch.output_buckets):
        raise ValueError(f"Dimension mismatch in {path}")

    allow_v2_upgrade = arch.name == "v3" and fmt_ver == 2 and arch_id == 2
    if not allow_v2_upgrade and (fmt_ver != arch.format_version or arch_id != arch.arch_id):
        raise ValueError(f"Format mismatch in {path}: got v{fmt_ver}/a{arch_id}")

    expected_len = ARCH_V2.expected_file_size if allow_v2_upgrade else arch.expected_file_size
    if len(data) != expected_len:
        raise ValueError(f"Size mismatch in {path}: got {len(data)}, expected {expected_len}")

    base_end = HEADER_SIZE + arch.base_payload_size
    payload = np.frombuffer(data[HEADER_SIZE:base_end], dtype="<i2")
    n_ft = arch.input_features * arch.hl
    ft_w = payload[:n_ft].reshape(arch.input_features, arch.hl).astype(np.float32) / float(QA)
    off = n_ft
    ft_b = payload[off : off + arch.hl].astype(np.float32) / float(QA)
    off += arch.hl

    dev = model.ft_weights.device
    with torch.no_grad():
        if model.ft_base is not None:
            ft_base_np = ft_w.reshape(arch.king_buckets, 768, arch.hl).mean(axis=0)
            ft_delta_np = ft_w - np.tile(ft_base_np, (arch.king_buckets, 1))
            model.ft_base.copy_(torch.from_numpy(ft_base_np).to(dev))
            model.ft_weights.copy_(torch.from_numpy(ft_delta_np).to(dev))
        else:
            model.ft_weights.copy_(torch.from_numpy(ft_w).to(dev))
        model.ft_bias.copy_(torch.from_numpy(ft_b).to(dev))

        if arch.output_buckets == 1:
            model.out_stm.copy_(torch.from_numpy(payload[off : off + arch.hl].astype(np.float32) / float(QB)).to(dev))
            off += arch.hl
            model.out_ntm.copy_(torch.from_numpy(payload[off : off + arch.hl].astype(np.float32) / float(QB)).to(dev))
            off += arch.hl
            model.out_bias.copy_(torch.from_numpy(payload[off : off + 1].astype(np.float32) / float(QA * QB)).to(dev))
        else:
            out_s = np.zeros((arch.output_buckets, arch.hl), dtype=np.float32)
            out_n = np.zeros((arch.output_buckets, arch.hl), dtype=np.float32)
            for b in range(arch.output_buckets):
                out_s[b] = payload[off : off + arch.hl].astype(np.float32) / float(QB)
                off += arch.hl
                out_n[b] = payload[off : off + arch.hl].astype(np.float32) / float(QB)
                off += arch.hl
            out_b = payload[off : off + arch.output_buckets].astype(np.float32) / float(QA * QB)
            if model.use_out_factorizer:
                assert (
                    model.out_stm_base is not None
                    and model.out_ntm_base is not None
                    and model.out_bias_base is not None
                )
                sb = out_s.mean(axis=0)
                nb = out_n.mean(axis=0)
                bb = np.array([out_b.mean()], dtype=np.float32)
                model.out_stm_base.copy_(torch.from_numpy(sb).to(dev))
                model.out_ntm_base.copy_(torch.from_numpy(nb).to(dev))
                model.out_bias_base.copy_(torch.from_numpy(bb).to(dev))
                model.out_stm.copy_(torch.from_numpy(out_s - sb[None, :]).to(dev))
                model.out_ntm.copy_(torch.from_numpy(out_n - nb[None, :]).to(dev))
                model.out_bias.copy_(torch.from_numpy(out_b - bb).to(dev))
            else:
                model.out_stm.copy_(torch.from_numpy(out_s).to(dev))
                model.out_ntm.copy_(torch.from_numpy(out_n).to(dev))
                model.out_bias.copy_(torch.from_numpy(out_b).to(dev))

        if arch.has_l2 and not allow_v2_upgrade:
            assert (
                model.l2_w is not None
                and model.l2_b is not None
                and model.l2_eval_w is not None
                and model.wdl_w is not None
                and model.wdl_b is not None
                and model.sharp_w is not None
                and model.sharp_b is not None
            )
            cur = base_end
            ob = arch.output_buckets
            sz = ob * L2_HIDDEN * L2_INPUT
            model.l2_w.copy_(torch.from_numpy(np.frombuffer(data[cur : cur + sz], dtype="<i1").reshape(ob, L2_HIDDEN, L2_INPUT).astype(np.float32) / 64.0).to(dev))
            cur += sz
            sz = ob * L2_HIDDEN * 4
            model.l2_b.copy_(torch.from_numpy(np.frombuffer(data[cur : cur + sz], dtype="<i4").reshape(ob, L2_HIDDEN).astype(np.float32) / (127.0 * 64.0)).to(dev))
            cur += sz
            sz = ob * L2_HIDDEN * 2
            model.l2_eval_w.copy_(torch.from_numpy(np.frombuffer(data[cur : cur + sz], dtype="<i2").reshape(ob, L2_HIDDEN).astype(np.float32) / float(QB)).to(dev))
            cur += sz
            sz = ob * 3 * L2_HIDDEN * 2
            model.wdl_w.copy_(torch.from_numpy(np.frombuffer(data[cur : cur + sz], dtype="<i2").reshape(ob, 3, L2_HIDDEN).astype(np.float32) / 64.0).to(dev))
            cur += sz
            sz = ob * 3 * 2
            model.wdl_b.copy_(torch.from_numpy(np.frombuffer(data[cur : cur + sz], dtype="<i2").reshape(ob, 3).astype(np.float32) / 64.0).to(dev))
            cur += sz
            sz = ob * L2_HIDDEN * 2
            model.sharp_w.copy_(torch.from_numpy(np.frombuffer(data[cur : cur + sz], dtype="<i2").reshape(ob, L2_HIDDEN).astype(np.float32) / 64.0).to(dev))
            cur += sz
            sz = ob * 2
            model.sharp_b.copy_(torch.from_numpy(np.frombuffer(data[cur : cur + sz], dtype="<i2").reshape(ob).astype(np.float32) / 64.0).to(dev))
        elif allow_v2_upgrade:
            print("Upgraded SHNN v2 weights into SHNN v3 (zero-initialized residual L2 eval & heads)")


def export_shnn(
    state: dict[str, torch.Tensor], arch: ArchConfig, out_path: Path, net_name: str
) -> None:
    name_bytes = net_name.encode("utf-8")[:32]
    header = struct.pack(
        "<4sIIIIIHHI32s",
        MAGIC,
        arch.format_version,
        arch.arch_id,
        arch.input_features,
        arch.hl,
        arch.output_buckets,
        QA,
        QB,
        EVAL_SCALE,
        name_bytes.ljust(32, b"\x00"),
    )
    ft_raw = state["ft_weights"].cpu().numpy()
    if "ft_base" in state:
        ft_raw = ft_raw + np.tile(state["ft_base"].cpu().numpy(), (arch.king_buckets, 1))
    ft_w = np.rint(ft_raw * QA).clip(-32768, 32767).astype("<i2")
    ft_b = np.rint(state["ft_bias"].cpu().numpy() * QA).clip(-32768, 32767).astype("<i2")

    out_s_raw = state["out_stm"].cpu().numpy()
    out_n_raw = state["out_ntm"].cpu().numpy()
    out_b_raw = state["out_bias"].cpu().numpy()
    if "out_stm_base" in state:
        out_s_raw = out_s_raw + state["out_stm_base"].cpu().numpy()[None, :]
        out_n_raw = out_n_raw + state["out_ntm_base"].cpu().numpy()[None, :]
        out_b_raw = out_b_raw + state["out_bias_base"].cpu().numpy()

    out_s = np.rint(out_s_raw * QB).clip(-OUT_WEIGHT_MAX, OUT_WEIGHT_MAX).astype("<i2")
    out_n = np.rint(out_n_raw * QB).clip(-OUT_WEIGHT_MAX, OUT_WEIGHT_MAX).astype("<i2")
    out_b = np.rint(out_b_raw * (QA * QB)).clip(-32768, 32767).astype("<i2")

    out_path.parent.mkdir(parents=True, exist_ok=True)
    with open(out_path, "wb") as f:
        f.write(header)
        f.write(ft_w.tobytes())
        f.write(ft_b.tobytes())
        if arch.output_buckets == 1:
            f.write(out_s.tobytes())
            f.write(out_n.tobytes())
        else:
            for b in range(arch.output_buckets):
                f.write(out_s[b].tobytes())
                f.write(out_n[b].tobytes())
        f.write(out_b.tobytes())

        if arch.has_l2:
            l2_w = np.rint(state["l2_w"].cpu().numpy() * 64.0).clip(-L2_WEIGHT_MAX, L2_WEIGHT_MAX).astype("<i1")
            l2_b = np.rint(state["l2_b"].cpu().numpy() * (127.0 * 64.0)).clip(-2_147_483_648, 2_147_483_647).astype("<i4")
            l2_ew = np.rint(state["l2_eval_w"].cpu().numpy() * float(QB)).clip(-L2_EVAL_MAX, L2_EVAL_MAX).astype("<i2")
            wdl_w = np.rint(state["wdl_w"].cpu().numpy() * 64.0).clip(-32768, 32767).astype("<i2")
            wdl_b = np.rint(state["wdl_b"].cpu().numpy() * 64.0).clip(-32768, 32767).astype("<i2")
            sh_w = np.rint(state["sharp_w"].cpu().numpy() * 64.0).clip(-32768, 32767).astype("<i2")
            sh_b = np.rint(state["sharp_b"].cpu().numpy() * 64.0).clip(-32768, 32767).astype("<i2")
            f.write(l2_w.tobytes())
            f.write(l2_b.tobytes())
            f.write(l2_ew.tobytes())
            f.write(wdl_w.tobytes())
            f.write(wdl_b.tobytes())
            f.write(sh_w.tobytes())
            f.write(sh_b.tobytes())

    actual_size = out_path.stat().st_size
    if actual_size != arch.expected_file_size:
        raise RuntimeError(f"Unexpected size {actual_size} != {arch.expected_file_size}")


def parse_args() -> argparse.Namespace:
    p = argparse.ArgumentParser(description="Shamata NNUE GPU Trainer (SHNN v1/v2/v3)")
    p.add_argument("--arch", choices=["v1", "v2", "v3"], default="v2")
    p.add_argument("--data", nargs="+", type=Path, required=True)
    p.add_argument("--out", type=Path, default=Path("nets/shnn-gpu.nnue"))
    p.add_argument("--name", type=str, default="shamata-gpu")
    p.add_argument("--epochs", type=int, default=6)
    p.add_argument("--batch-size", type=int, default=16384)
    p.add_argument("--grad-accum", type=int, default=1)
    p.add_argument("--lr", type=float, default=0.001)
    p.add_argument("--wdl-lambda", type=float, default=0.0)
    p.add_argument("--wdl-lambda-end", type=float, default=None,
                   help="Optional linear step-level annealing target for wdl-lambda during training")
    p.add_argument("--val-wdl-lambda", type=float, default=0.0,
                   help="Fixed wdl-lambda used for validation loss (keeps val_loss apples-to-apples)")
    p.add_argument("--weight-decay", type=float, default=1e-3)
    p.add_argument("--val-frac", type=float, default=0.05)
    p.add_argument("--init", type=Path, default=None)
    p.add_argument("--loss", choices=["mse", "power26", "bce"], default="power26")
    p.add_argument("--lr-schedule", choices=["cosine", "linear", "wsd"], default="cosine")
    p.add_argument("--swa-epochs", type=int, default=0,
                   help="Average model weights across the final N epochs (Stochastic Weight Averaging)")
    p.add_argument("--no-factorizer", action="store_true", default=False)
    p.add_argument("--freeze-base", action="store_true", default=False,
                   help="Freeze SHNN v2 base (L1 + linear skip) and train only v3 L2 + auxiliary heads")
    p.add_argument("--bucket-wd", type=float, default=1.0)
    p.add_argument("--bucket-lr-scale", type=float, default=0.25)
    p.add_argument("--bucket-eps", type=float, default=2e-5)
    p.add_argument("--out-bucket-wd", type=float, default=1e-2)
    p.add_argument("--base-lr-scale", type=float, default=1.0)
    p.add_argument("--streaming", action="store_true", default=False)
    p.add_argument("--superbatch-size", type=int, default=2_097_152)
    p.add_argument("--max-steps", type=int, default=0, help="Stop after N batches per epoch (smoke test)")
    p.add_argument("--save-ckpt", type=Path, default=None)
    p.add_argument("--resume", type=Path, default=None)
    p.add_argument("--eval-only", action="store_true", default=False)
    p.add_argument("--seed", type=int, default=42)
    return p.parse_args()


def evaluate_val(
    model: ShamataNNUE,
    val_arr: np.ndarray | torch.Tensor,
    byte_to_bits: torch.Tensor,
    kb_lut: torch.Tensor,
    arch: ArchConfig,
    wdl_lambda: float,
    loss_name: str,
    batch_size: int,
    preload_gpu: bool,
    pinned_buf: torch.Tensor | None,
    device: torch.device,
    skip_ft_delta: bool = False,
) -> tuple[float, float]:
    model.eval()
    val_n = len(val_arr)
    loss_sum = 0.0
    brier_sum = 0.0
    with torch.no_grad():
        for start in range(0, val_n, batch_size):
            end = min(start + batch_size, val_n)
            if preload_gpu:
                batch = val_arr[start:end]
            else:
                assert pinned_buf is not None
                n_b = end - start
                np_b = np.asarray(val_arr[start:end])
                pinned_buf[:n_b].copy_(torch.from_numpy(np_b))
                batch = pinned_buf[:n_b].to(device, non_blocking=True)
            stm_f, ntm_f, offsets, out_b, target, res_u8, _ = decode_batch(
                batch, byte_to_bits, kb_lut, arch, wdl_lambda
            )
            if arch.has_l2:
                logits, wdl_logits, _ = model(
                    stm_f, ntm_f, offsets, out_b, skip_ft_delta=skip_ft_delta, return_heads=True
                )
                probs = F.softmax(wdl_logits, dim=1)
                onehot = F.one_hot(res_u8, num_classes=3).float()
                brier_sum += (probs - onehot).square().sum().item()
            else:
                logits = model(stm_f, ntm_f, offsets, out_b, skip_ft_delta=skip_ft_delta)
            if loss_name == "bce":
                loss_sum += F.binary_cross_entropy_with_logits(logits, target, reduction="sum").item()
            elif loss_name == "power26":
                loss_sum += (torch.sigmoid(logits) - target).abs().pow(2.6).sum().item()
            else:
                loss_sum += F.mse_loss(torch.sigmoid(logits), target, reduction="sum").item()
    return loss_sum / max(val_n, 1), (brier_sum / max(val_n, 1) if arch.has_l2 else 0.0)


def read_block_chunk(
    mmaps: list[np.memmap],
    blocks: list[tuple[int, int, int]],
    rng: np.random.Generator,
) -> np.ndarray:
    total = sum(bl for _, _, bl in blocks)
    buf = np.empty((total, 32), dtype=np.uint8)
    off = 0
    for si, bs, bl in blocks:
        buf[off : off + bl] = mmaps[si][bs : bs + bl]
        off += bl
    perm = rng.permutation(total)
    return buf[perm]


def eval_hard_lichess_probe(out_path: Path) -> dict[str, int]:
    epd = Path("data/hard_lichess.epd")
    exe = Path("target/release/shamata.exe")
    if not epd.is_file() or not exe.is_file():
        return {}
    sample: dict[str, int] = {}
    try:
        lines = [ln.strip() for ln in epd.read_text(encoding="utf-8", errors="ignore").splitlines() if ln.strip() and not ln.startswith("#")]
        for ln in lines[:6]:
            fen = " ".join(ln.split()[:6])
            r = subprocess.run(
                [str(exe), "eval", "--eval-file", str(out_path), fen],
                capture_output=True, text=True, timeout=5,
            )
            if r.returncode == 0 and "eval_cp=" in r.stdout:
                tok = [t for t in r.stdout.split() if t.startswith("eval_cp=")]
                if tok:
                    sample[fen[:32]] = int(tok[0].split("=", 1)[1])
    except Exception:
        return {}
    return sample


def compute_wsd_lr(base_lr: float, progress: float) -> float:
    """Warmup-Stable-Decay schedule: 5% warmup, 70% plateau, 25% cosine decay."""
    if progress < 0.05:
        return base_lr * (0.1 + 0.9 * (progress / 0.05))
    if progress < 0.75:
        return base_lr
    d = (progress - 0.75) / 0.25
    return base_lr * (0.01 + 0.99 * 0.5 * (1.0 + math.cos(math.pi * d)))


def main() -> int:
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(line_buffering=True)
    args = parse_args()
    arch = ARCH_V3 if args.arch == "v3" else (ARCH_V2 if args.arch == "v2" else ARCH_V1)

    if not torch.cuda.is_available():
        print("ERROR: CUDA is not available.", file=sys.stderr)
        return 1

    device = torch.device("cuda")
    print(f"Using GPU: {torch.cuda.get_device_name(0)} (PyTorch {torch.__version__}, CUDA {torch.version.cuda})")
    print(f"Arch: SHNN {arch.name} (id={arch.arch_id}, file={arch.expected_file_size:,} B)")

    torch.manual_seed(args.seed)
    np.random.seed(args.seed)

    sizes = [p.stat().st_size // 32 for p in args.data if p.is_file()]
    total_est = sum(sizes)
    use_streaming = args.streaming or total_est > 65_000_000

    bucket_stats: dict[str, object] = {}
    shard_meta: list[dict[str, object]] = []

    if use_streaming:
        mmaps, counts = open_shards_memmap(args.data)
        total_n = sum(counts)
        for p, n in zip(args.data, counts):
            shard_meta.append({"path": str(p), "records": n})

        all_blocks: list[tuple[int, int, int]] = []
        for si, cnt in enumerate(counts):
            for s in range(0, cnt, BLOCK_SIZE):
                all_blocks.append((si, s, min(BLOCK_SIZE, cnt - s)))
        rng_split = np.random.default_rng(args.seed)
        order = rng_split.permutation(len(all_blocks))
        val_block_cnt = max(1, min(int(round(len(all_blocks) * args.val_frac)), 200_000 // BLOCK_SIZE))
        if len(all_blocks) > 1:
            val_block_cnt = min(val_block_cnt, len(all_blocks) - 1)
        val_blocks = [all_blocks[i] for i in order[:val_block_cnt]]
        train_blocks = [all_blocks[i] for i in order[val_block_cnt:]] or list(val_blocks)
        val_n = sum(bl for _, _, bl in val_blocks)
        train_n = sum(bl for _, _, bl in train_blocks)
        val_arr_np = np.empty((val_n, 32), dtype=np.uint8)
        off = 0
        for si, bs, bl in val_blocks:
            val_arr_np[off : off + bl] = mmaps[si][bs : bs + bl]
            off += bl
        preload_gpu = False
        pinned_buf = torch.empty((args.batch_size, 32), dtype=torch.uint8, pin_memory=True)
        train_data = None
        val_data = val_arr_np
        print(f"STREAMING mmap mode: total={total_n:,} | train={train_n:,} ({len(train_blocks):,} blocks) | val={val_n:,}")
    else:
        records, counts = load_bullet_records(args.data)
        total_n = len(records)
        for p, n in zip(args.data, counts):
            shard_meta.append({"path": str(p), "records": n})
        bucket_stats = log_bucket_distribution(records)
        if total_n > BLOCK_SIZE * 4 and args.val_frac > 0.0:
            n_blocks = (total_n + BLOCK_SIZE - 1) // BLOCK_SIZE
            block_perm = np.random.default_rng(args.seed).permutation(n_blocks)
            val_blocks_n = max(1, min(int(round(n_blocks * args.val_frac)), 200_000 // BLOCK_SIZE))
            val_mask = np.zeros(n_blocks, dtype=bool)
            val_mask[block_perm[:val_blocks_n]] = True
            idx_all = np.arange(total_n, dtype=np.int64)
            is_val = val_mask[idx_all // BLOCK_SIZE]
            val_idx = idx_all[is_val]
            train_idx = idx_all[~is_val]
        else:
            perm = np.random.default_rng(args.seed).permutation(total_n)
            val_n_tmp = min(max(int(total_n * args.val_frac), 1), 200_000) if total_n > 100 else 0
            val_idx = perm[:val_n_tmp]
            train_idx = perm[val_n_tmp:]
        val_n = len(val_idx)
        train_n = len(train_idx)
        vram_bytes = total_n * 32
        preload_gpu = vram_bytes <= 2_600_000_000
        if preload_gpu:
            val_data = torch.from_numpy(records[val_idx].copy()).to(device) if val_n > 0 else None
            train_data = torch.from_numpy(records[train_idx].copy()).to(device)
            pinned_buf = None
            del records
            print(f"Preloaded dataset into VRAM ({vram_bytes / (1024**2):.1f} MiB)")
        else:
            val_data = records[val_idx].copy() if val_n > 0 else None
            train_data = records[train_idx].copy()
            pinned_buf = torch.empty((args.batch_size, 32), dtype=torch.uint8, pin_memory=True)
            del records
            print(f"RAM-backed dataset ({vram_bytes / (1024**2):.1f} MiB) with pinned staging buffer")

    byte_to_bits = build_byte_to_bits(device)
    kb_lut = build_king_bucket_lut(device)
    model = ShamataNNUE(arch, seed=args.seed, use_factorizer=not args.no_factorizer).to(device)
    if args.init is not None:
        load_shnn_into_model(model, args.init)
        print(f"Initialized weights from {args.init}")

    base_params: list[nn.Parameter] = []
    out_delta_params: list[nn.Parameter] = []
    delta_params: list[nn.Parameter] = []
    no_wd_params: list[nn.Parameter] = [model.ft_bias]
    skip_ft_delta = False

    if model.ft_base is not None:
        base_params.append(model.ft_base)
        if args.bucket_lr_scale == 0.0:
            model.ft_weights.requires_grad_(False)
            skip_ft_delta = not bool(torch.any(model.ft_weights != 0).item())
        else:
            delta_params.append(model.ft_weights)
    else:
        base_params.append(model.ft_weights)

    if model.use_out_factorizer:
        assert model.out_stm_base is not None and model.out_ntm_base is not None and model.out_bias_base is not None
        base_params.extend([model.out_stm_base, model.out_ntm_base])
        out_delta_params.extend([model.out_stm, model.out_ntm])
        no_wd_params.extend([model.out_bias_base, model.out_bias])
    else:
        base_params.extend([model.out_stm, model.out_ntm])
        no_wd_params.append(model.out_bias)

    if args.freeze_base:
        if not arch.has_l2:
            print("ERROR: --freeze-base requires --arch v3.", file=sys.stderr)
            return 1
        for p in base_params + out_delta_params + delta_params + no_wd_params:
            p.requires_grad_(False)
        base_params = []
        out_delta_params = []
        delta_params = []
        no_wd_params = []
        print("Frozen v2 base (L1 + linear skip); training only v3 L2 + WDL/Sharpness heads")

    if arch.has_l2:
        assert (
            model.l2_w is not None and model.l2_b is not None and model.l2_eval_w is not None
            and model.wdl_w is not None and model.wdl_b is not None
            and model.sharp_w is not None and model.sharp_b is not None
        )
        base_params.extend([model.l2_w, model.l2_eval_w, model.wdl_w, model.sharp_w])
        no_wd_params.extend([model.l2_b, model.wdl_b, model.sharp_b])

    param_groups: list[dict[str, object]] = []
    if args.base_lr_scale > 0.0:
        if base_params:
            param_groups.append({"params": [p for p in base_params if p.requires_grad], "weight_decay": args.weight_decay, "lr_scale": args.base_lr_scale})
        if no_wd_params:
            param_groups.append({"params": [p for p in no_wd_params if p.requires_grad], "weight_decay": 0.0, "lr_scale": args.base_lr_scale})
        if out_delta_params:
            param_groups.append({"params": [p for p in out_delta_params if p.requires_grad], "weight_decay": args.out_bucket_wd, "lr_scale": args.base_lr_scale})
    if delta_params:
        param_groups.append({"params": [p for p in delta_params if p.requires_grad], "weight_decay": args.bucket_wd, "lr_scale": args.bucket_lr_scale, "eps": args.bucket_eps})
    param_groups = [pg for pg in param_groups if pg["params"]]

    optimizer = torch.optim.AdamW(param_groups, lr=args.lr)
    start_epoch = 0
    best_val_loss = float("inf")
    best_val_brier = 0.0
    best_state = {k: v.detach().clone() for k, v in model.state_dict().items()}

    if args.resume is not None and args.resume.is_file():
        ckpt = torch.load(args.resume, map_location=device, weights_only=False)
        model.load_state_dict(ckpt["model"])
        optimizer.load_state_dict(ckpt["optimizer"])
        start_epoch = int(ckpt["epoch"]) + 1
        best_val_loss = float(ckpt.get("best_val_loss", float("inf")))
        best_val_brier = float(ckpt.get("best_val_brier", 0.0))
        best_state = ckpt.get("best_state", best_state)
        print(f"Resumed from {args.resume} at epoch {start_epoch} (best_val={best_val_loss:.6f})")

    if val_data is not None and (args.init is not None or args.eval_only):
        init_val, init_brier = evaluate_val(
            model, val_data, byte_to_bits, kb_lut, arch, args.val_wdl_lambda, args.loss,
            args.batch_size, preload_gpu, pinned_buf, device, skip_ft_delta=skip_ft_delta,
        )
        print(f"Init val_loss={init_val:.6f} | wdl_brier={init_brier:.6f}")
        if args.init is not None and start_epoch == 0:
            best_val_loss = init_val
            best_val_brier = init_brier
        if args.eval_only:
            return 0

    train_start = time.perf_counter()
    blocks_per_sb = max(1, args.superbatch_size // BLOCK_SIZE)
    est_steps_per_epoch = max(1, math.ceil(train_n / args.batch_size))
    if args.max_steps > 0:
        est_steps_per_epoch = min(est_steps_per_epoch, args.max_steps)
    total_planned_steps = max(1, args.epochs * est_steps_per_epoch)
    global_step = start_epoch * est_steps_per_epoch
    use_step_schedule = (args.lr_schedule == "wsd") or (args.wdl_lambda_end is not None)
    wdl_end = args.wdl_lambda if args.wdl_lambda_end is None else args.wdl_lambda_end
    swa_sum: dict[str, torch.Tensor] | None = None
    swa_n = 0

    for epoch in range(start_epoch, args.epochs):
        ep_start = time.perf_counter()
        if args.lr_schedule == "cosine":
            progress = epoch / max(args.epochs - 1, 1)
            lr = args.lr * (0.01 + 0.99 * 0.5 * (1.0 + math.cos(math.pi * progress)))
        elif args.lr_schedule == "wsd":
            progress = global_step / max(total_planned_steps - 1, 1)
            lr = compute_wsd_lr(args.lr, progress)
        else:
            progress = epoch / max(args.epochs, 1)
            lr = args.lr * (1.0 - 0.9 * progress)
        for pg in optimizer.param_groups:
            pg["lr"] = lr * pg.get("lr_scale", 1.0)
        cur_wdl = args.wdl_lambda + (wdl_end - args.wdl_lambda) * (
            global_step / max(total_planned_steps - 1, 1)
        )

        model.train()
        train_loss_sum = 0.0
        seen = 0
        steps = 0
        optimizer.zero_grad(set_to_none=True)

        if use_streaming:
            rng_ep = np.random.default_rng(args.seed + 1000 + epoch)
            b_perm = rng_ep.permutation(len(train_blocks))
            sb_slices = [
                [train_blocks[i] for i in b_perm[s : s + blocks_per_sb]]
                for s in range(0, len(b_perm), blocks_per_sb)
            ]
            with concurrent.futures.ThreadPoolExecutor(max_workers=1) as pool:
                fut = pool.submit(read_block_chunk, mmaps, sb_slices[0], np.random.default_rng(args.seed + 2000 + epoch))
                for sbi in range(len(sb_slices)):
                    sb_np = fut.result()
                    if sbi + 1 < len(sb_slices):
                        fut = pool.submit(
                            read_block_chunk,
                            mmaps,
                            sb_slices[sbi + 1],
                            np.random.default_rng(args.seed + 2000 + epoch + (sbi + 1) * 97),
                        )
                    for start in range(0, len(sb_np), args.batch_size):
                        end = min(start + args.batch_size, len(sb_np))
                        n_b = end - start
                        if use_step_schedule:
                            step_p = min(1.0, global_step / max(total_planned_steps - 1, 1))
                            if args.lr_schedule == "wsd":
                                lr = compute_wsd_lr(args.lr, step_p)
                                for pg in optimizer.param_groups:
                                    pg["lr"] = lr * pg.get("lr_scale", 1.0)
                            cur_wdl = args.wdl_lambda + (wdl_end - args.wdl_lambda) * step_p
                        assert pinned_buf is not None
                        pinned_buf[:n_b].copy_(torch.from_numpy(sb_np[start:end]))
                        batch = pinned_buf[:n_b].to(device, non_blocking=True)
                        stm_f, ntm_f, offsets, out_b, target, res_u8, sharp_t = decode_batch(
                            batch, byte_to_bits, kb_lut, arch, cur_wdl
                        )
                        if arch.has_l2:
                            logits, wdl_logits, sharp_logit = model(stm_f, ntm_f, offsets, out_b, skip_ft_delta=skip_ft_delta, return_heads=True)
                            pred = torch.sigmoid(logits)
                            ev_loss = F.binary_cross_entropy_with_logits(logits, target) if args.loss == "bce" else (
                                (pred - target).abs().pow(2.6).mean() if args.loss == "power26" else F.mse_loss(pred, target)
                            )
                            wdl_loss = F.cross_entropy(wdl_logits, res_u8)
                            sharp_loss = F.mse_loss(torch.sigmoid(sharp_logit), sharp_t)
                            loss = ev_loss + wdl_loss + sharp_loss
                            train_loss_sum += ev_loss.item() * n_b
                        else:
                            logits = model(stm_f, ntm_f, offsets, out_b, skip_ft_delta=skip_ft_delta)
                            pred = torch.sigmoid(logits)
                            loss = F.binary_cross_entropy_with_logits(logits, target) if args.loss == "bce" else (
                                (pred - target).abs().pow(2.6).mean() if args.loss == "power26" else F.mse_loss(pred, target)
                            )
                            train_loss_sum += loss.item() * n_b
                        (loss / args.grad_accum).backward()
                        steps += 1
                        global_step += 1
                        seen += n_b
                        if steps % args.grad_accum == 0:
                            optimizer.step()
                            model.clamp_output_weights()
                            optimizer.zero_grad(set_to_none=True)
                        if args.max_steps > 0 and steps >= args.max_steps:
                            break
                    del sb_np
                    if args.max_steps > 0 and steps >= args.max_steps:
                        break
        else:
            assert train_data is not None
            ep_perm = (
                torch.from_numpy(np.random.default_rng(args.seed + 1000 + epoch).permutation(train_n).astype(np.int32)).to(device)
                if preload_gpu
                else np.random.default_rng(args.seed + 1000 + epoch).permutation(train_n)
            )
            for start in range(0, train_n, args.batch_size):
                end = min(start + args.batch_size, train_n)
                n_b = end - start
                if use_step_schedule:
                    step_p = min(1.0, global_step / max(total_planned_steps - 1, 1))
                    if args.lr_schedule == "wsd":
                        lr = compute_wsd_lr(args.lr, step_p)
                        for pg in optimizer.param_groups:
                            pg["lr"] = lr * pg.get("lr_scale", 1.0)
                    cur_wdl = args.wdl_lambda + (wdl_end - args.wdl_lambda) * step_p
                if preload_gpu:
                    batch = train_data[ep_perm[start:end].long()]
                else:
                    assert pinned_buf is not None
                    np_b = train_data[ep_perm[start:end]]
                    pinned_buf[:n_b].copy_(torch.from_numpy(np_b))
                    batch = pinned_buf[:n_b].to(device, non_blocking=True)
                stm_f, ntm_f, offsets, out_b, target, res_u8, sharp_t = decode_batch(
                    batch, byte_to_bits, kb_lut, arch, cur_wdl
                )
                if arch.has_l2:
                    logits, wdl_logits, sharp_logit = model(stm_f, ntm_f, offsets, out_b, skip_ft_delta=skip_ft_delta, return_heads=True)
                    pred = torch.sigmoid(logits)
                    ev_loss = F.binary_cross_entropy_with_logits(logits, target) if args.loss == "bce" else (
                        (pred - target).abs().pow(2.6).mean() if args.loss == "power26" else F.mse_loss(pred, target)
                    )
                    wdl_loss = F.cross_entropy(wdl_logits, res_u8)
                    sharp_loss = F.mse_loss(torch.sigmoid(sharp_logit), sharp_t)
                    loss = ev_loss + wdl_loss + sharp_loss
                    train_loss_sum += ev_loss.item() * n_b
                else:
                    logits = model(stm_f, ntm_f, offsets, out_b, skip_ft_delta=skip_ft_delta)
                    pred = torch.sigmoid(logits)
                    loss = F.binary_cross_entropy_with_logits(logits, target) if args.loss == "bce" else (
                        (pred - target).abs().pow(2.6).mean() if args.loss == "power26" else F.mse_loss(pred, target)
                    )
                    train_loss_sum += loss.item() * n_b
                (loss / args.grad_accum).backward()
                steps += 1
                global_step += 1
                seen += n_b
                if steps % args.grad_accum == 0:
                    optimizer.step()
                    model.clamp_output_weights()
                    optimizer.zero_grad(set_to_none=True)
                if args.max_steps > 0 and steps >= args.max_steps:
                    break

        if steps % args.grad_accum != 0:
            optimizer.step()
            model.clamp_output_weights()
            optimizer.zero_grad(set_to_none=True)

        if args.swa_epochs > 0 and epoch >= args.epochs - args.swa_epochs:
            cur_sd = model.state_dict()
            if swa_sum is None:
                swa_sum = {k: v.detach().cpu().float() for k, v in cur_sd.items()}
            else:
                for k, v in cur_sd.items():
                    swa_sum[k].add_(v.detach().cpu().float())
            swa_n += 1

        train_loss = train_loss_sum / max(seen, 1)
        val_loss, val_brier = (
            evaluate_val(
                model, val_data, byte_to_bits, kb_lut, arch, args.val_wdl_lambda, args.loss,
                args.batch_size, preload_gpu, pinned_buf, device, skip_ft_delta=skip_ft_delta,
            )
            if val_data is not None
            else (train_loss, 0.0)
        )
        marker = ""
        if val_loss < best_val_loss:
            best_val_loss = val_loss
            best_val_brier = val_brier
            best_state = {k: v.detach().clone() for k, v in model.state_dict().items()}
            marker = " *"

        if args.save_ckpt is not None:
            args.save_ckpt.parent.mkdir(parents=True, exist_ok=True)
            torch.save(
                {
                    "epoch": epoch,
                    "model": model.state_dict(),
                    "optimizer": optimizer.state_dict(),
                    "best_val_loss": best_val_loss,
                    "best_val_brier": best_val_brier,
                    "best_state": best_state,
                },
                args.save_ckpt,
            )

        torch.cuda.synchronize()
        ep_dt = time.perf_counter() - ep_start
        print(
            f"Epoch {epoch + 1:2d}/{args.epochs} | lr={lr:.5f} | wdl={cur_wdl:.3f} | train_loss={train_loss:.6f} | "
            f"val_loss={val_loss:.6f} | brier={val_brier:.5f} | {ep_dt:.2f}s "
            f"({seen / max(ep_dt, 1e-6) / 1e6:.2f}M pos/s){marker}"
        )

    export_state = best_state
    export_val = best_val_loss
    export_brier = best_val_brier
    export_kind = "best_single"
    alt_state: dict[str, torch.Tensor] | None = None
    alt_kind = ""
    swa_val = None
    if swa_n > 0 and swa_sum is not None:
        swa_state = {
            k: (v / float(swa_n)).to(dtype=best_state[k].dtype, device=best_state[k].device)
            for k, v in swa_sum.items()
        }
        model.load_state_dict(swa_state)
        model.clamp_output_weights()
        swa_state = {k: v.detach().clone() for k, v in model.state_dict().items()}
        if val_data is not None:
            swa_val, swa_brier = evaluate_val(
                model, val_data, byte_to_bits, kb_lut, arch, args.val_wdl_lambda, args.loss,
                args.batch_size, preload_gpu, pinned_buf, device, skip_ft_delta=skip_ft_delta,
            )
            print(f"SWA ({swa_n} ep) val_loss={swa_val:.6f} vs best_single val_loss={best_val_loss:.6f}")
            if swa_val < best_val_loss:
                export_state = swa_state
                export_val = swa_val
                export_brier = swa_brier
                export_kind = f"swa_{swa_n}ep"
                alt_state = best_state
                alt_kind = "best_single"
            else:
                alt_state = swa_state
                alt_kind = f"swa_{swa_n}ep"
        else:
            export_state = swa_state
            export_kind = f"swa_{swa_n}ep"
            alt_state = best_state
            alt_kind = "best_single"

    export_shnn(export_state, arch, args.out, args.name)
    if alt_state is not None:
        alt_path = args.out.with_name(f"{args.out.stem}_alt{args.out.suffix}")
        export_shnn(alt_state, arch, alt_path, args.name)
        print(f"Saved runner-up ({alt_kind}) -> {alt_path}")
    out_sha = sha256_file(args.out)
    manifest = {
        "net_name": args.name,
        "arch": f"SHNN-{arch.name}",
        "arch_id": arch.arch_id,
        "file": str(args.out),
        "file_size": arch.expected_file_size,
        "sha256": out_sha,
        "git_commit": git_commit_short(),
        "seed": args.seed,
        "streaming": use_streaming,
        "lr_schedule": args.lr_schedule,
        "swa_epochs": args.swa_epochs,
        "wdl_lambda_start": args.wdl_lambda,
        "wdl_lambda_end": wdl_end,
        "val_wdl_lambda": args.val_wdl_lambda,
        "selected_checkpoint": export_kind,
        "swa_val_loss": None if swa_val is None else float(swa_val),
        "best_single_val_loss": float(best_val_loss),
        "shards": shard_meta,
        "total_positions": int(total_n),
        "best_val_loss": float(export_val),
        "wdl_val_brier": float(export_brier),
        "bucket_counts": bucket_stats,
        "hard_lichess_sample_cp": eval_hard_lichess_probe(args.out),
    }
    manifest_path = args.out.with_name(f"{args.out.name}.manifest.json")
    manifest_path.write_text(json.dumps(manifest, indent=2), encoding="utf-8")
    total_dt = time.perf_counter() - train_start
    print(
        f"Done in {total_dt:.2f}s! selected={export_kind} val={export_val:.6f} -> {args.out} "
        f"(sha256={out_sha[:12]}..., manifest={manifest_path})"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
