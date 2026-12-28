#!/usr/bin/env python3
"""GPU-accelerated NNUE trainer for Shamata NNUE (SHNN v1 & v2).

Architectures:
- v1 (`ARCH_ID = 1`): `(768 -> 512)x2 -> 1` (`Chess768`, `SCReLU`, `789,570` bytes)
- v2 (`ARCH_ID = 2`): `(9216 -> 768)x2 -> 8` (`HalfKAv2-hm`, `12` king-buckets,
  `8` material output-buckets, `SCReLU`, fused input + output factorizers,
  `14,181,968` bytes)

Reads 32-byte BulletRecord .bin streams produced by `datagen`, trains on CUDA
using PyTorch, enforces `[-127/64, 127/64]` clamping on the **fused effective**
output weights for AVX2 overflow safety (`[L04]`), uses block-wise train/val
splitting (`block_size = 2048`, `[L07]`), and logs per-bucket sample counts.
"""

from __future__ import annotations

import argparse
import math
import struct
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
EVAL_SCALE = 400
HEADER_SIZE = 64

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

    @property
    def input_features(self) -> int:
        return self.king_buckets * 768

    @property
    def expected_file_size(self) -> int:
        return HEADER_SIZE + (
            self.input_features * self.hl
            + self.hl
            + self.output_buckets * 2 * self.hl
            + self.output_buckets
        ) * 2


ARCH_V1 = ArchConfig("v1", 1, 1, 1, 512, 1)
ARCH_V2 = ArchConfig("v2", 2, 2, 12, 768, 8)


def build_byte_to_bits(device: torch.device) -> torch.Tensor:
    table = np.zeros((256, 8), dtype=np.uint8)
    for b in range(256):
        for bit in range(8):
            table[b, bit] = (b >> bit) & 1
    return torch.from_numpy(table).to(device)


def build_king_bucket_lut(device: torch.device) -> torch.Tensor:
    return torch.tensor(KING_BUCKET_TABLE, dtype=torch.long, device=device)


def log_bucket_distribution(records: np.ndarray) -> None:
    """Logs pre-epoch-1 sample coverage across output buckets (0..7) and king buckets (0..11)."""
    n = len(records)
    # Count set bits in occ (bytes 0..8)
    occ = records[:, :8]
    popcount_lut = np.array([bin(i).count("1") for i in range(256)], dtype=np.int32)
    piece_counts = popcount_lut[occ].sum(axis=1)
    out_buckets = np.clip((np.maximum(piece_counts - 2, 0)) // 4, 0, 7)
    out_hist = np.bincount(out_buckets, minlength=8)

    stm_ksq = records[:, 27].astype(np.int32)
    file = stm_ksq & 7
    rank = stm_ksq >> 3
    m_file = np.where(file >= 4, file ^ 7, file)
    kb_lut = np.array(KING_BUCKET_TABLE, dtype=np.int32)
    king_buckets = kb_lut[rank * 4 + m_file]
    king_hist = np.bincount(king_buckets, minlength=12)

    print("Output-bucket distribution (0=2..5 .. 7=30..32 pcs):")
    print("  " + " | ".join(f"b{i}:{out_hist[i]:,} ({100.0 * out_hist[i] / max(n,1):.1f}%)" for i in range(8)))
    print("STM King-bucket distribution (0..11):")
    print("  " + " | ".join(f"k{i}:{king_hist[i]:,}" for i in range(12)))

    hm = records[:, 29].astype(np.int32)
    hm_low = int((hm < 24).sum())
    hm_mid = int(((hm >= 24) & (hm < 50)).sum())
    hm_high = int((hm >= 50).sum())
    print(
        f"Halfmove distribution (byte 29): "
        f"0..23:{hm_low:,} ({100.0 * hm_low / max(n,1):.2f}%) | "
        f"24..49:{hm_mid:,} ({100.0 * hm_mid / max(n,1):.2f}%) | "
        f"50+:{hm_high:,} ({100.0 * hm_high / max(n,1):.2f}%)"
    )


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
            ft_w = (torch.rand(arch.input_features, arch.hl, generator=gen) * 2.0 - 1.0) * scale
            self.ft_weights = nn.Parameter(ft_w)

        self.ft_bias = nn.Parameter(torch.zeros(arch.hl))

        if self.use_out_factorizer:
            out_s_base = (torch.rand(arch.hl, generator=gen) * 2.0 - 1.0) * 0.05
            out_n_base = (torch.rand(arch.hl, generator=gen) * 2.0 - 1.0) * 0.05
            self.out_stm_base: nn.Parameter | None = nn.Parameter(out_s_base)
            self.out_ntm_base: nn.Parameter | None = nn.Parameter(out_n_base)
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
    ) -> torch.Tensor:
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
        act_stm = acc_stm.clamp(0.0, 1.0).square()
        act_ntm = acc_ntm.clamp(0.0, 1.0).square()

        w_stm, w_ntm, b_out = self.effective_output_weights()
        if self.arch.output_buckets == 1:
            return act_stm @ w_stm + act_ntm @ w_ntm + b_out

        assert out_buckets is not None
        ws = w_stm[out_buckets]
        wn = w_ntm[out_buckets]
        bo = b_out[out_buckets]
        return (act_stm * ws).sum(dim=1) + (act_ntm * wn).sum(dim=1) + bo

    @torch.no_grad()
    def clamp_output_weights(self) -> None:
        """Enforces [-127/64, 127/64] on the fused effective output weights (`[L04]`)."""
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


