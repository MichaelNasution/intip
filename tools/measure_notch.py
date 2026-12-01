#!/usr/bin/env python3
"""Measure dark notch bounding box (width_px, height_px) from extracted PNG frames.

Pure Python stdlib (no Pillow/numpy required). Supports 8-bit RGB/RGBA non-interlaced PNGs.
Usage:
    python tools/measure_notch.py reference/nusa/frames/01-hover-normal --fps 60 --out reference/nusa/curves/01-hover-normal.csv
"""
import argparse
import csv
import glob
import os
import struct
import zlib


def _paeth(a: int, b: int, c: int) -> int:
    p = a + b - c
    pa = abs(p - a)
    pb = abs(p - b)
    pc = abs(p - c)
    if pa <= pb and pa <= pc:
        return a
    if pb <= pc:
        return b
    return c


def read_png_rgb(path: str) -> tuple[int, int, int, bytes]:
    with open(path, "rb") as f:
        data = f.read()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError(f"Not a valid PNG: {path}")

    pos = 8
    width = height = 0
    bit_depth = color_type = 0
    idat_parts: list[bytes] = []

    while pos + 8 <= len(data):
        length, ctype = struct.unpack(">I4s", data[pos : pos + 8])
        chunk = data[pos + 8 : pos + 8 + length]
        pos += 12 + length
        if ctype == b"IHDR":
            width, height, bit_depth, color_type, comp, flt, interlace = struct.unpack(">IIBBBBB", chunk)
            if bit_depth != 8 or color_type not in (2, 6) or comp != 0 or flt != 0 or interlace != 0:
                raise ValueError(
                    f"Unsupported PNG format in {path}: depth={bit_depth}, type={color_type}, interlace={interlace}"
                )
        elif ctype == b"IDAT":
            idat_parts.append(chunk)
        elif ctype == b"IEND":
            break

    bpp = 3 if color_type == 2 else 4
    stride = width * bpp
    raw = zlib.decompress(b"".join(idat_parts))
    out = bytearray(height * stride)

    in_off = 0
    for y in range(height):
        flt = raw[in_off]
        in_off += 1
        row_start = y * stride
        prev_start = (y - 1) * stride
        for x in range(stride):
            val = raw[in_off + x]
            left = out[row_start + x - bpp] if x >= bpp else 0
            up = out[prev_start + x] if y > 0 else 0
            up_left = out[prev_start + x - bpp] if (y > 0 and x >= bpp) else 0
            if flt == 0:
                recon = val
            elif flt == 1:
                recon = (val + left) & 0xFF
            elif flt == 2:
                recon = (val + up) & 0xFF
            elif flt == 3:
                recon = (val + ((left + up) >> 1)) & 0xFF
            elif flt == 4:
                recon = (val + _paeth(left, up, up_left)) & 0xFF
            else:
                raise ValueError(f"Unsupported PNG filter {flt}")
            out[row_start + x] = recon
        in_off += stride

    return width, height, bpp, bytes(out)


def measure_frame_bbox(path: str, lum_threshold: float) -> tuple[int, int]:
    width, height, bpp, pixels = read_png_rgb(path)
    min_x, min_y = width, height
    max_x, max_y = -1, -1

    for y in range(height):
        row = y * width * bpp
        for x in range(width):
            i = row + x * bpp
            r, g, b = pixels[i], pixels[i + 1], pixels[i + 2]
            lum = 0.2126 * r + 0.7152 * g + 0.0722 * b
            if lum < lum_threshold:
                if x < min_x:
                    min_x = x
                if x > max_x:
                    max_x = x
                if y < min_y:
                    min_y = y
                if y > max_y:
                    max_y = y

    if max_x < min_x or max_y < min_y:
        return 0, 0
    return (max_x - min_x + 1), (max_y - min_y + 1)


def main() -> None:
    parser = argparse.ArgumentParser(description="Measure notch bounding box from extracted PNG frames")
    parser.add_argument("frames_dir", help="Directory containing extracted PNG frames")
    parser.add_argument("--fps", type=float, default=60.0, help="Frame rate of extracted frames (60/120/144/165)")
    parser.add_argument("--threshold", type=float, default=40.0, help="Max luminance (0-255) considered dark notch")
    parser.add_argument("--out", required=True, help="Output CSV path")
    args = parser.parse_args()

    files = sorted(glob.glob(os.path.join(args.frames_dir, "*.png")))
    if not files:
        raise SystemExit(f"No PNG files found in {args.frames_dir}")

    os.makedirs(os.path.dirname(os.path.abspath(args.out)), exist_ok=True)
    frame_ms = 1000.0 / args.fps

    with open(args.out, "w", newline="", encoding="utf-8") as f:
        w = csv.writer(f)
        w.writerow(["frame", "t_ms", "width_px", "height_px"])
        for idx, fp in enumerate(files):
            bw, bh = measure_frame_bbox(fp, args.threshold)
            w.writerow([idx, f"{idx * frame_ms:.3f}", bw, bh])

    print(f"Measured {len(files)} frames -> {args.out}")


if __name__ == "__main__":
    main()
