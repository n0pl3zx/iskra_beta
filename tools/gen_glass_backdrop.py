# -*- coding: utf-8 -*-
"""Создаёт фон для темы «жидкое стекло» без внешних генераторов."""
import os

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

W, H = 1280, 720
yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
base = np.zeros((H, W, 3), dtype=np.float32)
base[:] = np.array([4, 12, 22], dtype=np.float32)


def blob(cx, cy, rx, ry, color, power=1.6, strength=1.0):
    global base
    d = ((xx - cx) / rx) ** 2 + ((yy - cy) / ry) ** 2
    w = np.exp(-(d ** power)) * strength
    base += w[..., None] * np.array(color, dtype=np.float32)


blob(W * 0.18, H * 0.10, W * 0.55, H * 0.70, (28, 150, 190), 1.5, 0.42)
blob(W * 0.62, H * 0.78, W * 0.50, H * 0.70, (60, 60, 190), 1.4, 0.38)
blob(W * 0.85, H * 0.15, W * 0.40, H * 0.55, (110, 70, 180), 1.6, 0.28)
blob(W * 0.45, H * 0.45, W * 0.38, H * 0.50, (20, 110, 130), 1.8, 0.24)

# Мягкие световые дуги — блики на краях «стекла».
arc = Image.new("L", (W, H), 0)
d = ImageDraw.Draw(arc)
for box, width, value in [
    ((W * 0.05, -H * 0.35, W * 0.85, H * 0.65), 26, 120),
    ((W * 0.45, H * 0.25, W * 1.25, H * 1.05), 22, 90),
    ((W * 0.20, H * 0.45, W * 0.95, H * 1.20), 18, 70),
]:
    d.arc(box, 190, 350, fill=value, width=width)
arc = np.array(arc.filter(ImageFilter.GaussianBlur(42)), dtype=np.float32) / 255.0
base += arc[..., None] * np.array([50, 90, 115], dtype=np.float32)

# Лёгкое затемнение по краям, чтобы текст читался.
vig = 1.0 - 0.32 * (((xx / W) - 0.5) ** 2 + ((yy / H) - 0.5) ** 2) * 2.5
base *= np.clip(vig, 0.6, 1.0)[..., None]

img = Image.fromarray(np.clip(base, 0, 255).astype(np.uint8), "RGB")
img = img.filter(ImageFilter.GaussianBlur(1.2))
out = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "assets")
os.makedirs(out, exist_ok=True)
path = os.path.join(out, "glass_backdrop.jpg")
img.save(path, quality=88, optimize=True)
print("ok:", path, os.path.getsize(path))
