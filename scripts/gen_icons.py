#!/usr/bin/env python3
"""Generates the app/tray icon assets (pure stdlib, no external tooling).

Run from the repo root:

    python3 scripts/gen_icons.py

Outputs (all committed, so a release build needs no Python):

    assets/icons/icon.svg                 design source (hand-editable)
    assets/icons/app-{16..512}.png        app icon, all sizes
    assets/icons/app.ico                  Windows icon (PNG-compressed)
    assets/icons/app.icns                 macOS icon (PNG-compressed)
    assets/icons/tray-{16,22,32}.png      coloured tray icon
    assets/icons/tray-template-{16,22,32}.png  macOS template (black + alpha)
    assets/icons/tray-22.rgba             raw RGBA embedded by the tray code
    assets/icons/tray-template-22.rgba    raw RGBA embedded by the tray code

The design: a plum rounded square (the app's default accent) holding a white
"harness" glyph — a bridge of two posts joined by an arc, with the agent dot
above it. Everything is drawn at 4x and box-filtered down, so edges stay
smooth without any image library.
"""

from __future__ import annotations

import os
import struct
import zlib

OUT = os.path.join(os.path.dirname(__file__), "..", "assets", "icons")

PLUM_DARK = (0x3B, 0x32, 0x44)
PLUM = (0x6F, 0x5D, 0x78)
PLUM_LIGHT = (0x8B, 0x77, 0x96)
PAPER = (0xF7, 0xF4, 0xF8)
ACCENT = (0xE7, 0xB8, 0x6A)  # ink-gold dot

SS = 4  # supersampling factor


def _clamp01(v: float) -> float:
    return 0.0 if v < 0 else (1.0 if v > 1 else v)


def _segment_distance(px: float, py: float, ax: float, ay: float,
                      bx: float, by: float) -> float:
    vx, vy = bx - ax, by - ay
    length2 = vx * vx + vy * vy
    t = 0.0 if length2 == 0 else ((px - ax) * vx + (py - ay) * vy) / length2
    t = _clamp01(t)
    dx = px - (ax + t * vx)
    dy = py - (ay + t * vy)
    return (dx * dx + dy * dy) ** 0.5


class Canvas:
    """Coverage-based raster canvas (analytic anti-aliasing, no supersampling)."""

    def __init__(self, size: int, bg=(0, 0, 0, 0)):
        self.size = size
        self.px = [[list(bg) for _ in range(size)] for _ in range(size)]

    def blend(self, x: int, y: int, color, alpha: float) -> None:
        if alpha <= 0 or not (0 <= x < self.size and 0 <= y < self.size):
            return
        a = min(1.0, alpha)
        dst = self.px[y][x]
        for i in range(3):
            dst[i] = int(dst[i] * (1 - a) + color[i] * a)
        dst[3] = int(dst[3] * (1 - a) + 255 * a)

    def paint(self, bbox, coverage, color) -> None:
        """Paints `color` where `coverage(x, y)` returns > 0, inside bbox."""
        x0, y0, x1, y1 = bbox
        for y in range(max(0, int(y0)), min(self.size, int(y1) + 1)):
            for x in range(max(0, int(x0)), min(self.size, int(x1) + 1)):
                self.blend(x, y, color, coverage(x + 0.5, y + 0.5))

    def fill_rounded(self, radius: float, top, bottom) -> None:
        n = self.size
        r = radius * n
        for y in range(n):
            t = y / max(1, n - 1)
            color = tuple(int(top[i] * (1 - t) + bottom[i] * t) for i in range(3))
            for x in range(n):
                px, py = x + 0.5, y + 0.5
                cx = min(max(px, r), n - r)
                cy = min(max(py, r), n - r)
                dist = ((px - cx) ** 2 + (py - cy) ** 2) ** 0.5
                self.blend(x, y, color, _clamp01(r - dist + 0.5))

    def disc(self, cx: float, cy: float, radius: float, color) -> None:
        def coverage(px, py):
            d = ((px - cx) ** 2 + (py - cy) ** 2) ** 0.5
            return _clamp01(radius - d + 0.5)

        self.paint((cx - radius - 1, cy - radius - 1, cx + radius + 1, cy + radius + 1),
                   coverage, color)

    def bar(self, x0: float, y0: float, x1: float, y1: float, width: float, color) -> None:
        half = width / 2

        def coverage(px, py):
            return _clamp01(half - _segment_distance(px, py, x0, y0, x1, y1) + 0.5)

        self.paint((min(x0, x1) - half - 1, min(y0, y1) - half - 1,
                    max(x0, x1) + half + 1, max(y0, y1) + half + 1), coverage, color)

    def arc(self, cx: float, cy: float, radius: float, a0: float, a1: float,
            width: float, color) -> None:
        import math
        steps = max(8, int(radius / 3))
        pts = [
            (cx + radius * math.cos(a0 + (a1 - a0) * i / steps),
             cy + radius * math.sin(a0 + (a1 - a0) * i / steps))
            for i in range(steps + 1)
        ]
        half = width / 2

        def coverage(px, py):
            best = 1e9
            for (ax, ay), (bx, by) in zip(pts, pts[1:]):
                best = min(best, _segment_distance(px, py, ax, ay, bx, by))
            return _clamp01(half - best + 0.5)

        self.paint((cx - radius - half - 1, cy - radius - half - 1,
                    cx + radius + half + 1, cy + half + 1), coverage, color)

    def rgba(self) -> bytes:
        return bytes(c for row in self.px for pixel in row for c in pixel)


