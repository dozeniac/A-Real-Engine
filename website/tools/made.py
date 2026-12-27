"""Draws the picture of the front page that shows the things of the Platformer
three times: smooth, in pixel art and as ASCII. They lie on top of each other
there, so everything has to be at the same place in all of them.
    python website/tools/made.py
Afterwards, run small.py and update.mjs."""
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

root = Path(__file__).resolve().parent.parent.parent
things = root / "crates/real_demos/src/platformer/pictures"
images = root / "website/img"
SIZE = (1600, 760)
GROUND = 650
SKY = "#8ccff2"
# Name, where its middle is, how large, how far in front.
SCENE = [("hut", 285, 0.88, 0), ("tree", 815, 0.86, 0), ("palm", 1345, 0.92, 0),
         ("chest", 590, 1.7, 55), ("crab", 1075, 1.9, 55), ("barrel", 1450, 1.3, 55)]

# Every letter covers this many pixels, and is picked by how light it is there.
CELL = (8, 16)
LETTERS = ":;clodxkO0KXNM"
NIGHT = "#10142c"


def thing(name, scale, in_pixels):
    """One thing, `scale` times as large, smooth or in pixel art."""
    smooth = Image.open(things / f"{name}.jpg").convert("RGB")
    size = tuple(round(side * scale) for side in smooth.size)
    if in_pixels:
        return Image.open(things / f"{name}_pixel.png").convert("RGBA").resize(size, Image.NEAREST)
    smooth.putalpha(Image.open(things / f"{name}_alpha.png").convert("L"))
    return smooth.convert("RGBa").resize(size, Image.LANCZOS).convert("RGBA")


def scene(in_pixels):
    """All things at their places, with nothing behind them."""
    whole = Image.new("RGBA", SIZE)
    for name, x, scale, front in SCENE:
        one = thing(name, scale, in_pixels)
        whole.alpha_composite(one, (round(x - one.width / 2), GROUND + front - one.height))
    return whole


def in_letters(picture):
    """The same picture made of colored letters."""
    columns, rows = SIZE[0] // CELL[0], SIZE[1] // CELL[1]
    # Colors count as much as they cover, so that edges do not get dark.
    cells = np.asarray(picture.convert("RGBa").resize((columns, rows), Image.BOX), dtype=float)
    covered = cells[..., 3:] / 255
    colors = cells[..., :3] / np.maximum(covered, 0.01)
    light = colors @ (0.299, 0.587, 0.114) / 255
    seen = covered[..., 0] > 0.4
    low, high = np.percentile(light[seen], (3, 97))
    # What is dark still needs letters that can be seen on the night behind it.
    light = np.clip((light - low) / (high - low), 0, 1) ** 0.6
    # The letter already says how light it is, so the color stays strong.
    strong = colors * (225 / np.maximum(colors.max(axis=2, keepdims=True), 60))
    colors = np.clip(strong * (0.72 + 0.45 * light[..., None]), 0, 255).astype(int)

    whole = Image.new("RGB", SIZE, NIGHT)
    draw = ImageDraw.Draw(whole)
    face = ImageFont.truetype(str(root / "website/tools/fonts/Hack-Regular.ttf"), 14)
    for row, column in zip(*np.nonzero(seen)):
        letter = LETTERS[round(light[row, column] * (len(LETTERS) - 1))]
        middle = ((column + 0.5) * CELL[0], (row + 0.5) * CELL[1])
        draw.text(middle, letter, font=face, fill=tuple(colors[row, column]), anchor="mm")
    return whole


def on_sky(picture):
    whole = Image.new("RGBA", SIZE, SKY)
    whole.alpha_composite(picture)
    return whole.convert("RGB")


smooth = scene(False)
for name, picture in [("smooth", on_sky(smooth)), ("pixels", on_sky(scene(True))), ("ascii", in_letters(smooth))]:
    picture.save(images / f"models-{name}.webp", quality=88, method=6)
