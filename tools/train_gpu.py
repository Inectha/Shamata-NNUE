#!/usr/bin/env python3
"""GPU-accelerated NNUE trainer for Shamata NNUE (ARCH_ID = 1).

Architecture: (768 -> 512)x2 -> 1 (Chess768) with SCReLU activation.
Reads 32-byte BulletRecord .bin streams produced by `datagen`, trains on CUDA
using PyTorch, clamps output weights to [-127/64, 127/64] for AVX2 overflow
safety, and exports a validated SHNN v1 .nnue file (789,570 bytes).
"""

from __future__ import annotations

import argparse
import math
import os
import struct
import sys
import time
from pathlib import Path

import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F

MAGIC = b"SHNN"
FORMAT_VERSION = 1
ARCH_ID = 1
KING_BUCKETS = 1
INPUT_FEATURES = 768 * KING_BUCKETS
HL = 512
OUTPUT_BUCKETS = 1
QA = 255
QB = 64
OUT_WEIGHT_MAX = 127
EVAL_SCALE = 400
HEADER_SIZE = 64
EXPECTED_FILE_SIZE = HEADER_SIZE + (INPUT_FEATURES * HL + HL + 2 * HL + 1) * 2


def build_byte_to_bits(device: torch.device) -> torch.Tensor:
    table = np.zeros((256, 8), dtype=np.uint8)
    for b in range(256):
        for bit in range(8):
            table[b, bit] = (b >> bit) & 1
    return torch.from_numpy(table).to(device)


