#!/usr/bin/env python3
"""ShapePilot file type icons (1.15.4): a sheet with a folded corner, the ShapePilot logo and a
coloured band with the type's abbreviation. Writes SVG sources, PNGs for the freedesktop icon
theme (hicolor/<size>/mimetypes) and Windows .ico files. Needs rsvg-convert and Pillow.

Run from the repository root: python3 assets/file-icons/make_icons.py
"""
import io, os, re, subprocess
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
TYPES = [  # file name part, abbreviation, band colour
    ("drawing", "SPDX", "#1f5fbf"),
    ("template", "SPTX", "#2e8b3a"),
    ("stencil", "SPSS", "#e07b00"),
    ("other", "", "#8a8a8a"),
]
SIZES = [16, 24, 32, 48, 64, 128, 256]
ICO_SIZES = [16, 24, 32, 48, 64, 128, 256]

logo_src = open(os.path.join(ROOT, "assets/app-icon/shapepilot.svg"), encoding="utf-8").read()
body = logo_src[logo_src.index(">") + 1 : logo_src.index("<metadata")]
body = body.replace('id="bg"', 'id="lbg"').replace("url(#bg)", "url(#lbg)").replace('id="grid"', 'id="lgrid"').replace("url(#grid)", "url(#lgrid)")


def svg(abbr, colour, small):
    # Sheet 256 x 256 canvas: page from x 40 to 216, y 12 to 244, corner 52.
    fold = 52
    sheet = f"M40 12 H{216 - fold} L216 {12 + fold} V244 H40 Z"
    corner = f"M{216 - fold} 12 V{12 + fold} H216 Z"
    band_y = 172 if not small else 160
    text = ""
    if abbr and not small:
        text = (f'<text x="128" y="{band_y + 52}" font-family="DejaVu Sans" font-weight="bold" '
                f'font-size="44" fill="#ffffff" text-anchor="middle">{abbr}</text>')
    logo = f'<svg x="62" y="{40 if not small else 34}" width="{132 if not small else 128}" height="{132 if not small else 128}" viewBox="0 0 256 256">{body}</svg>'
    if not abbr:
        logo = ""  # other files (Visio, draw.io) in the recent list: a plain grey sheet
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" width="256" height="256">
<path d="{sheet}" fill="#ffffff" stroke="#6b7280" stroke-width="{6 if small else 4}" stroke-linejoin="round"/>
<rect x="42" y="{band_y}" width="172" height="{242 - band_y}" fill="{colour}"/>
<path d="{corner}" fill="#d9dde3" stroke="#6b7280" stroke-width="{6 if small else 4}" stroke-linejoin="round"/>
{logo}
{text}
</svg>
'''


def render(svg_text, size):
    png = subprocess.run(["rsvg-convert", "-w", str(size), "-h", str(size)], input=svg_text.encode(), capture_output=True, check=True).stdout
    return png


for name, abbr, colour in TYPES:
    big, small = svg(abbr, colour, False), svg(abbr, colour, True)
    open(os.path.join(HERE, f"shapepilot-{name}.svg"), "w", encoding="utf-8").write(big)
    images = []
    for s in SIZES:
        png = render(small if s <= 24 else big, s)
        if name != "other":
            d = os.path.join(ROOT, f"assets/app-icon/hicolor/{s}x{s}/mimetypes")
            os.makedirs(d, exist_ok=True)
            open(os.path.join(d, f"application-x-shapepilot-{name}.png"), "wb").write(png)
        if s in (32, 64):
            open(os.path.join(HERE, f"shapepilot-{name}-{s}.png"), "wb").write(png)
        images.append(Image.open(io.BytesIO(png)).convert("RGBA"))
    if name != "other":
        largest = images[-1]
        largest.save(os.path.join(HERE, f"shapepilot-{name}.ico"), sizes=[(s, s) for s in ICO_SIZES], append_images=images[:-1])
print("ok")
