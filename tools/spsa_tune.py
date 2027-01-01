#!/usr/bin/env python3
"""Paired-opening SPSA search-parameter tuner for Shamata NNUE (`--features spsa`).

Uses standard Rademacher +/-1 perturbations with fastchess matches between
`ThetaPlus` and `ThetaMinus`, forcing `TelemetryLog=<empty>` on both sides so
parallel workers remain completely lock-free.
"""

from __future__ import annotations

import argparse
import json
import math
import random
import re
import subprocess
import sys
import time
from dataclasses import dataclass
from pathlib import Path


@dataclass
class SpsaParam:
    name: str
    default: float
    lo: int
    hi: int
    c_end: float
    r_end: float

    def clamp_round(self, val: float) -> int:
        return int(max(self.lo, min(self.hi, round(val))))


DEFAULT_PARAMS: list[SpsaParam] = [
    SpsaParam("SpsaRfpMult", 55.0, 40, 110, 5.0, 1.5),
    SpsaParam("SpsaRfpImp", 21.0, 5, 40, 3.0, 1.5),
    SpsaParam("SpsaRazorMult", 178.0, 120, 330, 15.0, 1.5),
    SpsaParam("SpsaFutilityMult", 90.0, 60, 160, 8.0, 1.5),
    SpsaParam("SpsaProbcutMargin", 171.0, 120, 270, 12.0, 1.5),
    SpsaParam("SpsaLmrBase", 58.0, 35, 80, 4.0, 1.5),
    SpsaParam("SpsaLmrDiv", 254.0, 190, 310, 10.0, 1.5),
    SpsaParam("SpsaHistLmrDiv", 839.0, 500, 1200, 50.0, 1.5),
    SpsaParam("SpsaNmpEvalDiv", 220.0, 140, 320, 18.0, 1.5),
    SpsaParam("SpsaLmpBase", 3.0, 2, 6, 1.0, 1.0),
    SpsaParam("SpsaHistPruneMult", 5500.0, 3000, 8500, 450.0, 1.5),
    SpsaParam("SpsaCapSeeMult", 90.0, 50, 140, 10.0, 1.5),
    SpsaParam("SpsaSeMarginMult", 200.0, 120, 300, 18.0, 1.5),
    SpsaParam("SpsaDoubleExtMargin", 180.0, 100, 280, 18.0, 1.5),
    SpsaParam("SpsaTtPvLmrBonus", 512.0, 128, 896, 64.0, 1.5),
    SpsaParam("SpsaAspDelta", 25.0, 12, 45, 4.0, 1.5),
    SpsaParam("SpsaHistBonusMult", 16.0, 10, 26, 2.0, 1.2),
    SpsaParam("SpsaHistBonusMax", 2048.0, 1200, 3000, 180.0, 1.5),
    SpsaParam("SpsaCorrWeightMax", 64.0, 32, 112, 8.0, 1.5),
    SpsaParam("SpsaTmInstabPct", 150.0, 125, 185, 8.0, 1.5),
]

SCORE_RE = re.compile(
    r"Score of ThetaPlus vs ThetaMinus:\s*(\d+)\s*-\s*(\d+)\s*-\s*(\d+)"
)


def parse_args() -> argparse.Namespace:
    p = argparse.ArgumentParser(description="Shamata NNUE SPSA tuner")
    p.add_argument("--engine", type=Path, required=True, help="Path to shamata_spsa.exe")
    p.add_argument("--fastchess", type=Path, default=Path("tools/fastchess.exe"))
    p.add_argument("--openings", type=Path, required=True, help="Training EPD book (disjoint from OOS)")
    p.add_argument("--out", type=Path, required=True, help="JSON output path")
    p.add_argument("--iters", type=int, default=30)
    p.add_argument("--games-per-iter", type=int, default=32)
    p.add_argument("--tc", type=str, default="1+0.01")
    p.add_argument("--hash-mb", type=int, default=16)
    p.add_argument("--concurrency", type=int, default=4)
    p.add_argument("--seed", type=int, default=20261228)
    p.add_argument("--alpha", type=float, default=0.602)
    p.add_argument("--gamma", type=float, default=0.101)
    p.add_argument("--a-frac", type=float, default=0.15)
    return p.parse_args()


