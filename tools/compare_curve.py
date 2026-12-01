#!/usr/bin/env python3
"""Compare Nusa reference width curve CSV against Intip --perf-log CSV.

Usage:
    python tools/compare_curve.py reference/nusa/curves/01-hover-normal.csv perf.csv [--fps 60]
"""
import argparse
import csv
import math


def load_curve(path: str, width_col: str) -> list[tuple[float, float]]:
    pts: list[tuple[float, float]] = []
    with open(path, newline="", encoding="utf-8") as f:
        for row in csv.DictReader(f):
            pts.append((float(row["t_ms"]), float(row[width_col])))
    return pts


def normalize_and_align(pts: list[tuple[float, float]], motion_thresh: float = 0.01) -> list[tuple[float, float]]:
    if not pts:
        return []
    vals = [v for _, v in pts]
    vmin, vmax = min(vals), max(vals)
    span = vmax - vmin
    if span <= 1e-6:
        return [(0.0, 0.0)]

    norm = [(t, (v - vmin) / span) for t, v in pts]
    start_idx = 0
    for i, (_, n) in enumerate(norm):
        if n >= motion_thresh:
            start_idx = max(0, i - 1)
            break
    t0 = norm[start_idx][0]
    return [(t - t0, n) for t, n in norm[start_idx:]]


def interp_at(curve: list[tuple[float, float]], t: float) -> float:
    if t <= curve[0][0]:
        return curve[0][1]
    if t >= curve[-1][0]:
        return curve[-1][1]
    for i in range(len(curve) - 1):
        t0, v0 = curve[i]
        t1, v1 = curve[i + 1]
        if t0 <= t <= t1:
            frac = (t - t0) / max(1e-9, t1 - t0)
            return v0 + (v1 - v0) * frac
    return curve[-1][1]


def settle_time_ms(curve: list[tuple[float, float]], tol: float = 0.005) -> float:
    target = curve[-1][1]
    for t, v in curve:
        if abs(v - target) <= tol:
            return t
    return curve[-1][0]


def main() -> int:
    parser = argparse.ArgumentParser(description="Compare normalized notch width curves (Nusa vs Intip)")
    parser.add_argument("nusa_csv", help="Reference CSV from measure_notch.py (t_ms,width_px)")
    parser.add_argument("intip_csv", help="Intip --perf-log CSV (t_ms,w)")
    parser.add_argument("--fps", type=float, default=60.0, help="Reference capture FPS for 1-frame tolerance")
    args = parser.parse_args()

    nusa = normalize_and_align(load_curve(args.nusa_csv, "width_px"))
    intip = normalize_and_align(load_curve(args.intip_csv, "w"))
    if not nusa or not intip:
        raise SystemExit("Empty curve input")

    max_t = min(nusa[-1][0], intip[-1][0])
    samples = [t for t, _ in intip if 0.0 <= t <= max_t]
    if not samples:
        samples = [i * 5.0 for i in range(int(max_t / 5.0) + 1)]

    sq_err = sum((interp_at(nusa, t) - interp_at(intip, t)) ** 2 for t in samples)
    rms = math.sqrt(sq_err / len(samples))

    nusa_settle = settle_time_ms(nusa)
    intip_settle = settle_time_ms(intip)
    settle_diff_ms = abs(nusa_settle - intip_settle)
    one_frame_ms = 1000.0 / args.fps

    rms_pass = rms <= 0.03
    settle_pass = settle_diff_ms <= one_frame_ms + 0.5

    print(f"Samples     : {len(samples)}")
    print(f"RMS error   : {rms:.4f} (limit <= 0.0300) -> {'PASS' if rms_pass else 'FAIL'}")
    print(f"Nusa settle : {nusa_settle:.1f} ms")
    print(f"Intip settle: {intip_settle:.1f} ms")
    print(f"Settle diff : {settle_diff_ms:.1f} ms (1 frame @ {args.fps:.0f} Hz = {one_frame_ms:.1f} ms) -> {'PASS' if settle_pass else 'FAIL'}")

    return 0 if (rms_pass and settle_pass) else 1


if __name__ == "__main__":
    raise SystemExit(main())