def design(size: int, template: bool = False) -> Canvas:
    """Draws the icon at `size` with analytic anti-aliasing."""
    canvas = Canvas(size)
    if not template:
        canvas.fill_rounded(0.22, PLUM_LIGHT, PLUM_DARK)

    s = float(size)
    ink = (0, 0, 0) if template else PAPER
    post_w = s * 0.085
    left = s * 0.30
    right = s * 0.70
    top = s * 0.46
    bottom = s * 0.80
    canvas.bar(left, top, left, bottom, post_w, ink)
    canvas.bar(right, top, right, bottom, post_w, ink)
    canvas.arc(s * 0.5, s * 0.46, s * 0.20, 3.14159, 2 * 3.14159, post_w, ink)
    canvas.disc(s * 0.5, s * 0.265, s * 0.075, ink if template else ACCENT)
    return canvas


def png_bytes(canvas: Canvas) -> bytes:
    raw = bytearray()
    for row in canvas.px:
        raw.append(0)  # filter: none
        for pixel in row:
            raw.extend(pixel)

    def chunk(tag: bytes, data: bytes) -> bytes:
        return (
            struct.pack(">I", len(data))
            + tag
            + data
            + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
        )

    header = struct.pack(">IIBBBBB", canvas.size, canvas.size, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )


def ico_bytes(sizes) -> bytes:
    images = [(size, png_bytes(design(size))) for size in sizes]
    header = struct.pack("<HHH", 0, 1, len(images))
    offset = 6 + 16 * len(images)
    entries = b""
    for size, data in images:
        entries += struct.pack(
            "<BBBBHHII",
            0 if size >= 256 else size,
            0 if size >= 256 else size,
            0,
            0,
            1,
            32,
            len(data),
            offset,
        )
        offset += len(data)
    return header + entries + b"".join(data for _, data in images)


def icns_bytes() -> bytes:
    # PNG-compressed types: 16/32/128/256/512 plus @2x variants.
    entries = [
        (b"icp4", 16),
        (b"icp5", 32),
        (b"icp6", 64),
        (b"ic07", 128),
        (b"ic08", 256),
        (b"ic09", 512),
        (b"ic10", 1024),
        (b"ic11", 32),
        (b"ic12", 64),
        (b"ic13", 256),
        (b"ic14", 512),
    ]
    body = b""
    for tag, size in entries:
        data = png_bytes(design(size))
        body += tag + struct.pack(">I", len(data) + 8) + data
    return b"icns" + struct.pack(">I", len(body) + 8) + body


SVG = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="512" height="512">
  <!-- agent-harness app icon: plum tile + paper "harness" glyph + gold agent dot -->
  <defs>
    <linearGradient id="plum" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#8B7796"/>
      <stop offset="1" stop-color="#3B3244"/>
    </linearGradient>
  </defs>
  <rect x="0" y="0" width="512" height="512" rx="113" fill="url(#plum)"/>
  <g fill="none" stroke="#F7F4F8" stroke-width="43" stroke-linecap="round">
    <path d="M154 236 V410"/>
    <path d="M358 236 V410"/>
    <path d="M154 236 A102 102 0 0 1 358 236"/>
  </g>
  <circle cx="256" cy="136" r="38" fill="#E7B86A"/>
</svg>
"""


def main() -> None:
    os.makedirs(OUT, exist_ok=True)
    with open(os.path.join(OUT, "icon.svg"), "w", encoding="utf-8") as handle:
        handle.write(SVG)

    for size in (16, 32, 64, 128, 256, 512):
        with open(os.path.join(OUT, f"app-{size}.png"), "wb") as handle:
            handle.write(png_bytes(design(size)))

    with open(os.path.join(OUT, "app.ico"), "wb") as handle:
        handle.write(ico_bytes((16, 32, 48, 64, 128, 256)))

    with open(os.path.join(OUT, "app.icns"), "wb") as handle:
        handle.write(icns_bytes())

    for size in (16, 22, 32):
        colored = design(size)
        with open(os.path.join(OUT, f"tray-{size}.png"), "wb") as handle:
            handle.write(png_bytes(colored))
        template = design(size, template=True)
        with open(os.path.join(OUT, f"tray-template-{size}.png"), "wb") as handle:
            handle.write(png_bytes(template))

    # Raw RGBA for the tray code: no image decoder needed at runtime.
    with open(os.path.join(OUT, "tray-22.rgba"), "wb") as handle:
        handle.write(design(22).rgba())
    with open(os.path.join(OUT, "tray-template-22.rgba"), "wb") as handle:
        handle.write(design(22, template=True).rgba())

    print("icons written to", os.path.normpath(OUT))


if __name__ == "__main__":
    main()
