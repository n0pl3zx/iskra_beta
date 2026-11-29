"""Генерирует RGBA-лист эмодзи из системного шрифта Segoe UI Emoji.

Порядок должен совпадать с массивом EMOJIS в src/app.rs.
"""
import os

from PIL import Image, ImageDraw, ImageFont

CELL = 96
COLS, ROWS = 8, 6
FONT_SIZE = 68

EMOJIS = [
    "😀", "😄", "😁", "😊", "🙂", "😉", "😍", "🤔", "😎", "😢", "😭", "😡", "🤯", "👍",
    "👎", "👏", "🙏", "💪", "🤝", "🔥", "💯", "❤️", "💔", "🎉", "🎁", "☕", "🍕", "🌙",
    "☀️", "⚡", "⭐", "🚀", "✨", "🤗", "😅", "😴", "🤣", "😇", "🤩", "🥳", "😱", "🥺",
    "😬", "🙃", "🧠", "💎", "🎧", "🍺",
]

FONT = "C:/Windows/Fonts/seguiemj.ttf"
sheet = Image.new("RGBA", (CELL * COLS, CELL * ROWS), (0, 0, 0, 0))

SUPERSAMPLE = 4
PAD = 6

# В Segoe UI Emoji у сердечек есть косой блик оранжевого цвета.
# В макете его нет, поэтому заменяем его на основной красный.
HEART_RED = (232, 18, 36)


def remove_heart_shine(img):
    px = img.load()
    for y in range(img.height):
        for x in range(img.width):
            r, g, b, a = px[x, y]
            if a > 0 and r >= 180 and 28 <= g <= 170 and 40 <= b <= 160:
                px[x, y] = (HEART_RED[0], HEART_RED[1], HEART_RED[2], a)
    return img


for i, emoji in enumerate(EMOJIS):
    col, row = i % COLS, i // COLS

    # Рисуем крупно, обрезаем прозрачные поля и вписываем в ячейку.
    # Так все эмодзи выглядят одного размера: и квадратные лица, и
    # вытянутые сердца или ракеты.
    big = CELL * SUPERSAMPLE
    tmp = Image.new("RGBA", (big * 2, big * 2), (0, 0, 0, 0))
    tmp_draw = ImageDraw.Draw(tmp)
    font = ImageFont.truetype(FONT, big)
    tmp_draw.text(
        (big, big),
        emoji,
        font=font,
        anchor="mm",
        embedded_color=True,
    )
    box = tmp.getbbox()
    if box is None:
        continue
    glyph = tmp.crop(box)
    limit = CELL - PAD * 2
    scale = min(limit / glyph.width, limit / glyph.height)
    glyph = glyph.resize(
        (max(1, round(glyph.width * scale)), max(1, round(glyph.height * scale))),
        Image.LANCZOS,
    )
    if "\u2764" in emoji:
        glyph = remove_heart_shine(glyph)
    x = col * CELL + (CELL - glyph.width) // 2
    y = row * CELL + (CELL - glyph.height) // 2
    sheet.alpha_composite(glyph, (x, y))

out = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "assets")
os.makedirs(out, exist_ok=True)
sheet.tobytes()
with open(os.path.join(out, "emoji_sheet.rgba"), "wb") as f:
    f.write(sheet.tobytes())
sheet.save(os.path.join(out, "emoji_sheet_preview.png"))
print(f"ok: {len(EMOJIS)} emoji, {sheet.width}x{sheet.height}")