def load_bullet_records(paths: list[Path]) -> np.ndarray:
    counts: list[int] = []
    for p in paths:
        if not p.is_file():
            raise FileNotFoundError(f"Data file not found: {p}")
        size = p.stat().st_size
        if size == 0 or size % 32 != 0:
            raise ValueError(
                f"File {p} has size {size} bytes, which is not a positive multiple of 32"
            )
        counts.append(size // 32)

    total_n = sum(counts)
    records = np.empty((total_n, 32), dtype=np.uint8)
    offset = 0
    for p, n in zip(paths, counts):
        with open(p, "rb") as f:
            buf = np.fromfile(f, dtype=np.uint8, count=n * 32)
        if buf.size != n * 32:
            raise ValueError(f"Short read from {p}: got {buf.size} bytes, expected {n * 32}")
        records[offset : offset + n] = buf.reshape(n, 32)
        del buf
        offset += n
        print(f"Loaded {n:,} positions from {p}")
    return records


def decode_batch(
    batch_u8: torch.Tensor,
    byte_to_bits: torch.Tensor,
    kb_lut: torch.Tensor,
    arch: ArchConfig,
    wdl_lambda: float,
) -> tuple[torch.Tensor, torch.Tensor, torch.Tensor, torch.Tensor, torch.Tensor]:
    """Decode a batch of 32-byte BulletRecords on GPU."""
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
    result_u8 = batch_u8[:, 26]
    game_wdl = torch.where(
        result_u8 == 2,
        1.0,
        torch.where(result_u8 == 1, 0.5, 0.0),
    )
    score_wdl = torch.sigmoid(score_cp / float(EVAL_SCALE))
    target = (1.0 - wdl_lambda) * score_wdl + wdl_lambda * game_wdl

    return stm_feats, ntm_feats, offsets, out_buckets, target


def load_shnn_into_model(model: ShamataNNUE, path: Path) -> None:
    arch = model.arch
    data = path.read_bytes()
    if len(data) < HEADER_SIZE:
        raise ValueError(
            f"File {path} too small ({len(data)} B < {HEADER_SIZE} B SHNN header)"
        )
    magic, fmt_ver, arch_id, in_feat, hl_size, out_buckets, qa, qb, eval_scale, _ = (
        struct.unpack("<4sIIIIIHHI32s", data[:HEADER_SIZE])
    )
    if magic != MAGIC:
        raise ValueError(f"Invalid magic {magic!r} in {path}")
    if fmt_ver != arch.format_version:
        raise ValueError(
            f"Format version mismatch in {path}: got {fmt_ver}, expected {arch.format_version}"
        )
    if arch_id != arch.arch_id:
        raise ValueError(
            f"Arch ID mismatch in {path}: got {arch_id}, expected {arch.arch_id}"
        )
    if (in_feat, hl_size, out_buckets) != (arch.input_features, arch.hl, arch.output_buckets):
        raise ValueError(
            f"Dimension mismatch in {path}: got ({in_feat}, {hl_size}, {out_buckets}), "
            f"expected ({arch.input_features}, {arch.hl}, {arch.output_buckets})"
        )
    if (qa, qb, eval_scale) != (QA, QB, EVAL_SCALE):
        raise ValueError(
            f"Quantization mismatch in {path}: got (QA={qa}, QB={qb}, SCALE={eval_scale}), "
            f"expected (QA={QA}, QB={QB}, SCALE={EVAL_SCALE})"
        )
    if len(data) != arch.expected_file_size:
        raise ValueError(
            f"Expected {arch.expected_file_size} bytes in {path}, got {len(data)}"
        )
    payload = np.frombuffer(data[HEADER_SIZE:], dtype="<i2")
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
            out_s = payload[off : off + arch.hl].astype(np.float32) / float(QB)
            off += arch.hl
            out_n = payload[off : off + arch.hl].astype(np.float32) / float(QB)
            off += arch.hl
            out_b = payload[off : off + 1].astype(np.float32) / float(QA * QB)
            model.out_stm.copy_(torch.from_numpy(out_s).to(dev))
            model.out_ntm.copy_(torch.from_numpy(out_n).to(dev))
            model.out_bias.copy_(torch.from_numpy(out_b).to(dev))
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
                out_s_base_np = out_s.mean(axis=0)
                out_n_base_np = out_n.mean(axis=0)
                out_b_base_np = np.array([out_b.mean()], dtype=np.float32)
                model.out_stm_base.copy_(torch.from_numpy(out_s_base_np).to(dev))
                model.out_ntm_base.copy_(torch.from_numpy(out_n_base_np).to(dev))
                model.out_bias_base.copy_(torch.from_numpy(out_b_base_np).to(dev))
                model.out_stm.copy_(torch.from_numpy(out_s - out_s_base_np[None, :]).to(dev))
                model.out_ntm.copy_(torch.from_numpy(out_n - out_n_base_np[None, :]).to(dev))
                model.out_bias.copy_(torch.from_numpy(out_b - out_b_base_np).to(dev))
            else:
                model.out_stm.copy_(torch.from_numpy(out_s).to(dev))
                model.out_ntm.copy_(torch.from_numpy(out_n).to(dev))
                model.out_bias.copy_(torch.from_numpy(out_b).to(dev))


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
    assert len(header) == HEADER_SIZE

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

    actual_size = out_path.stat().st_size
    if actual_size != arch.expected_file_size:
        raise RuntimeError(
            f"Exported {out_path} has unexpected size {actual_size} != {arch.expected_file_size}"
        )


def parse_args() -> argparse.Namespace:
    p = argparse.ArgumentParser(description="Shamata NNUE GPU Trainer (PyTorch CUDA)")
    p.add_argument(
        "--arch",
        choices=["v1", "v2"],
        default="v1",
        help="Network architecture: v1 (Chess768 512x2->1) or v2 (HalfKAv2-hm 768x2->8)",
    )
    p.add_argument(
        "--data",
        nargs="+",
        type=Path,
        required=True,
        help="One or more 32-byte BulletRecord .bin files",
    )
    p.add_argument(
        "--out",
        type=Path,
        default=Path("nets/shnn-gpu.nnue"),
        help="Output SHNN .nnue path",
    )
    p.add_argument("--name", type=str, default="shamata-gpu-v1", help="Network name (32B)")
    p.add_argument("--epochs", type=int, default=6, help="Number of training epochs")
    p.add_argument("--batch-size", type=int, default=4096, help="Mini-batch size")
    p.add_argument("--lr", type=float, default=0.002, help="Initial AdamW learning rate")
    p.add_argument("--wdl-lambda", type=float, default=0.35, help="0=eval .. 1=WDL")
    p.add_argument("--weight-decay", type=float, default=1e-3, help="AdamW weight decay")
    p.add_argument("--val-frac", type=float, default=0.05, help="Validation split fraction")
    p.add_argument("--init", type=Path, default=None, help="Optional .nnue to initialize from")
    p.add_argument(
        "--loss",
        choices=["mse", "power26", "bce"],
        default="power26",
        help="Loss function: power26 (bullet standard), mse, or bce",
    )
    p.add_argument(
        "--lr-schedule",
        choices=["cosine", "linear"],
        default="cosine",
        help="Learning rate decay schedule",
    )
    p.add_argument(
        "--no-factorizer",
        action="store_true",
        default=False,
        help="Disable shared virtual factorizers for SHNN v2",
    )
    p.add_argument(
        "--bucket-wd",
        type=float,
        default=1e-2,
        help="AdamW weight decay for per-bucket residual weights when factorizer is enabled",
    )
    p.add_argument(
        "--bucket-lr-scale",
        type=float,
        default=0.20,
        help="LR multiplier for per-bucket residual weights when factorizer is enabled",
    )
    p.add_argument(
        "--bucket-eps",
        type=float,
        default=1e-5,
        help="AdamW eps for sparse king-bucket ft_weights residuals (frequency-adaptive shrinkage)",
    )
    p.add_argument(
        "--out-bucket-wd",
        type=float,
        default=1e-2,
        help="AdamW weight decay for 8-bucket output layer residuals",
    )
    p.add_argument(
        "--base-lr-scale",
        type=float,
        default=1.0,
        help="LR multiplier for shared base_params, out_delta_params, and biases (0.0 freezes base)",
    )
    p.add_argument(
        "--eval-only",
        action="store_true",
        default=False,
        help="Evaluate --init network on validation split and exit without training",
    )
    p.add_argument("--seed", type=int, default=42, help="Random seed")
    return p.parse_args()


def evaluate_val_loss(
    model: ShamataNNUE,
    val_data: torch.Tensor,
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
) -> float:
    model.eval()
    val_n = len(val_data)
    val_loss_sum = 0.0
    with torch.no_grad():
        for start in range(0, val_n, batch_size):
            batch = val_data[start : start + batch_size]
            if not preload_gpu:
                assert pinned_buf is not None
                n_b = len(batch)
                pinned_buf[:n_b].copy_(batch)
                batch = pinned_buf[:n_b].to(device, non_blocking=True)
            stm_f, ntm_f, offsets, out_b, target = decode_batch(
                batch, byte_to_bits, kb_lut, arch, wdl_lambda
            )
            logits = model(stm_f, ntm_f, offsets, out_b, skip_ft_delta=skip_ft_delta)
            if loss_name == "bce":
                val_loss_sum += F.binary_cross_entropy_with_logits(
                    logits, target, reduction="sum"
                ).item()
            elif loss_name == "power26":
                pred = torch.sigmoid(logits)
                val_loss_sum += (pred - target).abs().pow(2.6).sum().item()
            else:
                pred = torch.sigmoid(logits)
                val_loss_sum += F.mse_loss(pred, target, reduction="sum").item()
    return val_loss_sum / val_n


def main() -> int:
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(line_buffering=True)
    args = parse_args()
    arch = ARCH_V2 if args.arch == "v2" else ARCH_V1

    if not torch.cuda.is_available():
        print("ERROR: CUDA is not available in this Python environment.", file=sys.stderr)
        return 1

    device = torch.device("cuda")
    gpu_name = torch.cuda.get_device_name(0)
    print(f"Using GPU: {gpu_name} (PyTorch {torch.__version__}, CUDA {torch.version.cuda})")
    print(
        f"Arch: SHNN {arch.name} (id={arch.arch_id}, {arch.input_features} -> {arch.hl}x2 -> {arch.output_buckets}, "
        f"file={arch.expected_file_size:,} B)"
    )

    torch.manual_seed(args.seed)
    np.random.seed(args.seed)

    records = load_bullet_records(args.data)
    total_n = len(records)
    log_bucket_distribution(records)

    # Block-wise deterministic shuffle (block_size=2048) to prevent game-correlated train/val leakage
    block_size = 2048
    if total_n > block_size * 4 and args.val_frac > 0.0:
        n_blocks = (total_n + block_size - 1) // block_size
        block_perm = np.random.default_rng(args.seed).permutation(n_blocks)
        val_blocks = max(1, min(int(round(n_blocks * args.val_frac)), 200_000 // block_size))
        val_mask = np.zeros(n_blocks, dtype=bool)
        val_mask[block_perm[:val_blocks]] = True
        idx_all = np.arange(total_n, dtype=np.int64)
        is_val = val_mask[idx_all // block_size]
        val_idx = idx_all[is_val]
        train_idx = idx_all[~is_val]
    else:
        perm = np.random.default_rng(args.seed).permutation(total_n)
        val_n_tmp = min(max(int(total_n * args.val_frac), 1), 200_000) if total_n > 100 else 0
        val_idx = perm[:val_n_tmp]
        train_idx = perm[val_n_tmp:]
    val_n = len(val_idx)
    train_n = len(train_idx)

    print(f"Total: {total_n:,} | Train: {train_n:,} | Val: {val_n:,}")

    vram_bytes = train_n * 32 + val_n * 32
    preload_gpu = vram_bytes <= 2_600_000_000
    pinned_buf: torch.Tensor | None = None
    if preload_gpu:
        val_arr = records[val_idx].copy() if val_n > 0 else None
        train_arr = records[train_idx].copy()
        del records
        train_data = torch.from_numpy(train_arr).to(device)
        val_data = torch.from_numpy(val_arr).to(device) if val_arr is not None else None
        del train_arr, val_arr
        print(f"Preloaded dataset into VRAM ({vram_bytes / (1024**2):.1f} MiB)")
    else:
        val_arr = records[val_idx].copy() if val_n > 0 else None
        train_arr = records[train_idx].copy()
        del records
        train_data = torch.from_numpy(train_arr)
        val_data = torch.from_numpy(val_arr) if val_arr is not None else None
        pinned_buf = torch.empty((args.batch_size, 32), dtype=torch.uint8, pin_memory=True)
        print(
            f"Streaming dataset from pageable RAM ({vram_bytes / (1024**2):.1f} MiB) "
            f"via {args.batch_size * 32 / 1024:.0f} KiB pinned staging buffer"
        )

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
        assert (
            model.out_stm_base is not None
            and model.out_ntm_base is not None
            and model.out_bias_base is not None
        )
        base_params.extend([model.out_stm_base, model.out_ntm_base])
        out_delta_params.extend([model.out_stm, model.out_ntm])
        no_wd_params.extend([model.out_bias_base, model.out_bias])
        print(
            f"Factorizers: input Chess768 + output shared base (wd={args.weight_decay}, lr_scale={args.base_lr_scale}), "
            f"out_delta (wd={args.out_bucket_wd}, lr_scale={args.base_lr_scale}), "
            f"ft_delta (wd={args.bucket_wd}, lr_scale={args.bucket_lr_scale}, eps={args.bucket_eps}, "
            f"skip_ft_delta={skip_ft_delta})"
        )
    else:
        base_params.extend([model.out_stm, model.out_ntm])
        no_wd_params.append(model.out_bias)

    param_groups: list[dict[str, object]] = []
    if args.base_lr_scale == 0.0:
        for p in base_params + no_wd_params + out_delta_params:
            p.requires_grad_(False)
    else:
        param_groups.append(
            {"params": base_params, "weight_decay": args.weight_decay, "lr_scale": args.base_lr_scale}
        )
        param_groups.append(
            {"params": no_wd_params, "weight_decay": 0.0, "lr_scale": args.base_lr_scale}
        )
        if out_delta_params:
            param_groups.append(
                {
                    "params": out_delta_params,
                    "weight_decay": args.out_bucket_wd,
                    "lr_scale": args.base_lr_scale,
                }
            )
    if delta_params:
        param_groups.append(
            {
                "params": delta_params,
                "weight_decay": args.bucket_wd,
                "lr_scale": args.bucket_lr_scale,
                "eps": args.bucket_eps,
            }
        )

    best_val_loss = float("inf")
    best_state = {k: v.detach().clone() for k, v in model.state_dict().items()}

    if val_data is not None and (args.init is not None or args.eval_only):
        init_val = evaluate_val_loss(
            model,
            val_data,
            byte_to_bits,
            kb_lut,
            arch,
            args.wdl_lambda,
            args.loss,
            args.batch_size,
            preload_gpu,
            pinned_buf,
            device,
            skip_ft_delta=skip_ft_delta,
        )
        print(f"Init val_loss={init_val:.6f} (wdl_lambda={args.wdl_lambda:.2f})")
        best_val_loss = init_val
        if args.eval_only:
            return 0
    elif args.eval_only:
        print("ERROR: --eval-only requires a non-empty validation split.", file=sys.stderr)
        return 1

    if not param_groups:
        print("ERROR: all parameter groups are frozen (--base-lr-scale 0.0 with no ft_delta).", file=sys.stderr)
        return 1
    optimizer = torch.optim.AdamW(param_groups, lr=args.lr)
    train_start = time.perf_counter()

    for epoch in range(args.epochs):
        ep_start = time.perf_counter()
        if args.lr_schedule == "cosine":
            progress = epoch / max(args.epochs - 1, 1)
            lr = args.lr * (0.01 + 0.99 * 0.5 * (1.0 + math.cos(math.pi * progress)))
        else:
            progress = epoch / max(args.epochs, 1)
            lr = args.lr * (1.0 - 0.9 * progress)
        for pg in optimizer.param_groups:
            pg["lr"] = lr * pg.get("lr_scale", 1.0)

        model.train()
        ep_perm = (
            torch.from_numpy(
                np.random.default_rng(args.seed + 1000 + epoch)
                .permutation(train_n)
                .astype(np.int32)
            ).to(device)
            if preload_gpu
            else torch.randperm(train_n)
        )

        train_loss_sum = 0.0
        for start in range(0, train_n, args.batch_size):
            idx = (
                ep_perm[start : start + args.batch_size].long()
                if preload_gpu
                else ep_perm[start : start + args.batch_size]
            )
            batch = train_data[idx]
            if not preload_gpu:
                assert pinned_buf is not None
                n_b = len(batch)
                pinned_buf[:n_b].copy_(batch)
                batch = pinned_buf[:n_b].to(device, non_blocking=True)

            stm_f, ntm_f, offsets, out_b, target = decode_batch(
                batch, byte_to_bits, kb_lut, arch, args.wdl_lambda
            )
            optimizer.zero_grad(set_to_none=True)
            logits = model(stm_f, ntm_f, offsets, out_b, skip_ft_delta=skip_ft_delta)
            if args.loss == "bce":
                loss = F.binary_cross_entropy_with_logits(logits, target)
            elif args.loss == "power26":
                pred = torch.sigmoid(logits)
                loss = (pred - target).abs().pow(2.6).mean()
            else:
                pred = torch.sigmoid(logits)
                loss = F.mse_loss(pred, target)
            loss.backward()
            optimizer.step()
            model.clamp_output_weights()

            train_loss_sum += loss.item() * len(batch)

        del ep_perm
        train_loss = train_loss_sum / train_n

        val_loss = train_loss
        if val_data is not None:
            val_loss = evaluate_val_loss(
                model,
                val_data,
                byte_to_bits,
                kb_lut,
                arch,
                args.wdl_lambda,
                args.loss,
                args.batch_size,
                preload_gpu,
                pinned_buf,
                device,
                skip_ft_delta=skip_ft_delta,
            )

        if val_loss < best_val_loss:
            best_val_loss = val_loss
            best_state = {k: v.detach().clone() for k, v in model.state_dict().items()}
            marker = " *"
        else:
            marker = ""

        torch.cuda.synchronize()
        ep_dt = time.perf_counter() - ep_start
        pos_per_sec = train_n / max(ep_dt, 1e-6)
        print(
            f"Epoch {epoch + 1:2d}/{args.epochs} | lr={lr:.5f} | "
            f"train_loss={train_loss:.6f} | val_loss={val_loss:.6f} | "
            f"{ep_dt:.2f}s ({pos_per_sec / 1e6:.2f}M pos/s){marker}"
        )

    total_dt = time.perf_counter() - train_start
    export_shnn(best_state, arch, args.out, args.name)
    print(
        f"Done in {total_dt:.2f}s! Best val_loss={best_val_loss:.6f} -> exported {args.out} ({arch.expected_file_size:,} bytes)"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
