#!/usr/bin/env python3
"""Regenerate the original DiskForge icons in a new staging directory.

Requires Inkscape and Pillow. Never writes to src-tauri/icons automatically.
"""
from pathlib import Path
import argparse
import io
import struct
import subprocess

from PIL import Image

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("staging", type=Path, help="new directory, must not exist")
args = parser.parse_args()
stage = args.staging.resolve()
stage.mkdir(parents=False, exist_ok=False)
source = Path(__file__).resolve().parents[1] / "src-tauri/icons/diskforge-logo.svg"
master = stage / "master.png"
out = stage / "icons"
out.mkdir()
subprocess.run(
    ["inkscape", str(source), "--export-type=png",
     f"--export-filename={master}", "--export-width=2048", "--export-height=2048"],
    check=True,
)
with Image.open(master) as original:
    im = original.convert("RGBA")

def png(n):
    f = io.BytesIO()
    im.resize((n, n), Image.Resampling.LANCZOS).save(f, format="PNG", optimize=True)
    return f.getvalue()

dims = {"128x128.png": 128, "128x128@2x.png": 256, "32x32.png": 32,
        "StoreLogo.png": 50, "icon.png": 512}
dims.update({f"Square{n}x{n}Logo.png": n for n in (107, 142, 150, 284, 30, 310, 44, 71, 89)})
for name, n in dims.items():
    (out / name).write_bytes(png(n))
sizes = [32, 16, 24, 48, 64, 256]
payloads = [png(n) for n in sizes]
offset = 6 + 16 * len(sizes)
headers = []
for n, b in zip(sizes, payloads):
    headers.append(struct.pack("<4B2H2I", n % 256, n % 256, 0, 0, 0, 32, len(b), offset))
    offset += len(b)
(out / "icon.ico").write_bytes(struct.pack("<3H", 0, 1, len(sizes))
                                + b"".join(headers) + b"".join(payloads))
b = png(512)
(out / "icon.icns").write_bytes(struct.pack(">4sI4sI", b"icns", len(b) + 16, b"ic09", len(b) + 8) + b)

for name, n in dims.items():
    with Image.open(out / name) as i:
        i.load()
        assert i.mode == "RGBA" and i.size == (n, n), name
        assert i.getpixel((0, 0))[3] == 0 and i.getpixel((n // 2, n // 2))[3] == 255, name
with Image.open(out / "icon.ico") as ico:
    assert ico.ico.sizes() == {(n, n) for n in sizes}
    for n in sizes:
        i = ico.ico.getimage((n, n))
        i.load()
        assert i.size == (n, n) and i.mode == "RGBA"
        assert i.getpixel((0, 0))[3] <= (2 if n == 16 else 0)
with Image.open(out / "icon.icns") as i:
    i.load()
    assert i.size == (512, 512) and i.mode == "RGBA" and i.getpixel((0, 0))[3] == 0
assert len(list(out.iterdir())) == 16
print("16 icons validated in staging; review before replacing packaging assets.")
