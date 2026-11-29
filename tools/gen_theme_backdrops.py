# -*- coding: utf-8 -*-
"""Фоны для всех тем «Искры»: мягкие переливы без external image API."""
import os

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

W, H = 1280, 720
yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)

THEMES = {
    "iskra": ((8, 10, 12), [((0.18, 0.10), (0.55, 0.70), (255, 138, 43), 0.42), ((0.80, 0.85), (0.50, 0.65), (120, 40, 20), 0.30)]),
    "day": ((238, 234, 224), [((0.20, 0.10), (0.60, 0.70), (255, 220, 170), 0.22), ((0.80, 0.85), (0.50, 0.60), (215, 195, 165), 0.18)]),
    "graphite": ((10, 11, 12), [((0.20, 0.10), (0.55, 0.70), (140, 150, 160), 0.20), ((0.80, 0.85), (0.50, 0.60), (80, 90, 100), 0.20)]),
    "ocean": ((6, 16, 26), [((0.18, 0.10), (0.55, 0.70), (40, 130, 210), 0.45), ((0.80, 0.85), (0.50, 0.65), (20, 80, 150), 0.32)]),
    "sunset": ((22, 10, 12), [((0.18, 0.10), (0.55, 0.70), (255, 90, 70), 0.45), ((0.80, 0.85), (0.50, 0.65), (140, 40, 60), 0.30)]),
    "forest": ((6, 16, 11), [((0.18, 0.10), (0.55, 0.70), (60, 170, 110), 0.40), ((0.80, 0.85), (0.50, 0.65), (20, 90, 60), 0.30)]),
    "mint": ((235, 246, 242), [((0.18, 0.10), (0.55, 0.70), (120, 210, 190), 0.22), ((0.80, 0.85), (0.50, 0.60), (180, 225, 215), 0.18)]),
    "cocoa": ((20, 15, 12), [((0.18, 0.10), (0.55, 0.70), (200, 140, 90), 0.40), ((0.80, 0.85), (0.50, 0.65), (110, 70, 45), 0.30)]),
    "glass": ((3, 10, 18), [((0.18, 0.10), (0.55, 0.70), (28, 150, 190), 0.26), ((0.62, 0.78), (0.50, 0.70), (60, 60, 190), 0.22), ((0.85, 0.15), (0.40, 0.55), (110, 70, 180), 0.16), ((0.45, 0.45), (0.38, 0.50), (20, 110, 130), 0.14)]),
    "neumorph": ((225, 230, 236), [((0.18, 0.10), (0.55, 0.70), (205, 215, 225), 0.20), ((0.80, 0.85), (0.50, 0.60), (190, 200, 212), 0.20)]),
}

out_dir = os.path.join(
    os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
    "assets",
    "theme_bg",
)
os.makedirs(out_dir, exist_ok=True)

for name, (base_color, blobs) in THEMES.items():
    base = np.zeros((H, W, 3), dtype=np.float32)
    base[:] = np.array(base_color, dtype=np.float32)
    for (cx, cy), (rx, ry), color, strength in blobs:
        d = ((xx - cx * W) / (rx * W)) ** 2 + ((yy - cy * H) / (ry * H)) ** 2
        w = np.exp(-(d ** 1.5)) * strength
        base += w[..., None] * np.array(color, dtype=np.float32)

    # Одна мягкая световая дуга как блик на стекле.
    arc = Image.new("L", (W, H), 0)
    ImageDraw.Draw(arc).arc(
        (W * 0.05, -H * 0.35, W * 0.85, H * 0.65), 190, 350, fill=110, width=26
    )
    arc = np.array(arc.filter(ImageFilter.GaussianBlur(46)), dtype=np.float32) / 255.0
    base += arc[..., None] * np.array([36, 60, 78], dtype=np.float32)

    vig = 1.0 - 0.22 * (((xx / W) - 0.5) ** 2 + ((yy / H) - 0.5) ** 2) * 2.5
    base *= np.clip(vig, 0.7, 1.0)[..., None]
    img = Image.fromarray(np.clip(base, 0, 255).astype(np.uint8))
    img = img.filter(ImageFilter.GaussianBlur(1.0))
    path = os.path.join(out_dir, f"{name}.jpg")
    img.save(path, quality=86, optimize=True)
    print(name, os.path.getsize(path))
