#!/usr/bin/env python3
"""
Normalize raw generated UI art PNGs into canonical 9-slice / tileable game assets,
generate `<name>.png.ts` import wrappers, and render a contact sheet for visual review.

Usage:
    python3 templates/tools/prep-ui-art.py \
        --raw-dir <scratch>/ui-art-raw \
        --out-root templates/styles \
        --sheet <scratch>/batch1-ui-art-sheet.png \
        --kits dark-fantasy pixel-crisp wuxia-ink scifi-holo
"""

from __future__ import annotations

import argparse
from collections import deque
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFont

ASSETS = [
    "panel-frame",
    "button-frame",
    "bar-frame",
    "slot-frame",
    "ornament-divider",
    "surface-tex",
]

HOLLOW_ASSETS = {"panel-frame", "bar-frame", "slot-frame"}
CONTAIN_ASSETS = {"ornament-divider"}
OPAQUE_ASSETS = {"surface-tex"}

CANONICAL_SIZES = {
    "panel-frame": (512, 512),
    "button-frame": (512, 160),
    "bar-frame": (512, 128),
    "slot-frame": (256, 256),
    "ornament-divider": (512, 64),
    "surface-tex": (512, 512),
}

PIXEL_SIZES = {
    "panel-frame": (64, 64),
    "button-frame": (64, 24),
    "bar-frame": (96, 20),
    "slot-frame": (32, 32),
    "ornament-divider": (96, 16),
    "surface-tex": (64, 64),
}

PIXEL_KITS = {"pixel-crisp"}


def clear_enclosed_gray_center(arr: np.ndarray) -> np.ndarray:
    """Safety net: if BiRefNet left an enclosed neutral light-gray center opaque, flood-fill it to alpha=0."""
    h, w, _ = arr.shape
    cy, cx = h // 2, w // 2
    patch = arr[max(0, cy - 4):min(h, cy + 5), max(0, cx - 4):min(w, cx + 5)]
    if patch[:, :, 3].mean() < 128:
        return arr

    mean_rgb = patch[:, :, :3].mean(axis=(0, 1))
    sat = float(mean_rgb.max() - mean_rgb.min())
    lum = float(mean_rgb.mean())
    if sat > 18.0 or lum < 175.0 or lum > 245.0:
        return arr

    out = arr.copy()
    visited = np.zeros((h, w), dtype=bool)
    q: deque[tuple[int, int]] = deque([(cy, cx)])
    visited[cy, cx] = True

    while q:
        y, x = q.popleft()
        r, g, b, a = [int(v) for v in out[y, x]]
        if a < 10:
            continue
        if max(r, g, b) - min(r, g, b) > 24:
            continue
        if abs((r + g + b) / 3.0 - lum) > 28:
            continue
        out[y, x, 3] = 0
        for ny, nx in ((y - 1, x), (y + 1, x), (y, x - 1), (y, x + 1)):
            if 0 <= ny < h and 0 <= nx < w and not visited[ny, nx]:
                visited[ny, nx] = True
                q.append((ny, nx))
    return out


def defringe_matte(arr: np.ndarray, matte_rgb: tuple[float, float, float] = (216.0, 216.0, 216.0)) -> np.ndarray:
    """Decontaminate neutral-gray background matte on semi-transparent cutout edge pixels."""
    out = arr.astype(np.float32)
    alpha = out[:, :, 3] / 255.0
    fringe = (out[:, :, 3] >= 10) & (out[:, :, 3] < 245)
    if np.any(fringe):
        matte = np.array(matte_rgb, dtype=np.float32)
        a = np.clip(alpha[fringe, None], 0.15, 1.0)
        unmatted = (out[fringe, :3] - (1.0 - alpha[fringe, None]) * matte) / a
        out[fringe, :3] = np.clip(unmatted, 0.0, 255.0)
    # Zero RGB on fully transparent pixels to avoid bilinear edge bleeding.
    empty = out[:, :, 3] < 10
    out[empty] = 0.0
    return np.clip(np.round(out), 0, 255).astype(np.uint8)


def trim_alpha(arr: np.ndarray, threshold: int = 10) -> np.ndarray:
    ys, xs = np.where(arr[:, :, 3] >= threshold)
    if len(xs) == 0 or len(ys) == 0:
        return arr
    return arr[int(ys.min()):int(ys.max()) + 1, int(xs.min()):int(xs.max()) + 1]


