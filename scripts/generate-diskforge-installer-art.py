#!/usr/bin/env python3
"""Regenerate the DiskForge NSIS wizard art into a new staging directory.

Requires Inkscape and Pillow. Never overwrites repository assets.
The existing product logo remains unchanged; only the wizard art has a
mineral-jade / dusty-lilac / muted-coral colourway. No embedded text.
"""
from pathlib import Path
import argparse
import io
import struct
import subprocess

from PIL import Image, ImageDraw

INK = "#27233D"
INK_PANEL = "#312C49"
IVORY = "#F8F5F1"
JADE = "#80C9B0"
LILAC = "#ABA1CC"
CORAL = "#D98F84"
INK_LINE = "#55516C"
PALE_LINE = "#D9D4DD"
SCALE = 4


def render_emblem(source):
    svg = source.read_text(encoding="utf-8")
    # Render a wizard-only colourway of the original owned emblem.
    svg = svg.replace("#0C0E12", INK_PANEL)
    svg = svg.replace("#262A33", INK_LINE)
    svg = svg.replace("#F97316", JADE)
    svg = svg.replace("#FCF9F3", IVORY)
    svg = svg.replace('fill="' + JADE + '" stroke="' + INK_PANEL + '"',
                      'fill="' + CORAL + '" stroke="' + INK_PANEL + '"')
    result = subprocess.run(
        ["inkscape", "--pipe", "--export-type=png", "--export-filename=-",
         "--export-width=512", "--export-height=512"],
        input=svg.encode("utf-8"), stdout=subprocess.PIPE, check=True,
    )
    with Image.open(io.BytesIO(result.stdout)) as original:
        original.load()
        assert original.size == (512, 512) and original.mode == "RGBA"
        return original.copy()


def art(emblem, size, sidebar):
    canvas = Image.new("RGB", tuple(n * SCALE for n in size),
                       INK if sidebar else IVORY)
    draw = ImageDraw.Draw(canvas)

    def rounded(box, radius, fill):
        draw.rounded_rectangle(tuple(n * SCALE for n in box),
                               radius=radius * SCALE, fill=fill)

    def rect(box, fill):
        draw.rectangle(tuple(n * SCALE for n in box), fill=fill)

    def logo(x, y, n):
        item = emblem.resize((n * SCALE, n * SCALE), Image.Resampling.LANCZOS)
        canvas.paste(item, (x * SCALE, y * SCALE), item)

    if sidebar:
        # A calm vertical banner: the existing emblem and three mineral
        # storage accents, separate from the native wizard instructions.
        rect((0, 0, 163, 3), JADE)
        logo(24, 55, 116)
        rect((25, 196, 138, 197), INK_LINE)
        rounded((25, 225, 138, 232), 3, JADE)
        rounded((25, 245, 112, 252), 3, LILAC)
        rounded((25, 265, 87, 272), 3, CORAL)
    else:
        # The right-side NSIS header area: use a quiet neutral surface and
        # the same restrained accents; native text is not part of this bitmap.
        rect((0, 55, 149, 56), PALE_LINE)
        rounded((13, 14, 70, 19), 2, JADE)
        rounded((13, 25, 56, 30), 2, LILAC)
        rounded((13, 36, 42, 41), 2, CORAL)
        logo(97, 3, 50)
    return canvas.resize(size, Image.Resampling.LANCZOS)


def bitmap_bytes(image):
    result = io.BytesIO()
    image.save(result, format="BMP")
    data = result.getvalue()
    width, height = image.size
    # Tauri/NSIS expects a bitmap: validate an opaque 24-bit BI_RGB DIB.
    assert data[:2] == b"BM"
    assert struct.unpack_from("<I", data, 2)[0] == len(data)
    assert struct.unpack_from("<IiiHHI", data, 14) == (
        40, width, height, 1, 24, 0)
    with Image.open(io.BytesIO(data)) as decoded:
        decoded.load()
        assert decoded.format == "BMP" and decoded.mode == "RGB"
        assert decoded.size == image.size and decoded.tobytes() == image.tobytes()
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("staging", type=Path, help="new directory, must not exist")
    args = parser.parse_args()
    stage = args.staging.resolve()
    stage.mkdir(parents=False, exist_ok=False)
    source = Path(__file__).resolve().parents[1] / "src-tauri/icons/diskforge-logo.svg"
    emblem = render_emblem(source)
    (stage / "header.bmp").write_bytes(bitmap_bytes(art(emblem, (150, 57), False)))
    (stage / "sidebar.bmp").write_bytes(bitmap_bytes(art(emblem, (164, 314), True)))
    print("Both opaque 24-bit installer bitmaps validated in staging; review before replacing assets.")


if __name__ == "__main__":
    main()
