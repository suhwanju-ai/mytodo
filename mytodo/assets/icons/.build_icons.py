"""One-shot icon builder for MyTodo.

Pure Pillow (no cairosvg needed) — draws the same checkmark motif at any
size and emits PNG / ICO / ICNS. Run from this directory.
"""
from __future__ import annotations

import os
import struct
import sys
from io import BytesIO
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

HERE = Path(__file__).resolve().parent

# ---- Brand palette (locked to indigo-500 #6366f1 family) -------------------
BG_TOP = (124, 127, 242, 255)     # #7C7FF2 (lighter top)
BG_BOTTOM = (84, 87, 224, 255)    # #5457E0 (deeper bottom — tracks 6366f1)
INDIGO_DEEP = (84, 87, 224, 255)  # checkmark stroke color
WHITE = (255, 255, 255, 255)
WHITE_SOFT = (242, 242, 255, 255)


def vgrad(size: int, top: tuple, bottom: tuple) -> Image.Image:
    """Vertical linear gradient as RGBA image."""
    img = Image.new("RGBA", (1, size))
    for y in range(size):
        t = y / (size - 1)
        r = round(top[0] + (bottom[0] - top[0]) * t)
        g = round(top[1] + (bottom[1] - top[1]) * t)
        b = round(top[2] + (bottom[2] - top[2]) * t)
        a = round(top[3] + (bottom[3] - top[3]) * t)
        img.putpixel((0, y), (r, g, b, a))
    return img.resize((size, size))


def rounded_mask(size: int, radius: int) -> Image.Image:
    """L-mode mask of a rounded square."""
    m = Image.new("L", (size, size), 0)
    d = ImageDraw.Draw(m)
    d.rounded_rectangle((0, 0, size - 1, size - 1), radius=radius, fill=255)
    return m