def quantize_pixel_rgba(im: Image.Image, max_colors: int = 24, opaque: bool = False) -> Image.Image:
    """Hard binary alpha + clean <=24-color adaptive palette without dither smear."""
    arr = np.array(im.convert("RGBA"))
    if opaque:
        arr[:, :, 3] = 255
        rgb = Image.fromarray(arr[:, :, :3], mode="RGB")
        q = rgb.quantize(colors=max_colors, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE).convert("RGB")
        out = np.dstack([np.array(q), np.full((arr.shape[0], arr.shape[1], 1), 255, dtype=np.uint8)])
        return Image.fromarray(out, mode="RGBA")

    mask = arr[:, :, 3] >= 128
    arr[~mask] = 0
    arr[mask, 3] = 255
    if not np.any(mask):
        return Image.fromarray(arr, mode="RGBA")

    # Build a compact RGB strip of only opaque pixels so transparent black never steals palette entries.
    opaque_rgb = arr[mask, :3]
    strip = Image.fromarray(opaque_rgb.reshape(1, -1, 3), mode="RGB")
    q_strip = strip.quantize(colors=max_colors, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE).convert("RGB")
    arr[mask, :3] = np.array(q_strip).reshape(-1, 3)
    return Image.fromarray(arr, mode="RGBA")


