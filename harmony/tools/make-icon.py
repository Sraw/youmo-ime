#!/usr/bin/env python3
"""The HarmonyOS app icon (AppScope and entry app_icon.png, and the AppGallery listing icon): the
Android launcher monkey from app/launcher-icon/make_icon.py, square and full-bleed at 1024 px,
since AppGallery wants the listing icon to match the package one and the system applies its own mask.
Usage: make-icon.py app/launcher-icon <out.png>. Needs cairosvg and Pillow."""
import io, sys
sys.path.insert(0, sys.argv[1])
import cairosvg
from PIL import Image
import make_icon as m
size = 1024
full = round(size * 108 / 72)
art = Image.open(io.BytesIO(cairosvg.svg2png(bytestring=m.svg(m.FOREGROUND, m.BACKGROUNDS['']).encode(),
                                             output_width=full, output_height=full))).convert('RGB')
margin = (full - size) // 2
art.crop((margin, margin, margin + size, margin + size)).save(sys.argv[2], optimize=True)
