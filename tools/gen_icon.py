# -*- coding: utf-8 -*-
"""Создаёт assets/iskra.ico — янтарный круг с искрой (как логотип входа)."""
import os

from PIL import Image, ImageDraw

OUT = os.path.join(
    os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
    "assets",
    "iskra.ico",
)
SIZE = 256
SS = 4  # сверхдискретизация для сглаживания

AMBER = (255, 138, 43, 255)
DARK = (26, 14, 4, 255)

img = Image.new("RGBA", (SIZE * SS, SIZE * SS), (0, 0, 0, 0))
d = ImageDraw.Draw(img)

c = SIZE * SS / 2.0
r_circle = SIZE * SS * 0.47
r_star = SIZE * SS * 0.25
a = 0.24 * r_star

d.ellipse(
    (c - r_circle, c - r_circle, c + r_circle, c + r_circle),
    fill=AMBER,
)
d.polygon(
    [(c, c - r_star), (c + a, c), (c, c + r_star), (c - a, c)],
    fill=DARK,
)
d.polygon(
    [(c - r_star, c), (c, c - a), (c + r_star, c), (c, c + a)],
    fill=DARK,
)

img = img.resize((SIZE, SIZE), Image.LANCZOS)
img.save(OUT, format="ICO", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
print("ok:", OUT, os.path.getsize(OUT))