def render_icon(size: int) -> Image.Image:
    """Render the MyTodo icon at the requested square size."""
    s = size
    # Use a high-resolution work canvas then downsample for crisp small sizes.
    SS = 4 if s <= 64 else 2 if s <= 256 else 1
    W = s * SS

    # Background gradient masked by rounded square.
    bg = vgrad(W, BG_TOP, BG_BOTTOM)
    mask = rounded_mask(W, int(round(W * 0.22)))  # ~22% radius (iOS-ish)
    canvas = Image.new("RGBA", (W, W), (0, 0, 0, 0))
    canvas.paste(bg, (0, 0), mask)

    draw = ImageDraw.Draw(canvas, "RGBA")

    # Subtle top half highlight for depth.
    top_layer = Image.new("RGBA", (W, W), (0, 0, 0, 0))
    td = ImageDraw.Draw(top_layer)
    td.rounded_rectangle(
        (0, 0, W - 1, W // 2), radius=int(W * 0.22), fill=(255, 255, 255, 16)
    )
    canvas.alpha_composite(top_layer)

    # Two faint checklist row hints (hidden at very small sizes for clarity).
    if s >= 48:
        row_x0 = int(W * 208 / 512)
        row_w1 = int(W * 180 / 512)
        row_w2 = int(W * 140 / 512)
        row_h = max(2, int(W * 16 / 512))
        row_r = row_h // 2
        # Top row
        y1 = int(W * 170 / 512)
        draw.rounded_rectangle(
            (row_x0, y1, row_x0 + row_w1, y1 + row_h),
            radius=row_r,
            fill=(255, 255, 255, 82),
        )
        # Bottom row (only when we have enough pixels)
        if s >= 96:
            y2 = int(W * 332 / 512)
            draw.rounded_rectangle(
                (row_x0, y2, row_x0 + row_w2, y2 + row_h),
                radius=row_r,
                fill=(255, 255, 255, 46),
            )

    # White squircle "card" containing the checkmark.
    card_x = int(W * 96 / 512)
    card_y = int(W * 128 / 512)
    card_s = int(W * 160 / 512)
    card_r = int(W * 40 / 512)
    card = Image.new("RGBA", (W, W), (0, 0, 0, 0))
    cd = ImageDraw.Draw(card)
    cd.rounded_rectangle(
        (card_x, card_y, card_x + card_s, card_y + card_s),
        radius=card_r,
        fill=WHITE_SOFT,
    )

    # Soft drop shadow under the card (only at larger sizes).
    if s >= 96:
        shadow_src = Image.new("RGBA", (W, W), (0, 0, 0, 0))
        sd = ImageDraw.Draw(shadow_src)
        off = max(1, int(W * 6 / 512))
        sd.rounded_rectangle(
            (card_x, card_y + off, card_x + card_s, card_y + card_s + off),
            radius=card_r,
            fill=(20, 20, 60, 70),
        )
        shadow_src = shadow_src.filter(
            ImageFilter.GaussianBlur(radius=max(2, int(W * 8 / 512)))
        )
        canvas.alpha_composite(shadow_src)

    canvas.alpha_composite(card)

    # Bold checkmark.
    cx_scale = W / 512
    p1 = (int(130 * cx_scale), int(210 * cx_scale))
    p2 = (int(168 * cx_scale), int(248 * cx_scale))
    p3 = (int(224 * cx_scale), int(174 * cx_scale))
    stroke_w = max(2, int(26 * cx_scale))
    # Pillow's draw.line with width >= 1 handles round caps via joints.
    # For round caps we draw circles at endpoints/joints.
    draw.line([p1, p2, p3], fill=INDIGO_DEEP, width=stroke_w, joint="curve")
    r = stroke_w // 2
    for px, py in (p1, p2, p3):
        draw.ellipse((px - r, py - r, px + r, py + r), fill=INDIGO_DEEP)

    # Empty checkbox hint at the bottom (hidden at small sizes).
    if s >= 96:
        cb_x = int(W * 124 / 512)
        cb_y = int(W * 338 / 512)
        cb_s = int(W * 64 / 512)
        cb_r = int(W * 16 / 512)
        cb_w = max(1, int(W * 8 / 512))
        draw.rounded_rectangle(
            (cb_x, cb_y, cb_x + cb_s, cb_y + cb_s),
            radius=cb_r,
            outline=(255, 255, 255, 140),
            width=cb_w,
        )

    # Downsample to final size with high-quality filter.
    if SS != 1:
        canvas = canvas.resize((s, s), Image.LANCZOS)
    return canvas


# ---------------------------------------------------------------------------
# ICNS writer (pure Python — no iconutil / png2icns needed).
# ICNS spec ref: https://en.wikipedia.org/wiki/Apple_Icon_Image_format
# We embed standard sizes as PNG-encoded entries with the well-known OSTypes.
# ---------------------------------------------------------------------------
ICNS_TYPES: list[tuple[str, int]] = [
    ("icp4", 16),     # 16x16
    ("icp5", 32),     # 32x32
    ("icp6", 64),     # 64x64
    ("ic07", 128),    # 128x128
    ("ic08", 256),    # 256x256
    ("ic09", 512),    # 512x512
    ("ic10", 1024),   # 512x512@2x = 1024
    ("ic11", 32),     # 16x16@2x  = 32
    ("ic12", 64),     # 32x32@2x  = 64
    ("ic13", 256),    # 128x128@2x= 256
    ("ic14", 512),    # 256x256@2x= 512
]


def write_icns(out: Path, base: dict[int, Image.Image]) -> None:
    entries: list[bytes] = []
    for ostype, size in ICNS_TYPES:
        img = base.get(size) or render_icon(size)
        buf = BytesIO()
        img.save(buf, format="PNG", optimize=True)
        png_bytes = buf.getvalue()
        # Each entry: 4-byte OSType + 4-byte big-endian length (incl header).
        entry = ostype.encode("ascii") + struct.pack(">I", 8 + len(png_bytes)) + png_bytes
        entries.append(entry)
    body = b"".join(entries)
    header = b"icns" + struct.pack(">I", 8 + len(body))
    out.write_bytes(header + body)


def main() -> int:
    out_dir = HERE
    print(f"[icons] output dir: {out_dir}")

    # Render at every size we'll actually need.
    sizes = [16, 32, 48, 64, 128, 256, 512, 1024]
    rendered: dict[int, Image.Image] = {sz: render_icon(sz) for sz in sizes}

    # 1) icon-512.png (Linux / AppImage fallback)
    png512 = out_dir / "icon-512.png"
    rendered[512].save(png512, format="PNG", optimize=True)
    print(f"[icons] wrote {png512.name} ({png512.stat().st_size} bytes)")

    # 2) icon.ico (Windows multi-resolution: 16/32/48/256, plus 64/128 bonus)
    ico_path = out_dir / "icon.ico"
    ico_sizes = [(16, 16), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]
    # Pillow expects a single base image and a list of target sizes.
    rendered[256].save(
        ico_path,
        format="ICO",
        sizes=ico_sizes,
        append_images=[rendered[s] for s, _ in ico_sizes if s != 256],
    )
    print(f"[icons] wrote {ico_path.name} ({ico_path.stat().st_size} bytes)")

    # 3) icon.icns (macOS) — pure-Python writer.
    icns_path = out_dir / "icon.icns"
    write_icns(icns_path, rendered)
    print(f"[icons] wrote {icns_path.name} ({icns_path.stat().st_size} bytes)")

    # Bonus: a high-res 1024 PNG (handy for re-export) — small, optional.
    png1024 = out_dir / "icon-1024.png"
    rendered[1024].save(png1024, format="PNG", optimize=True)
    print(f"[icons] wrote {png1024.name} ({png1024.stat().st_size} bytes)")

    return 0


if __name__ == "__main__":
    sys.exit(main())