class ShamataNNUE(nn.Module):
    def __init__(self, seed: int = 0, use_factorizer: bool = True) -> None:
        super().__init__()
        gen = torch.Generator().manual_seed(seed)
        self.use_factorizer = use_factorizer and KING_BUCKETS > 1
        if self.use_factorizer:
            base_scale = math.sqrt(2.0 / 768) * 0.5
            self.ft_base: nn.Parameter | None = nn.Parameter(
                (torch.rand(768, HL, generator=gen) * 2.0 - 1.0) * base_scale
            )
            self.ft_weights = nn.Parameter(torch.zeros(INPUT_FEATURES, HL))
        else:
            self.ft_base = None
            scale = math.sqrt(2.0 / INPUT_FEATURES) * 0.5
            ft_w = (torch.rand(INPUT_FEATURES, HL, generator=gen) * 2.0 - 1.0) * scale
            self.ft_weights = nn.Parameter(ft_w)
        out_s = (torch.rand(HL, generator=gen) * 2.0 - 1.0) * 0.05
        out_n = (torch.rand(HL, generator=gen) * 2.0 - 1.0) * 0.05

        self.ft_bias = nn.Parameter(torch.zeros(HL))
        self.out_stm = nn.Parameter(out_s)
        self.out_ntm = nn.Parameter(out_n)
        self.out_bias = nn.Parameter(torch.zeros(1))

    def forward(
        self,
        stm_feats: torch.Tensor,
        ntm_feats: torch.Tensor,
        offsets: torch.Tensor,
    ) -> torch.Tensor:
        acc_stm = (
            F.embedding_bag(
                stm_feats, self.ft_weights, offsets=offsets, mode="sum"
            )
            + self.ft_bias
        )
        acc_ntm = (
            F.embedding_bag(
                ntm_feats, self.ft_weights, offsets=offsets, mode="sum"
            )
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
        return act_stm @ self.out_stm + act_ntm @ self.out_ntm + self.out_bias

    @torch.no_grad()
    def clamp_output_weights(self) -> None:
        limit = OUT_WEIGHT_MAX / float(QB)
        self.out_stm.clamp_(-limit, limit)
        self.out_ntm.clamp_(-limit, limit)


def load_bullet_records(paths: list[Path]) -> np.ndarray:
    chunks: list[np.ndarray] = []
    for p in paths:
        if not p.is_file():
            raise FileNotFoundError(f"Data file not found: {p}")
        size = p.stat().st_size
        if size == 0 or size % 32 != 0:
            raise ValueError(
                f"File {p} has size {size} bytes, which is not a positive multiple of 32"
            )
        arr = np.fromfile(p, dtype=np.uint8).reshape(-1, 32)
        chunks.append(arr)
        print(f"Loaded {len(arr):,} positions from {p}")
    if len(chunks) == 1:
        return chunks[0]
    return np.concatenate(chunks, axis=0)


def decode_batch(
    batch_u8: torch.Tensor,
    byte_to_bits: torch.Tensor,
    wdl_lambda: float,
) -> tuple[torch.Tensor, torch.Tensor, torch.Tensor, torch.Tensor]:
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

    if KING_BUCKETS == 1:
        stm_feats = 384 * rel_color + 64 * piece_idx + sq
        ntm_feats = 384 * (rel_color ^ 1) + 64 * piece_idx + (sq ^ 56)
    else:
        stm_ksq = batch_u8[:, 27].long()
        ntm_ksq = batch_u8[:, 28].long()
        stm_mirror = torch.where((stm_ksq & 7) >= 4, 7, 0)
        ntm_mirror = torch.where((ntm_ksq & 7) >= 4, 7, 0)
        stm_bucket = (stm_ksq >> 4) * 2 + (((stm_ksq ^ stm_mirror) & 3) >> 1)
        ntm_bucket = (ntm_ksq >> 4) * 2 + (((ntm_ksq ^ ntm_mirror) & 3) >> 1)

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

    score_cp = batch_u8[:, 24:26].contiguous().view(torch.int16).squeeze(1).float()
    result_u8 = batch_u8[:, 26]
    game_wdl = torch.where(
        result_u8 == 2,
        1.0,
        torch.where(result_u8 == 1, 0.5, 0.0),
    )
    score_wdl = torch.sigmoid(score_cp / float(EVAL_SCALE))
    target = (1.0 - wdl_lambda) * score_wdl + wdl_lambda * game_wdl

    return stm_feats, ntm_feats, offsets, target


def load_shnn_v1_into_model(model: ShamataNNUE, path: Path) -> None:
    data = path.read_bytes()
    if len(data) != EXPECTED_FILE_SIZE:
        raise ValueError(f"Expected {EXPECTED_FILE_SIZE} bytes in {path}, got {len(data)}")
    magic = data[:4]
    if magic != MAGIC:
        raise ValueError(f"Invalid magic {magic!r} in {path}")
    payload = np.frombuffer(data[HEADER_SIZE:], dtype="<i2")
    n_ft = INPUT_FEATURES * HL
    ft_w = payload[:n_ft].reshape(INPUT_FEATURES, HL).astype(np.float32) / float(QA)
    off = n_ft
    ft_b = payload[off : off + HL].astype(np.float32) / float(QA)
    off += HL
    out_s = payload[off : off + HL].astype(np.float32) / float(QB)
    off += HL
    out_n = payload[off : off + HL].astype(np.float32) / float(QB)
    off += HL
    out_b = payload[off : off + 1].astype(np.float32) / float(QA * QB)

    dev = model.ft_weights.device
    with torch.no_grad():
        if model.ft_base is not None:
            model.ft_base.zero_()
        model.ft_weights.copy_(torch.from_numpy(ft_w).to(dev))
        model.ft_bias.copy_(torch.from_numpy(ft_b).to(dev))
        model.out_stm.copy_(torch.from_numpy(out_s).to(dev))
        model.out_ntm.copy_(torch.from_numpy(out_n).to(dev))
        model.out_bias.copy_(torch.from_numpy(out_b).to(dev))


def export_shnn_v1(state: dict[str, torch.Tensor], out_path: Path, net_name: str) -> None:
    name_bytes = net_name.encode("utf-8")[:32]
    header = struct.pack(
        "<4sIIIIIHHI32s",
        MAGIC,
        FORMAT_VERSION,
        ARCH_ID,
        INPUT_FEATURES,
        HL,
        OUTPUT_BUCKETS,
        QA,
        QB,
        EVAL_SCALE,
        name_bytes.ljust(32, b"\x00"),
    )
    assert len(header) == HEADER_SIZE

    ft_raw = state["ft_weights"].cpu().numpy()
    if "ft_base" in state:
        ft_raw = ft_raw + np.tile(state["ft_base"].cpu().numpy(), (KING_BUCKETS, 1))
    ft_w = np.rint(ft_raw * QA).clip(-32768, 32767).astype("<i2")
    ft_b = np.rint(state["ft_bias"].cpu().numpy() * QA).clip(-32768, 32767).astype("<i2")
    out_s = (
        np.rint(state["out_stm"].cpu().numpy() * QB)
        .clip(-OUT_WEIGHT_MAX, OUT_WEIGHT_MAX)
        .astype("<i2")
    )
    out_n = (
        np.rint(state["out_ntm"].cpu().numpy() * QB)
        .clip(-OUT_WEIGHT_MAX, OUT_WEIGHT_MAX)
        .astype("<i2")
    )
    out_b = (
        np.rint(state["out_bias"].cpu().numpy() * (QA * QB))
        .clip(-32768, 32767)
        .astype("<i2")
    )

    out_path.parent.mkdir(parents=True, exist_ok=True)
    with open(out_path, "wb") as f:
        f.write(header)
        f.write(ft_w.tobytes())
        f.write(ft_b.tobytes())
        f.write(out_s.tobytes())
        f.write(out_n.tobytes())
        f.write(out_b.tobytes())

    actual_size = out_path.stat().st_size
    if actual_size != EXPECTED_FILE_SIZE:
        raise RuntimeError(
            f"Exported {out_path} has unexpected size {actual_size} != {EXPECTED_FILE_SIZE}"
        )


def parse_args() -> argparse.Namespace:
    p = argparse.ArgumentParser(description="Shamata NNUE GPU Trainer (PyTorch CUDA)")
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
        help="Output SHNN v1 .nnue path",
    )
    p.add_argument("--name", type=str, default="shamata-gpu-v1", help="Network name (32B)")
    p.add_argument("--epochs", type=int, default=6, help="Number of training epochs")
    p.add_argument("--batch-size", type=int, default=4096, help="Mini-batch size")
    p.add_argument("--lr", type=float, default=0.002, help="Initial AdamW learning rate")
    p.add_argument("--wdl-lambda", type=float, default=0.5, help="0=eval .. 1=WDL")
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
        help="Disable shared Chess768 virtual factorizer for king buckets",
    )
    p.add_argument(
        "--bucket-wd",
        type=float,
        default=1e-2,
        help="AdamW weight decay for per-bucket residual ft_weights when factorizer is enabled",
    )
    p.add_argument("--seed", type=int, default=42, help="Random seed")
    return p.parse_args()