def run_match(
    args: argparse.Namespace,
    params: list[SpsaParam],
    plus_vals: dict[str, int],
    minus_vals: dict[str, int],
    seed_iter: int,
) -> tuple[int, int, int]:
    eng1 = [
        f"cmd={args.engine}",
        "name=ThetaPlus",
        "option.TelemetryLog=<empty>",
        f"option.Hash={args.hash_mb}",
        "option.Threads=1",
    ]
    eng2 = [
        f"cmd={args.engine}",
        "name=ThetaMinus",
        "option.TelemetryLog=<empty>",
        f"option.Hash={args.hash_mb}",
        "option.Threads=1",
    ]
    for p in params:
        eng1.append(f"option.{p.name}={plus_vals[p.name]}")
        eng2.append(f"option.{p.name}={minus_vals[p.name]}")

    rounds = max(1, args.games_per_iter // 2)
    cmd = [
        str(args.fastchess),
        "-engine", *eng1,
        "-engine", *eng2,
        "-each", "proto=uci", f"tc={args.tc}",
        "-openings", f"file={args.openings}", "format=epd", "order=random",
        "-srand", str(seed_iter),
        "-rounds", str(rounds),
        "-games", "2",
        "-repeat",
        "-concurrency", str(args.concurrency),
        "-recover",
        "-output", "format=cutechess",
    ]
    proc = subprocess.run(cmd, capture_output=True, text=True, check=False)
    combined = (proc.stdout or "") + "\n" + (proc.stderr or "")
    matches = SCORE_RE.findall(combined)
    if not matches:
        raise RuntimeError(
            f"fastchess produced no score line (rc={proc.returncode}): {combined[-600:]}"
        )
    w, l, d = map(int, matches[-1])
    return w, l, d


def main() -> int:
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(line_buffering=True)
    args = parse_args()
    rng = random.Random(args.seed)
    params = DEFAULT_PARAMS
    theta = {p.name: p.default for p in params}
    A = max(1.0, args.iters * args.a_frac)
    history: list[dict[str, object]] = []
    t0 = time.perf_counter()

    print(
        f"SPSA start: iters={args.iters} | games/iter={args.games_per_iter} | "
        f"tc={args.tc} | concurrency={args.concurrency} | openings={args.openings}"
    )

    for k in range(1, args.iters + 1):
        # Standard Fishtest/Stockfish end-anchored SPSA schedule
        c_scale = ((args.iters + 0.0) / k) ** args.gamma
        a_scale = ((args.iters + A) / (k + A)) ** args.alpha
        delta = {p.name: (1.0 if rng.random() < 0.5 else -1.0) for p in params}
        c_k = {p.name: p.c_end * c_scale for p in params}
        plus_vals = {
            p.name: p.clamp_round(theta[p.name] + delta[p.name] * c_k[p.name])
            for p in params
        }
        minus_vals = {
            p.name: p.clamp_round(theta[p.name] - delta[p.name] * c_k[p.name])
            for p in params
        }

        w, l, d = run_match(args, params, plus_vals, minus_vals, args.seed + k * 7919)
        net_diff = float(w - l)
        total = max(1, w + l + d)
        step_norm = net_diff / total

        for p in params:
            # Normalized score gradient scaled to finite-iteration budget (~0.38*c_k at +25% score edge)
            r_k = p.r_end * a_scale
            new_val = theta[p.name] + r_k * c_k[p.name] * step_norm * delta[p.name]
            theta[p.name] = max(float(p.lo), min(float(p.hi), new_val))

        rounded = {p.name: p.clamp_round(theta[p.name]) for p in params}
        dt = time.perf_counter() - t0
        print(
            f"Iter {k:2d}/{args.iters} | W-L-D={w:2d}-{l:2d}-{d:2d} (d={step_norm:+.3f}) | "
            f"{dt:.0f}s | " + " ".join(f"{p.name[4:]}={rounded[p.name]}" for p in params)
        )
        history.append(
            {
                "iter": k,
                "wins": w,
                "losses": l,
                "draws": d,
                "delta": delta,
                "plus": plus_vals,
                "minus": minus_vals,
                "theta_rounded": rounded,
                "theta_float": {k_: round(v_, 4) for k_, v_ in theta.items()},
            }
        )

    final_rounded = {p.name: p.clamp_round(theta[p.name]) for p in params}
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(
        json.dumps(
            {
                "config": {
                    "engine": str(args.engine),
                    "openings": str(args.openings),
                    "iters": args.iters,
                    "games_per_iter": args.games_per_iter,
                    "tc": args.tc,
                    "hash_mb": args.hash_mb,
                    "seed": args.seed,
                },
                "initial": {p.name: int(p.default) for p in params},
                "final_rounded": final_rounded,
                "final_float": {k_: round(v_, 4) for k_, v_ in theta.items()},
                "history": history,
            },
            indent=2,
        ),
        encoding="utf-8",
    )
    print("FINAL SPSA:", json.dumps(final_rounded))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