def normalize_asset(raw_path: Path, asset: str, is_pixel: bool) -> Image.Image:
    im = Image.open(raw_path).convert("RGBA")
    arr = np.array(im)

    if asset in OPAQUE_ASSETS:
        arr[:, :, 3] = 255
        target_w, target_h = PIXEL_SIZES[asset] if is_pixel else CANONICAL_SIZES[asset]
        resample = Image.Resampling.BOX if is_pixel else Image.Resampling.LANCZOS
        resized = Image.fromarray(arr, mode="RGBA").resize((target_w, target_h), resample=resample)
        if is_pixel:
            return quantize_pixel_rgba(resized, max_colors=24, opaque=True)
        return resized

    if asset in HOLLOW_ASSETS:
        arr = clear_enclosed_gray_center(arr)
    arr = defringe_matte(arr)
    arr = trim_alpha(arr, threshold=10)

    trimmed = Image.fromarray(arr, mode="RGBA")
    target_w, target_h = PIXEL_SIZES[asset] if is_pixel else CANONICAL_SIZES[asset]
    resample = Image.Resampling.BOX if is_pixel else Image.Resampling.LANCZOS

    if asset in CONTAIN_ASSETS:
        scale = min(target_w / trimmed.width, target_h / trimmed.height)
        nw = max(1, int(round(trimmed.width * scale)))
        nh = max(1, int(round(trimmed.height * scale)))
        scaled = trimmed.resize((nw, nh), resample=resample)
        canvas = Image.new("RGBA", (target_w, target_h), (0, 0, 0, 0))
        canvas.paste(scaled, ((target_w - nw) // 2, (target_h - nh) // 2))
        out = canvas
    else:
        # 9-slice frames sit flush with the canvas edges so border-image slices align cleanly.
        out = trimmed.resize((target_w, target_h), resample=resample)

    if is_pixel:
        return quantize_pixel_rgba(out, max_colors=24, opaque=False)

    out_arr = np.array(out)
    out_arr[out_arr[:, :, 3] < 10] = 0
    return Image.fromarray(out_arr, mode="RGBA")


def write_wrapper(ts_path: Path, slug: str, asset: str, is_pixel: bool) -> None:
    usage = "pixel" if is_pixel else "color"
    content = (
        "import { file } from '@origingame/engine/author';\n\n"
        "export default file.import({\n"
        '  "kind": "texture",\n'
        f'  "source": "{slug}/art/{asset}.png",\n'
        f'  "usage": "{usage}",\n'
        '  "conform": { "kind": "off" }\n'
        "});\n"
    )
    ts_path.write_text(content, encoding="utf-8")


def make_split_checker(w: int, h: int, cell: int = 12) -> Image.Image:
    """Left half dark checker, right half light checker for inspecting alpha fringes on both grounds."""
    yy, xx = np.indices((h, w))
    par = ((xx // cell) + (yy // cell)) % 2
    img = np.zeros((h, w, 3), dtype=np.uint8)
    dark_a, dark_b = (22, 24, 30), (34, 38, 46)
    light_a, light_b = (212, 214, 218), (234, 236, 240)
    left = xx < (w // 2)
    for c in range(3):
        img[:, :, c] = np.where(
            left,
            np.where(par == 0, dark_a[c], dark_b[c]),
            np.where(par == 0, light_a[c], light_b[c]),
        )
    return Image.fromarray(img, mode="RGB")


def render_contact_sheet(out_root: Path, kits: list[str], sheet_path: Path) -> None:
    cell_w, cell_h = 280, 240
    header_h = 44
    label_w = 150
    pad = 14
    total_w = label_w + len(ASSETS) * (cell_w + pad) + pad
    total_h = header_h + len(kits) * (cell_h + pad) + pad

    sheet = Image.new("RGB", (total_w, total_h), (14, 15, 19))
    draw = ImageDraw.Draw(sheet)
    font = ImageFont.load_default()

    for col, asset in enumerate(ASSETS):
        x = label_w + pad + col * (cell_w + pad)
        draw.text((x + 8, 14), asset, fill=(230, 234, 242), font=font)

    for row, slug in enumerate(kits):
        y = header_h + pad + row * (cell_h + pad)
        is_pixel = slug in PIXEL_KITS
        draw.text((16, y + cell_h // 2 - 12), slug, fill=(245, 224, 175), font=font)
        draw.text((16, y + cell_h // 2 + 6), "4x NEAREST" if is_pixel else "HD", fill=(150, 160, 176), font=font)

        for col, asset in enumerate(ASSETS):
            x = label_w + pad + col * (cell_w + pad)
            checker = make_split_checker(cell_w, cell_h)
            sheet.paste(checker, (x, y))

            p = out_root / slug / "art" / f"{asset}.png"
            im = Image.open(p).convert("RGBA")
            if is_pixel:
                disp = im.resize((im.width * 4, im.height * 4), resample=Image.Resampling.NEAREST)
                if disp.width > cell_w - 16 or disp.height > cell_h - 32:
                    s = min((cell_w - 16) / disp.width, (cell_h - 32) / disp.height)
                    disp = disp.resize((max(1, int(disp.width * s)), max(1, int(disp.height * s))), resample=Image.Resampling.NEAREST)
            else:
                s = min((cell_w - 16) / im.width, (cell_h - 32) / im.height)
                disp = im.resize((max(1, int(im.width * s)), max(1, int(im.height * s))), resample=Image.Resampling.LANCZOS)

            px = x + (cell_w - disp.width) // 2
            py = y + (cell_h - 20 - disp.height) // 2
            sheet.paste(disp, (px, py), disp)
            draw.rectangle([x, y + cell_h - 20, x + cell_w, y + cell_h], fill=(18, 20, 26))
            draw.text((x + 6, y + cell_h - 16), f"{im.width}x{im.height}", fill=(190, 200, 214), font=font)

    sheet_path.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(sheet_path)
    print(f"wrote contact sheet: {sheet_path} ({total_w}x{total_h})")


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--raw-dir", type=Path, required=True)
    parser.add_argument("--out-root", type=Path, required=True)
    parser.add_argument("--sheet", type=Path, required=True)
    parser.add_argument("--kits", nargs="+", required=True)
    args = parser.parse_args()

    for slug in args.kits:
        is_pixel = slug in PIXEL_KITS
        art_dir = args.out_root / slug / "art"
        art_dir.mkdir(parents=True, exist_ok=True)
        for asset in ASSETS:
            raw_path = args.raw_dir / slug / f"{asset}.png"
            if not raw_path.exists():
                raise FileNotFoundError(f"missing raw image: {raw_path}")
            out_im = normalize_asset(raw_path, asset, is_pixel)
            out_png = art_dir / f"{asset}.png"
            out_im.save(out_png, optimize=True)
            write_wrapper(art_dir / f"{asset}.png.ts", slug, asset, is_pixel)
            arr = np.array(out_im)
            opaque_pct = float((arr[:, :, 3] > 128).mean() * 100.0)
            uniq = len(np.unique(arr[arr[:, :, 3] > 0].reshape(-1, 4), axis=0)) if np.any(arr[:, :, 3] > 0) else 0
            print(f"prepared {slug}/art/{asset}.png ({out_im.width}x{out_im.height}, opaque={opaque_pct:5.1f}%, colors={uniq})")

    render_contact_sheet(args.out_root, args.kits, args.sheet)


if __name__ == "__main__":
    main()