def main() -> int:
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(line_buffering=True)
    args = parse_args()
    if not torch.cuda.is_available():
        print("ERROR: CUDA is not available in this Python environment.", file=sys.stderr)
        return 1

    device = torch.device("cuda")
    gpu_name = torch.cuda.get_device_name(0)
    print(f"Using GPU: {gpu_name} (PyTorch {torch.__version__}, CUDA {torch.version.cuda})")

    torch.manual_seed(args.seed)
    np.random.seed(args.seed)

    records = load_bullet_records(args.data)
    total_n = len(records)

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

    # Keep raw uint8 records in GPU VRAM if <= 1.5 GB (~46M positions), else CPU
    vram_bytes = train_n * 32 + val_n * 32
    preload_gpu = vram_bytes <= 1_500_000_000
    if preload_gpu:
        train_data = torch.from_numpy(records[train_idx].copy()).to(device)
        val_data = torch.from_numpy(records[val_idx].copy()).to(device) if val_n > 0 else None
        print(f"Preloaded dataset into VRAM ({vram_bytes / (1024**2):.1f} MiB)")
    else:
        train_data = torch.from_numpy(records[train_idx].copy()).pin_memory()
        val_data = (
            torch.from_numpy(records[val_idx].copy()).pin_memory() if val_n > 0 else None
        )
        print(f"Streaming dataset from pinned RAM ({vram_bytes / (1024**2):.1f} MiB)")

    del records

    byte_to_bits = build_byte_to_bits(device)
    model = ShamataNNUE(seed=args.seed, use_factorizer=not args.no_factorizer).to(device)
    if args.init is not None:
        load_shnn_v1_into_model(model, args.init)
        print(f"Initialized weights from {args.init}")

    if model.ft_base is not None:
        print(
            f"Factorizer: shared Chess768 base (wd={args.weight_decay}) + {KING_BUCKETS} king-bucket residuals (wd={args.bucket_wd})"
        )
        param_groups = [
            {
                "params": [model.ft_base, model.out_stm, model.out_ntm],
                "weight_decay": args.weight_decay,
            },
            {
                "params": [model.ft_weights],
                "weight_decay": args.bucket_wd,
            },
            {
                "params": [model.ft_bias, model.out_bias],
                "weight_decay": 0.0,
            },
        ]
    else:
        param_groups = [
            {
                "params": [model.ft_weights, model.out_stm, model.out_ntm],
                "weight_decay": args.weight_decay,
            },
            {
                "params": [model.ft_bias, model.out_bias],
                "weight_decay": 0.0,
            },
        ]

    optimizer = torch.optim.AdamW(param_groups, lr=args.lr)

    best_val_loss = float("inf")
    best_state = {k: v.detach().clone() for k, v in model.state_dict().items()}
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
            pg["lr"] = lr

        model.train()
        if preload_gpu:
            ep_perm = torch.randperm(train_n, device=device)
        else:
            ep_perm = torch.randperm(train_n)

        train_loss_sum = 0.0
        for start in range(0, train_n, args.batch_size):
            idx = ep_perm[start : start + args.batch_size]
            batch = train_data[idx]
            if not preload_gpu:
                batch = batch.to(device, non_blocking=True)

            stm_f, ntm_f, offsets, target = decode_batch(
                batch, byte_to_bits, args.wdl_lambda
            )
            optimizer.zero_grad(set_to_none=True)
            logits = model(stm_f, ntm_f, offsets)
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

        train_loss = train_loss_sum / train_n

        val_loss = train_loss
        if val_data is not None:
            model.eval()
            val_loss_sum = 0.0
            with torch.no_grad():
                for start in range(0, val_n, args.batch_size):
                    batch = val_data[start : start + args.batch_size]
                    if not preload_gpu:
                        batch = batch.to(device, non_blocking=True)
                    stm_f, ntm_f, offsets, target = decode_batch(
                        batch, byte_to_bits, args.wdl_lambda
                    )
                    logits = model(stm_f, ntm_f, offsets)
                    if args.loss == "bce":
                        val_loss_sum += F.binary_cross_entropy_with_logits(
                            logits, target, reduction="sum"
                        ).item()
                    elif args.loss == "power26":
                        pred = torch.sigmoid(logits)
                        val_loss_sum += (pred - target).abs().pow(2.6).sum().item()
                    else:
                        pred = torch.sigmoid(logits)
                        val_loss_sum += F.mse_loss(pred, target, reduction="sum").item()
            val_loss = val_loss_sum / val_n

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
    export_shnn_v1(best_state, args.out, args.name)
    print(
        f"Done in {total_dt:.2f}s! Best val_loss={best_val_loss:.6f} -> exported {args.out} ({EXPECTED_FILE_SIZE:,} bytes)"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
