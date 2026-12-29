#!/usr/bin/env python3
"""Mathematical visual check for an Aerospace session screenshot (stdlib only)."""
import statistics
import struct
import sys
import zlib


def read_png(path):
    data = open(path, "rb").read()
    if not data.startswith(b"\x89PNG\r\n\x1a\n"):
        raise SystemExit(f"visual: {path}: not a PNG")
    pos = 8
    idat = bytearray()
    width = height = color_type = None
    while pos < len(data):
        length = struct.unpack(">I", data[pos:pos + 4])[0]
        tag = data[pos + 4:pos + 8]
        payload = data[pos + 8:pos + 8 + length]
        pos += 12 + length
        if tag == b"IHDR":
            width, height, bit_depth, color_type, _, _, _ = struct.unpack(">IIBBBBB", payload)
            if bit_depth != 8 or color_type not in (2, 6):
                raise SystemExit(f"visual: unsupported PNG format depth={bit_depth} type={color_type}")
        elif tag == b"IDAT":
            idat.extend(payload)
        elif tag == b"IEND":
            break
    if not width or not height:
        raise SystemExit("visual: missing PNG dimensions")
    bpp = 3 if color_type == 2 else 4
    stride = width * bpp
    raw = zlib.decompress(bytes(idat))
    rows = []
    prev = bytearray(stride)
    offset = 0
    for _ in range(height):
        filter_type = raw[offset]
        offset += 1
        scan = bytearray(raw[offset:offset + stride])
        offset += stride
        if filter_type == 1:
            for i in range(bpp, stride):
                scan[i] = (scan[i] + scan[i - bpp]) & 255
        elif filter_type == 2:
            for i in range(stride):
                scan[i] = (scan[i] + prev[i]) & 255
        elif filter_type == 3:
            for i in range(stride):
                left = scan[i - bpp] if i >= bpp else 0
                scan[i] = (scan[i] + ((left + prev[i]) // 2)) & 255
        elif filter_type == 4:
            for i in range(stride):
                a = scan[i - bpp] if i >= bpp else 0
                b = prev[i]
                c = prev[i - bpp] if i >= bpp else 0
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                pred = a if pa <= pb and pa <= pc else (b if pb <= pc else c)
                scan[i] = (scan[i] + pred) & 255
        elif filter_type != 0:
            raise SystemExit(f"visual: unsupported PNG filter {filter_type}")
        rows.append(scan)
        prev = scan
    return width, height, bpp, rows


def main():
    if len(sys.argv) != 2:
        raise SystemExit("usage: check-aerospace-shot.py <screenshot.png>")
    path = sys.argv[1]
    width, height, bpp, rows = read_png(path)

    def luma(x, y):
        row = rows[y]
        i = x * bpp
        return 0.2126 * row[i] + 0.7152 * row[i + 1] + 0.0722 * row[i + 2]

    full = [luma(x, y) for y in range(0, height, 8) for x in range(0, width, 8)]
    full_mean = statistics.mean(full)
    full_var = statistics.pvariance(full)

    bar_h = max(28, min(60, round(height * 0.052)))
    top = height - bar_h + 3
    bottom = height - 3
    col_means = []
    for x in range(4, width - 4, 4):
        col_means.append(statistics.mean(luma(x, y) for y in range(top, bottom, 2)))
    bar_col_var = statistics.pvariance(col_means)
    row_means = []
    for y in range(top, bottom, 2):
        row_means.append(statistics.mean(luma(x, y) for x in range(0, width, 4)))
    bar_row_var = statistics.pvariance(row_means)
    bar_mean = statistics.mean(
        luma(x, y) for y in range(top, bottom, 2) for x in range(0, width, 4)
    )

    orb_w = min(width, max(24, min(80, round(bar_h * 1.7))))
    orb = [
        luma(x, y)
        for y in range(height - bar_h, height)
        for x in range(0, orb_w)
    ]
    orb_mean = statistics.mean(orb)
    orb_var = statistics.pvariance(orb)
    orb_range = max(orb) - min(orb)

    failures = []
    if full_mean < 25 or full_var < 250:
        failures.append("blank or black screen")
    if bar_mean < 20 or bar_col_var < 25 or bar_row_var < 1.0:
        failures.append("taskbar Aero glass bar missing or flat")
    if orb_mean < 15 or orb_var < 80 or orb_range < 30:
        failures.append("start orb region missing or flat")

    print(
        f"visual: {width}x{height} bar_h={bar_h} "
        f"full(mean={full_mean:.1f},var={full_var:.1f}) "
        f"bar(mean={bar_mean:.1f},col_var={bar_col_var:.1f},row_var={bar_row_var:.1f}) "
        f"orb(mean={orb_mean:.1f},var={orb_var:.1f},range={orb_range:.1f})"
    )
    if failures:
        print("visual: FAIL: " + "; ".join(failures), file=sys.stderr)
        return 1
    print("visual: PASS")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
