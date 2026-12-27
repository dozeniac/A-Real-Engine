"""Writes games/quiet_room: a room in the afternoon sun, all of it made from numbers.
`python games/tools/quiet_room/build.py [images]`, then the light:
`cargo run --release -p real_editor -- --light games/quiet_room scenes/main.scene.ron`."""
import math
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from scipy.spatial.transform import Rotation

import textures
from shapes import (Shape, box, curve, cushion, join, lathe, normals, pillow, ripples, rounded_line, sheet, tube, write_glb)

GAME = Path(__file__).resolve().parents[2] / "quiet_room"
# How many meters the images cover.
FLOOR, WALNUT, BRICK, PLASTER = (2.0, 2.0), (1.2, 0.6), (1.84, 1.8), (1.6, 1.6)
CLOTH, LEATHER, MARBLE, METAL, GLAZE = (0.3, 0.3), (0.4, 0.4), (0.9, 0.9), (0.3, 0.15), (0.4, 0.4)

# The room, in meters: its inner half width and depth, and its height.
WIDE, DEEP, HIGH = 3.3, 2.7, 3.0
# The window on the left: from and to along z, and its height.
WINDOW = (-1.75, 1.35, 0.55, 2.62)
# Two pillars part it into three, so that the sun comes in as beams.
PILLAR = 0.24


def openings():
    """Where each of the three windows begins and ends along z."""
    z0, z1 = WINDOW[:2]
    wide = (z1 - z0 - 2 * PILLAR) / 3
    return [(z0 + i * (wide + PILLAR), z0 + i * (wide + PILLAR) + wide) for i in range(3)]


# -------------------------------------------------------------------- the room

def shell():
    z0, z1, y0, y1 = WINDOW
    thick = 0.32
    x = -WIDE - thick / 2
    left = [
        box((thick, y0 + 0.3, DEEP * 2 + 0.8), 0, at=(x, y0 / 2 - 0.15, 0), along="z"),
        box((thick, HIGH - y1 + 0.2, DEEP * 2 + 0.8), 0, at=(x, (HIGH + 0.2 + y1) / 2, 0), along="z"),
        box((thick, y1 - y0 + 0.1, z0 + DEEP + 0.4), 0, at=(x, (y0 + y1) / 2, (z0 - DEEP - 0.4) / 2), along="z"),
        box((thick, y1 - y0 + 0.1, DEEP + 0.4 - z1), 0, at=(x, (y0 + y1) / 2, (z1 + DEEP + 0.4) / 2), along="z"),
    ]
    for _, z in openings()[:2]:
        left.append(box((thick, y1 - y0 + 0.1, PILLAR), 0, at=(x, (y0 + y1) / 2, z + PILLAR / 2), along="z"))
    plaster = left + [
        box((0.3, HIGH + 0.6, DEEP * 2 + 0.8), 0, at=(WIDE + 0.15, HIGH / 2, 0), along="z"),
        box((WIDE * 2 + 0.6, HIGH + 0.6, 0.3), 0, at=(0, HIGH / 2, DEEP + 0.15), along="x"),
        box((WIDE * 2 + 0.9, 0.3, DEEP * 2 + 0.9), 0, at=(0, HIGH + 0.15, 0), along="x"),
    ]
    brick = box((WIDE * 2 + 0.6, HIGH + 0.6, 0.3), 0, at=(0, HIGH / 2, -DEEP - 0.15), along="x")
    ground = box((WIDE * 2 + 0.5, 0.2, DEEP * 2 + 0.5), 0, at=(0, -0.1, 0), along="x")
    beams = [box((0.17, 0.2, DEEP * 2 + 0.1), 0.012, 3, 12, (x, HIGH - 0.09, 0)) for x in (-2.2, -0.75, 0.75, 2.2)]
    beams = [b.bent(lambda p, i=i: p + ripples(p, 0.9, 40 + i)[:, None] * (0.004, 0.004, 0)) for i, b in enumerate(beams)]
    skirt, high = [], 0.09
    skirt.append(box((WIDE * 2, high, 0.018), 0.004, 3, at=(0, high / 2, DEEP - 0.009)))
    skirt.append(box((0.018, high, DEEP * 2), 0.004, 3, at=(WIDE - 0.009, high / 2, 0)))
    skirt.append(box((0.018, high, DEEP * 2), 0.004, 3, at=(-WIDE + 0.009, high / 2, 0)))
    skirt.append(box((WIDE * 2, high, 0.018), 0.004, 3, at=(0, high / 2, -DEEP + 0.009)))
    sill = box((thick + 0.1, 0.045, z1 - z0 + 0.12), 0.008, 3, at=(-WIDE - thick / 2 + 0.06, y0 + 0.012, (z0 + z1) / 2))
    write_glb(GAME / "models/room.glb", {
        "plaster": join(*plaster).images(*PLASTER), "brick": brick.images(*BRICK), "floor": ground.images(*FLOOR),
        "beams": join(*beams).images(*WALNUT), "skirting": join(*skirt), "sill": sill.images(*MARBLE),
    })


def window():
    z0, z1, y0, y1 = WINDOW
    x, bar, deep = -WIDE - 0.2, 0.028, 0.05
    y0 += 0.034
    frame, glass = [], []
    for z0, z1 in openings():
        middle = (z0 + z1) / 2
        for z in (z0 + 0.025, z1 - 0.025):
            frame.append(box((deep + 0.02, y1 - y0, 0.05), 0.004, 3, at=(x, (y0 + y1) / 2, z)))
        for y in (y0 + 0.025, y1 - 0.025):
            frame.append(box((deep + 0.02, 0.05, z1 - z0), 0.004, 3, at=(x, y, middle)))
        frame.append(box((deep, y1 - y0, bar), 0.004, 3, at=(x, (y0 + y1) / 2, middle)))
        for i in range(1, 4):
            frame.append(box((deep, bar, z1 - z0), 0.004, 3, at=(x, y0 + (y1 - y0) * i / 4, middle)))
        glass.append(box((0.006, y1 - y0 - 0.04, z1 - z0 - 0.04), 0.001, 1, at=(x, (y0 + y1) / 2, middle)))
    hinge = openings()[1][0] + 0.025
    handle = join(box((0.012, 0.13, 0.03), 0.004, 3, at=(x + 0.034, 1.42, hinge)),
                  tube(curve([(x + 0.03, 1.45, hinge), (x + 0.07, 1.45, hinge), (x + 0.078, 1.44, hinge), (x + 0.08, 1.33, hinge)]), 0.007))
    write_glb(GAME / "models/window.glb", {"frame": join(*frame).images(*METAL), "handle": handle.images(*METAL), "glass": join(*glass)})


def curtain(wide, high, folds, seed):
    """Hangs from y = 0 and runs along x."""
    rows, columns = 70, folds * 22
    s, t = np.meshgrid(np.linspace(0, 1, columns), np.linspace(0, 1, rows))
    rng = np.random.default_rng(seed)
    phase = s * folds * math.tau + 0.9 * np.sin(s * 7 + rng.random() * 6) + 0.35 * np.sin(s * 17 + t * 1.6)
    deep = 0.03 + 0.026 * t ** 0.7 + 0.012 * np.sin(s * 23 + 2)
    z = np.sin(phase) * deep + 0.3 * deep * np.sin(phase * 2 + 1 + t) + 0.014 * np.sin(s * 9 + t * 5) * t
    x = (s - 0.5) * wide * (1 + 0.07 * t ** 2) + np.cos(phase) * 0.012 * (1 + t)
    y = -t * high + 0.006 * np.sin(phase) * t
    points = np.dstack([x, y, z])
    step = np.linalg.norm(np.diff(points, axis=1), axis=2)
    along = np.concatenate([np.zeros((rows, 1)), np.cumsum(step, 1)], 1)
    return sheet(points, np.dstack([along, t * high]))


def curtains():
    left, right = curtain(0.62, 2.72, 8, 3), curtain(0.5, 2.72, 7, 9)
    rod = tube([(-2.1, 0.03, 0), (-1, 0.03, 0), (0, 0.03, 0), (1, 0.03, 0), (2.1, 0.03, 0)], 0.011, 16)
    rod = join(rod, *(lathe([(0, -0.02), (0.014, -0.016), (0.02, 0), (0.014, 0.016), (0, 0.02)], 20).moved(x, 0.03, 0) for x in (-2.11, 2.11)))
    write_glb(GAME / "models/curtains.glb", {"left": left.images(*CLOTH), "right": right.images(*CLOTH), "rod": rod.images(*METAL)})


# --------------------------------------------------------------------- furniture

def piping(wide, high, round_, y, radius=0.0055):
    line = rounded_line(wide, high, round_, 10)
    return tube([(x, y, z) for x, z in line], radius, 10, True)


def sofa():
    leather, wide = [], 2.16
    leather.append(box((wide, 0.17, 0.86), 0.03, 5, 8, (0, 0.235, 0)))
    for side in (-1, 1):
        arm = cushion((0.2, 0.44, 0.9), 0.065, 0.012, 20 + side, 0.004).moved(side * (wide / 2 - 0.06), 0.4, 0.0)
        leather.append(arm)
    leather.append(cushion((wide - 0.12, 0.42, 0.15), 0.06, 0.004, 25, 0.003).turned("x", -9).moved(0, 0.52, -0.36))
    for side in (-1, 1):
        seat = join(cushion((0.875, 0.17, 0.70), 0.045, 0.03, 31 + side, 0.0055),
                    piping(0.875 - 0.02, 0.70 - 0.02, 0.05, 0.062), piping(0.875 - 0.02, 0.70 - 0.02, 0.05, -0.062))
        leather.append(seat.moved(side * 0.442, 0.405, 0.075))
        back = join(cushion((0.86, 0.46, 0.17), 0.06, 0.045, 36 + side, 0.008), piping(0.85, 0.45, 0.07, 0.045).turned("x", 90))
        leather.append(back.turned("x", -15).moved(side * 0.442, 0.685, -0.215))
    legs = []
    for x in (-1, 1):
        for z in (-1, 1):
            leg = lathe([(0, 0), (0.014, 0), (0.016, 0.004), (0.026, 0.155), (0, 0.155)], 24)
            legs.append(leg.turned("z", x * 9).turned("x", -z * 9).moved(x * 0.95, 0, z * 0.33))
    write_glb(GAME / "models/sofa.glb", {"leather": join(*leather).images(*LEATHER), "legs": join(*legs).images(*METAL)})
    write_glb(GAME / "models/pillows.glb", {
        "square": pillow(0.5, 0.5, 0.25, 5).images(*CLOTH), "long": pillow(0.58, 0.36, 0.21, 8).images(*CLOTH)})


def throw_blanket():
    """Lies over the arm of the sofa: along s over it, along t to the front."""
    rows, columns = 90, 60
    s, t = np.meshgrid(np.linspace(-0.5, 0.5, columns), np.linspace(0, 1, rows))
    half, top, round_ = 0.128, 0.645, 0.075
    # A line up the inside, over the arm and down outside.
    line = [(-0.36, 0.52), (-0.25, 0.512), (-half - 0.03, 0.53), (-half, top - round_)]
    line += [(-half + round_ * (1 - math.cos(a)), top - round_ + round_ * math.sin(a)) for a in np.linspace(0.2, math.pi / 2, 5)]
    line += [(half - round_ + round_ * math.sin(a), top - round_ + round_ * math.cos(a)) for a in np.linspace(0, math.pi / 2 - 0.2, 5)]
    line += [(half + 0.004, top - round_ - 0.05), (half + 0.012, 0.42), (half + 0.02, 0.24)]
    line = curve(line, 10)
    far = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
    along = t * far[-1]
    x, y = np.interp(along, far, line[:, 0]), np.interp(along, far, line[:, 1])
    fold = 0.010 * np.sin(s * 34 + 1.2 * np.sin(t * 4)) + 0.007 * np.sin(s * 61 + t * 5)
    grow = 0.35 + 0.65 * np.clip(t * 1.3 - 0.4, 0, 1)
    dx, dy = np.gradient(line[:, 0]), np.gradient(line[:, 1])
    size = np.hypot(dx, dy)
    nx, ny = np.interp(along, far, -dy / size), np.interp(along, far, dx / size)
    lift = 0.013 + (fold + 0.012) * grow
    z = s * (0.5 + 0.06 * t) + 0.01 * np.sin(t * 9 + s * 5)
    points = np.dstack([x + nx * lift, y + ny * lift, z])
    cloth = sheet(points, np.dstack([z, along]))
    fringe = []
    rng = np.random.default_rng(4)
    for edge, way in ((0, -1), (-1, 1)):
        for column in np.linspace(0, columns - 1, 42).astype(int):
            p = points[edge, column]
            lean = rng.normal(0, 0.008, 2)
            if way < 0:
                line = [p, p + (-0.03, -0.004 + lean[0] * 0.3, lean[1]), p + (-0.06, -0.008, lean[1] * 2)]
            else:
                line = [p, p + (0.001, -0.035, lean[1]), p + (0.002, -0.07, lean[1] * 2)]
            fringe.append(tube(curve(line, 3), 0.0022, 5))
    write_glb(GAME / "models/blanket.glb", {"cloth": cloth.images(*CLOTH), "fringe": join(*fringe).images(*CLOTH)})


def table():
    top = lathe([(0, 0), (0.455, 0), (0.462, 0.003), (0.468, 0.010), (0.468, 0.017), (0.464, 0.023), (0.456, 0.026), (0, 0.026)], 96)
    p = top.points
    top = Shape(p, np.where(np.abs(normals(top)[:, 1:2]) > 0.5, p[:, [0, 2]], top.uv), top.triangles).moved(0, 0.355, 0)
    legs = []
    for i in range(3):
        a = i / 3 * math.tau + 0.5
        c, s = math.cos(a), math.sin(a)
        path = curve([(0.13 * c, 0.352, 0.13 * s), (0.25 * c, 0.335, 0.25 * s), (0.31 * c, 0.26, 0.31 * s), (0.36 * c, 0.008, 0.36 * s)], 10)
        legs.append(tube(path, 0.0105, 16))
        legs.append(lathe([(0, 0), (0.018, 0), (0.018, 0.006), (0.012, 0.01), (0, 0.01)], 20).moved(0.36 * c, 0, 0.36 * s))
    ring = [(math.cos(a) * 0.325, 0.2, math.sin(a) * 0.325) for a in np.linspace(0, math.tau, 72, endpoint=False)]
    legs.append(tube(ring, 0.006, 12, True))
    legs.append(lathe([(0, 0.338), (0.17, 0.338), (0.17, 0.354), (0, 0.354)], 48))
    write_glb(GAME / "models/table.glb", {"top": top.images(*MARBLE), "legs": join(*legs).images(*METAL)})


def book(wide, high, thick):
    """Stands with its back to the front (+z). Origin at the middle of its foot."""
    cover, c = 0.0028, []
    for side in (-1, 1):
        c.append(box((cover, high, wide), 0.001, 2, at=(side * (thick - cover) / 2, high / 2, 0)))
    arc = [(math.sin(a) * thick / 2, high, math.cos(a) * 0.006) for a in np.linspace(-math.pi / 2, math.pi / 2, 10)]
    back = np.array(arc)
    points = np.stack([back + (0, 0, wide / 2), back * (1, 0, 1) + (0, 0, wide / 2)])
    c.append(sheet(points, np.dstack([points[..., 0], -points[..., 1]])))
    pages = box((thick - cover * 2, high - 0.008, wide - 0.008), 0.001, 1, at=(0, high / 2, -0.001), along="y")
    return join(*c), pages


BOOK_COLORS = 6


def shelf():
    """Stands against a wall behind it (-z), and is 1.5 meters wide."""
    wide, deep, levels = 1.5, 0.3, (0.12, 0.52, 0.92, 1.32, 1.72, 2.08)
    boards = [box((wide, 0.032, deep), 0.004, 3, at=(0, y, 0)) for y in levels]
    boards = [Shape(b.points, b.uv + (i * 0.37, i * 0.21), b.triangles) for i, b in enumerate(boards)]
    frame = []
    for x in (-wide / 2 + 0.05, wide / 2 - 0.05):
        for z in (-deep / 2 + 0.03, deep / 2 - 0.03):
            frame.append(box((0.022, 2.18, 0.022), 0.002, 2, at=(x, 1.09, z)))
        for y in levels:
            frame.append(box((0.018, 0.018, deep - 0.06), 0.002, 2, at=(x, y - 0.025, 0)))
    brace = [(-wide / 2 + 0.05, 0.14, -deep / 2 + 0.02), (wide / 2 - 0.05, 2.06, -deep / 2 + 0.02)]
    frame.append(tube(np.linspace(*brace, 6), 0.004, 8))
    brace = [(wide / 2 - 0.05, 0.14, -deep / 2 + 0.02), (-wide / 2 + 0.05, 2.06, -deep / 2 + 0.02)]
    frame.append(tube(np.linspace(*brace, 6), 0.004, 8))
    covers, pages = [[] for _ in range(BOOK_COLORS)], []
    rng = np.random.default_rng(12)

    def put(cover, inside, color):
        covers[color].append(cover)
        pages.append(inside)
    # From, to and level of what stands in rows. Things stand in the gaps.
    for start, end, level in [(-0.66, 0.02, 1), (0.30, 0.67, 1), (-0.67, -0.32, 2), (0.0, 0.66, 2), (-0.62, 0.36, 3),
                              (0.22, 0.66, 4), (-0.66, -0.30, 4), (-0.66, 0.66, 0)]:
        x, color = start, 0
        base = levels[level] + 0.016
        while True:
            thick, high = rng.uniform(0.016, 0.046), rng.uniform(0.19, 0.285)
            wide_ = high * rng.uniform(0.64, 0.74)
            if x + thick > end:
                break
            if rng.random() < 0.7:
                color = int(rng.integers(BOOK_COLORS))
            lean = 0.0
            parts = book(wide_, high, thick)
            z = deep / 2 - 0.035 - wide_ / 2 - rng.uniform(0, 0.02)
            put(*(p.turned("z", lean).moved(x + thick / 2, base, z) for p in parts), color)
            x += thick + 0.0012
        # The last one leans on the others.
        if end - x > 0.03 and level != 3:
            thick, high = 0.022, 0.235
            lean = 11
            parts = book(0.165, high, thick)
            put(*(p.turned("z", lean).moved(x + thick / 2 + math.sin(math.radians(lean)) * high, base + 0.002, deep / 2 - 0.12)
                  for p in parts), (color + 2) % BOOK_COLORS)
    # Some that lie.
    for x, level, count in [(0.5, 3, 4), (-0.02, 5, 3)]:
        y = levels[level] + 0.016
        for _ in range(count):
            thick, high = rng.uniform(0.02, 0.042), rng.uniform(0.22, 0.28)
            parts = book(high * 0.7, high, thick)
            spin = rng.uniform(-9, 9)
            put(*(p.moved(0, -high / 2, 0).turned("z", 90).turned("y", spin).moved(x, y + thick / 2, 0.0) for p in parts),
                int(rng.integers(BOOK_COLORS)))
            y += thick + 0.0005
    shapes = {"boards": join(*boards).images(*WALNUT), "frame": join(*frame).images(*METAL),
              "pages": join(*pages).images(0.1, 0.1)}
    for i, parts in enumerate(covers):
        shapes[f"books{i}"] = join(*parts).images(*CLOTH)
    write_glb(GAME / "models/shelf.glb", shapes)
    # Two that lie on the table.
    y, table_books = 0.0, {}
    for i, (high, wide_, thick, spin) in enumerate([(0.31, 0.235, 0.032, 14), (0.255, 0.19, 0.024, -4)]):
        cover, inside = (p.moved(0, -high / 2, 0).turned("z", 90).turned("y", spin).moved(0, y + thick / 2, 0) for p in book(wide_, high, thick))
        table_books[f"cover{i}"], table_books[f"pages{i}"] = cover.images(*CLOTH), inside.images(0.1, 0.1)
        y += thick + 0.0005
    write_glb(GAME / "models/table_books.glb", table_books)


def lamps():
    path = curve([(0, 0.03, 0), (0, 0.6, 0), (0, 1.2, 0), (0.02, 1.55, 0), (0.12, 1.74, 0), (0.28, 1.80, 0), (0.44, 1.74, 0), (0.50, 1.66, 0)], 12)
    stand = join(tube(path, 0.009, 16),
                 lathe([(0, 0), (0.145, 0), (0.15, 0.004), (0.15, 0.016), (0.145, 0.021), (0.03, 0.024), (0.014, 0.036), (0.012, 0.06), (0, 0.06)], 64))
    outside = [(0.13, -0.13), (0.127, -0.09), (0.112, -0.045), (0.085, -0.012), (0.045, 0.012), (0.02, 0.022), (0.018, 0.05), (0, 0.052)]
    inside = [(0, 0.004), (0.043, 0.004), (0.082, -0.019), (0.109, -0.05), (0.1245, -0.092), (0.1275, -0.13), (0.13, -0.13)]
    shade = lathe(outside, 64).moved(0.50, 1.63, 0)
    lining = lathe(inside, 64).moved(0.50, 1.63, 0)
    bulb = lathe([(0, -0.105), (0.016, -0.1), (0.027, -0.086), (0.031, -0.068), (0.026, -0.048), (0.014, -0.028), (0.013, 0.002), (0, 0.002)], 32).moved(0.50, 1.63, 0)
    write_glb(GAME / "models/lamp.glb", {"stand": stand.images(*METAL), "shade": shade.images(*METAL), "lining": lining, "bulb": bulb})


def pottery():
    """Vases, a bowl and a cup, each with walls that have an inside."""
    def pot(outside, wall):
        rim = outside[-1]
        inner = [(max(r - wall, 0), y) for r, y in reversed(outside[1:-1])]
        inner = [(rim[0] - wall * 0.5, rim[1] + wall * 0.35)] + [(rim[0] - wall, rim[1])] + inner + [(0, inner[-1][1])]
        whole = np.array(list(outside) + inner)
        return lathe(whole, 64)

    def line(points, steps=6):
        return [tuple(p[:2]) for p in curve([(x, y, 0) for x, y in points], steps)]
    tall = pot([(0, 0), (0.05, 0)] + line([(0.054, 0.004), (0.085, 0.08), (0.098, 0.16), (0.078, 0.245), (0.036, 0.30), (0.030, 0.335), (0.038, 0.36)]), 0.006)
    round_ = pot([(0, 0), (0.042, 0)] + line([(0.046, 0.003), (0.086, 0.045), (0.094, 0.085), (0.07, 0.13), (0.034, 0.148), (0.032, 0.166)]), 0.006)
    bowl = pot([(0, 0), (0.05, 0), (0.052, 0.012)] + line([(0.06, 0.014), (0.105, 0.032), (0.14, 0.066), (0.156, 0.105)]), 0.006)
    cup = pot([(0, 0), (0.026, 0)] + line([(0.030, 0.003), (0.038, 0.02), (0.041, 0.05), (0.0405, 0.086)]), 0.004)
    handle = tube(curve([(0.037, 0.072, 0), (0.058, 0.074, 0), (0.068, 0.052, 0), (0.058, 0.03, 0), (0.037, 0.024, 0)]), 0.0048, 14)
    coffee = lathe([(0, 0.0), (0.0365, 0.0)], 40).moved(0, 0.072, 0)
    planter = pot([(0, 0), (0.135, 0)] + line([(0.145, 0.005), (0.175, 0.1), (0.192, 0.22), (0.196, 0.33)]), 0.014)
    soil = lathe([(0.0, 0.0), (0.06, 0.003), (0.12, -0.002), (0.182, -0.006)], 40).moved(0, 0.29, 0)
    soil = Shape(soil.points + ripples(soil.points, 0.06, 3)[:, None] * (0, 0.006, 0), soil.uv, soil.triangles)
    flip = [("coffee", coffee), ("soil", soil)]
    shapes = {"tall": tall, "round": round_, "bowl": bowl, "cup": join(cup, handle), "planter": planter}
    shapes = {name: shape.images(*GLAZE) for name, shape in shapes.items()}
    for name, shape in flip:
        up = normals(shape)[:, 1].mean() > 0
        shapes[name] = Shape(shape.points, shape.uv, shape.triangles if up else shape.triangles[:, ::-1])
    write_glb(GAME / "models/pottery.glb", shapes)
    # Fruit for the bowl.
    lemon = lathe(line([(0, -0.043), (0.008, -0.04), (0.022, -0.028), (0.030, 0.0), (0.022, 0.028), (0.009, 0.039), (0.006, 0.046), (0, 0.048)], 5), 28)
    fruit = []
    for i, (x, y, z, a, b) in enumerate([(-0.05, 0.053, 0.03, 80, 20), (0.045, 0.052, 0.045, 95, 120), (0.015, 0.05, -0.058, 85, 250), (0.0, 0.097, 0.008, 70, 60)]):
        one = Shape(lemon.points + normals(lemon) * ripples(lemon.points, 0.05, i)[:, None] * 0.0012, lemon.uv, lemon.triangles)
        fruit.append(one.turned("z", a).turned("y", b).moved(x, y, z))
    write_glb(GAME / "models/fruit.glb", {"lemons": join(*fruit).images(0.2, 0.2)})


def leaf(long, wide, droop, fold, seed):
    """Lies along +x from the middle and faces up. Its image covers it once."""
    rows, columns = 17, 11
    t, s = np.meshgrid(np.linspace(0, 1, rows), np.linspace(-1, 1, columns), indexing="ij")
    # Wider beyond its middle, as a fiddle.
    outline = np.sin(math.pi * np.clip(t, 0, 1) ** 0.82) ** 0.62 * (0.72 + 0.32 * t - 0.16 * np.exp(-((t - 0.36) / 0.13) ** 2))
    half = np.maximum(outline, 0.004) * wide / 2
    rng = np.random.default_rng(seed)
    wave = 0.045 * wide * np.sin(t * 15 + rng.random() * 6) * np.abs(s) ** 2.5 * np.sign(s) + 0.03 * wide * np.sin(t * 22 + 2) * np.abs(s) ** 3
    x = t * long
    y = np.abs(s) * half * fold - droop * long * t ** 2 + wave
    return sheet(np.dstack([x, y, s * half])[:, ::-1], np.dstack([t, s * outline / 1.04 * 0.5 + 0.5])[:, ::-1])


def plant():
    rng = np.random.default_rng(21)
    leaves, wood = [], []
    for base, lean, height, twist in [((0.02, 0.27, 0.0), (0.05, 0.03), 1.42, 0.2), ((-0.05, 0.27, 0.04), (-0.16, 0.12), 1.05, 2.0), ((0.03, 0.27, -0.06), (0.17, -0.12), 0.86, 4.0)]:
        path = curve([base] + [(base[0] + lean[0] * t ** 1.4 + 0.012 * math.sin(t * 7 + twist), base[1] + height * t,
                               base[2] + lean[1] * t ** 1.4 + 0.012 * math.cos(t * 6 + twist)) for t in (0.25, 0.5, 0.75, 1.0)], 10)
        wood.append(tube(path, np.linspace(0.013, 0.005, len(path)), 12))
        count = int(height * 15)
        for i in range(count):
            t = 0.30 + 0.7 * (i + 0.5) / count
            p = path[int(t * (len(path) - 1))]
            turn = twist + i * 2.4 + rng.normal(0, 0.2)
            long = (0.33 - 0.12 * abs(t - 0.62) - 0.10 * max(t - 0.85, 0) / 0.15) * rng.uniform(0.85, 1.1)
            rise = np.interp(t, [0.3, 0.8, 1.0], [6, 30, 62]) + rng.normal(0, 7)
            one = leaf(long, long * 0.66, rng.uniform(0.16, 0.42), 0.28, i + int(twist * 100))
            one = one.turned("x", rng.normal(0, 9)).moved(0.045, 0, 0).turned("z", rise).turned("y", math.degrees(turn))
            leaves.append(one.moved(*p))
            c, s = math.cos(turn), math.sin(turn)
            r = math.radians(rise)
            wood.append(tube(np.linspace(p, p + np.array([math.cos(r) * c, math.sin(r), -math.cos(r) * s]) * 0.055, 3), 0.0028, 6))
    write_glb(GAME / "models/plant.glb", {"leaves": join(*leaves), "stems": join(*wood)})


def twigs():
    """Dry branches with small round leaves, for the tall vase."""
    rng = np.random.default_rng(5)
    stems, leaves = [], []
    for i in range(7):
        a = i / 7 * math.tau + rng.normal(0, 0.3)
        lean, high = rng.uniform(0.09, 0.24), rng.uniform(0.38, 0.62)
        c, s = math.cos(a), math.sin(a)
        path = curve([(0.012 * -c, 0.05, 0.012 * -s), (0.012 * c, 0.34, 0.012 * s), (lean * 0.45 * c, 0.34 + high * 0.5, lean * 0.45 * s),
                      (lean * c, 0.34 + high, lean * s)], 10)
        stems.append(tube(path, np.linspace(0.0032, 0.0012, len(path)), 6))
        for k in range(13, len(path) - 1):
            for side in (0, 1):
                if rng.random() < 0.12:
                    continue
                size = rng.uniform(0.028, 0.05) * (1.1 - 0.5 * (k - 13) / (len(path) - 13))
                one = leaf(size * 1.15, size * 1.25, 0.2, 0.25, k + i * 50 + side)
                turn = math.degrees(a) + k * 97 + side * 180 + rng.normal(0, 25)
                leaves.append(one.turned("x", rng.normal(0, 25)).turned("z", rng.uniform(5, 55)).turned("y", turn).moved(*path[k]))
    write_glb(GAME / "models/twigs.glb", {"leaves": join(*leaves), "stems": join(*stems)})


def picture():
    wide, high, bar = 0.66, 0.88, 0.022
    frame = [box((wide + bar * 2, bar, 0.032), 0.003, 3, at=(0, side * (high + bar) / 2, 0)) for side in (-1, 1)]
    frame += [box((bar, high, 0.032), 0.003, 3, at=(side * (wide + bar) / 2, 0, 0)) for side in (-1, 1)]
    points = np.array([[(-wide / 2, high / 2, 0.004), (wide / 2, high / 2, 0.004)], [(-wide / 2, -high / 2, 0.004), (wide / 2, -high / 2, 0.004)]])
    canvas = sheet(points, np.array([[(0, 0), (1, 0)], [(0, 1), (1, 1)]]))
    write_glb(GAME / "models/picture.glb", {"frame": join(*frame).images(*WALNUT), "canvas": canvas})


def rug():
    rows, columns = 40, 60
    x, z = np.meshgrid(np.linspace(-1.2, 1.2, columns), np.linspace(-0.8, 0.8, rows))
    flat = np.dstack([x, np.zeros_like(x), z]).reshape(-1, 3)
    y = 0.011 + ripples(flat, 0.9, 6).reshape(x.shape) * 0.0025
    y[[0, -1]] = 0.002
    y[:, [0, -1]] = 0.002
    top = sheet(np.dstack([x, y, z]), np.dstack([x / 2.4 + 0.5, z / 1.6 + 0.5]))
    rng, fringe = np.random.default_rng(8), []
    for side in (-1, 1):
        for z in np.arange(-0.79, 0.795, 0.013):
            bend = rng.normal(0, 0.007, 2)
            fringe.append(tube(curve([(side * 1.195, 0.006, z), (side * 1.225, 0.005, z + bend[0]), (side * rng.uniform(1.245, 1.262), 0.003, z + bend[0] + bend[1])], 3), 0.0021, 5))
    write_glb(GAME / "models/rug.glb", {"top": top, "fringe": join(*fringe)})


# ------------------------------------------------------------------------ files

def numbers(values):
    return "(" + ", ".join(f"{value:.4g}" for value in values) + ")"


class Scene:
    def __init__(self):
        self.entities = []

    def add(self, name, parent=None, at=None, turn=None, scale=None, **components):
        place = []
        if at is not None:
            place.append(f"translation: {numbers(at)}")
        if turn is not None:
            turn = Rotation.from_euler("yxz", (turn, 0, 0) if np.isscalar(turn) else turn, degrees=True)
            place.append(f"rotation: {numbers(turn.as_quat())}")
        if scale is not None:
            place.append(f"scale: {numbers((scale,) * 3 if np.isscalar(scale) else scale)}")
        parts = {"Transform": f"({', '.join(place)})", **components} if place else components
        text = f'        (\n            name: Some("{name}"),\n'
        if parent is not None:
            text += f"            parent: Some({parent}),\n"
        text += "            components: {\n" + "".join(f'                "{k}": {v},\n' for k, v in parts.items())
        self.entities.append(text + "            },\n        ),\n")
        return len(self.entities) - 1

    def model(self, name, file, parts, parent=None, **more):
        top = self.add(name, parent, at=more.pop("at", (0, 0, 0)), **more)
        for part, material in parts.items():
            self.add(part.capitalize(), top, at=(0, 0, 0),
                     MeshRenderer=f'(mesh: "models/{file}.glb#{part}", material: "materials/{material}.material.ron")')
        return top

    def write(self, name, environment):
        (GAME / name).parent.mkdir(parents=True, exist_ok=True)
        (GAME / name).write_text("(\n    version: 1,\n" + environment + "    entities: [\n" + "".join(self.entities) + "    ],\n)\n",
                                 encoding="utf-8", newline="\n")


def material(name, image=None, color=(1, 1, 1, 1), metal=0, rough=1, bump=1, shade=1, more=""):
    text = f"(\n    color: {numbers(color)},\n    params: {numbers((metal, rough, bump, shade))},\n"
    if image:
        text += "".join(f'    {kind}: Some("images/{image}{end}.jpg"),\n' for kind, end in (("texture", ""), ("normal_texture", "_n"), ("surface_texture", "_s")))
    (GAME / "materials").mkdir(parents=True, exist_ok=True)
    (GAME / f"materials/{name}.material.ron").write_text(text + more + ")\n", encoding="utf-8", newline="\n")


BOTH = "    double_sided: true,\n"


def materials():
    material("floor", "floor", rough=0.62)
    material("walnut", "walnut")
    material("beams", "walnut", (0.62, 0.6, 0.6, 1), rough=1.5, bump=2)
    material("brick", "brick", more='    height_texture: Some("images/brick_h.jpg"),\n    extra: (0, 0.012, 0, 0),\n')
    material("plaster", "plaster")
    material("paint", None, (0.78, 0.75, 0.70, 1), rough=0.45)
    material("marble", "marble")
    material("steel", "metal", (0.035, 0.035, 0.038, 1), 0.3, 0.6)
    material("brass", "metal", (0.90, 0.62, 0.28, 1), 1, 0.36)
    material("glass", None, (0.6, 0.75, 0.72, 0.05), rough=0.02, more="    transparency: Blend,\n")
    material("curtain", "cloth", (0.90, 0.87, 0.80, 1), more=BOTH + "    extra: (0, 0.75, 0, 0),\n")
    material("leather", "leather")
    material("rug", "rug")
    material("fringe", None, (0.55, 0.47, 0.35, 1), rough=0.95)
    material("blanket", "cloth", (0.80, 0.70, 0.52, 1), bump=1.4, more=BOTH)
    material("pillow_green", "cloth", (0.115, 0.17, 0.125, 1), bump=1.3)
    material("pillow_cream", "cloth", (0.92, 0.84, 0.70, 1), bump=1.3)
    material("glaze", "glaze")
    material("glaze_dark", "glaze", (0.055, 0.085, 0.10, 1), rough=0.8)
    material("glaze_clay", "glaze", (0.52, 0.21, 0.11, 1), rough=2.4)
    material("coffee", None, (0.028, 0.011, 0.004, 1), rough=0.05)
    material("soil", None, (0.03, 0.018, 0.011, 1), rough=1)
    material("lemon", "glaze", (0.98, 0.62, 0.04, 1), rough=1.5, bump=2)
    material("leaf", "leaf", more=BOTH + "    extra: (0, 0.9, 0, 0),\n")
    material("dry_leaf", "leaf", (1.9, 1.35, 1.35, 1), rough=1.6, more=BOTH + "    extra: (0, 0.7, 0, 0),\n")
    material("stem", None, (0.16, 0.10, 0.055, 1), rough=0.8)
    material("painting", "painting")
    material("pages", "pages")
    material("lining", None, (0.9, 0.86, 0.78, 1), rough=0.5, more="    double_sided: true,\n    emissive: (0.9, 0.5, 0.2),\n")
    material("bulb", None, (1, 0.9, 0.75, 1), rough=0.4, more="    emissive: (26, 15, 6.5),\n")
    for i, color in enumerate([(0.045, 0.085, 0.13), (0.42, 0.10, 0.06), (0.62, 0.52, 0.36), (0.05, 0.10, 0.07), (0.55, 0.30, 0.08), (0.055, 0.05, 0.05)]):
        material(f"book{i}", "cloth", (*color, 1), rough=0.8, bump=0.6)
    material("lawn", None, (0.10, 0.17, 0.045, 1), rough=1)


ENVIRONMENT = """    environment: Some((
        sky: (0.55, 0.95, 1.9, 1),
        horizon: (2.6, 2.75, 2.9, 1),
        skybox: (clouds: 0.35, cloud_softness: 0.8, cloud_size: 1.4),
        ambient: 1.5,
        fog_density: 0.0012,
        air_light: 0.95,
        shadow_distance: 14,
        shadow_resolution: 4096,
        shadow_softness: 1.5,
        ambient_occlusion: 0.75,
        ambient_occlusion_radius: 0.35,
        edge_blend: 0,
        look: (exposure: 1.3, contrast: 1.12, saturation: 0.95, temperature: 0.0, blur: 0.16, adaptation: 0.6, bloom: 0.35, bloom_threshold: 1, vignette: 0.22, grain: 0.02),
    )),
"""
# Where the sun shines to.
SUN = (0.80, -0.52, -0.30)


def main():
    scene = Scene()
    sun = np.array(SUN) / np.linalg.norm(SUN)
    turn, tilt = math.degrees(math.atan2(-sun[0], -sun[2])), math.degrees(math.asin(sun[1]))
    scene.add("Sun", turn=(turn, tilt, 0), DirectionalLight="(color: (1, 0.86, 0.68), intensity: 9)")
    scene.add("Bounced light", at=(0, HIGH / 2, 0),
              BouncedLight=f'(size: {numbers((WIDE * 2 + 0.7, HIGH + 0.1, DEEP * 2 + 0.1))}, spacing: 0.17, light: Some("light/main.light"))')
    room = scene.model("Room", "room", {"plaster": "plaster", "brick": "brick", "floor": "floor", "beams": "beams", "skirting": "paint", "sill": "marble"})
    scene.model("Window", "window", {"frame": "steel", "handle": "brass", "glass": "glass"})
    for name, size, at in [("Floor", (8, 1, 8), (0, -0.5, 0)), ("Left wall", (0.4, 3, 8), (-WIDE - 0.2, 1.5, 0)), ("Right wall", (0.4, 3, 8), (WIDE + 0.2, 1.5, 0)),
                           ("Back wall", (8, 3, 0.4), (0, 1.5, -DEEP - 0.2)), ("Front wall", (8, 3, 0.4), (0, 1.5, DEEP + 0.2)),
                           ("Sofa", (2.3, 1, 0.95), (-0.55, 0.5, -1.95)), ("Table", (0.9, 0.5, 0.9), (-0.45, 0.25, -0.5)), ("Shelf", (0.35, 2.2, 1.5), (3.12, 1.1, -0.9))]:
        scene.add(f"{name} (solid)", room, at=at, Collider=f"(shape: Box(size: {numbers(size)}))")
    z0, z1 = WINDOW[:2]
    drapes = scene.add("Curtains", at=(-WIDE + 0.11, 2.74, (z0 + z1) / 2), turn=90)
    for part, at, look in [("left", (1.86, 0, 0), "curtain"), ("right", (-1.80, 0, 0), "curtain"), ("rod", (0, 0, 0), "brass")]:
        scene.add(f"Curtain {part}", drapes, at=at, MeshRenderer=f'(mesh: "models/curtains.glb#{part}", material: "materials/{look}.material.ron")')
    scene.model("Rug", "rug", {"top": "rug", "fringe": "fringe"}, at=(-0.45, 0.001, -0.45), turn=2)
    sofa_ = scene.model("Sofa", "sofa", {"leather": "leather", "legs": "brass"}, at=(-0.55, 0, -2.08))
    for name, part, look, at, turn in [("Green pillow", "square", "pillow_green", (-0.70, 0.71, -0.02), (22, -20, 8)),
                                       ("Cream pillow", "long", "pillow_cream", (-0.47, 0.635, 0.13), (12, -22, -5)),
                                       ("Pillow", "square", "pillow_cream", (0.68, 0.71, -0.02), (-18, -20, -7))]:
        scene.add(name, sofa_, at=at, turn=turn, MeshRenderer=f'(mesh: "models/pillows.glb#{part}", material: "materials/{look}.material.ron")')
    scene.model("Blanket", "blanket", {"cloth": "blanket", "fringe": "blanket"}, sofa_, at=(1.02, 0.0, 0.12))
    table_ = scene.model("Table", "table", {"top": "marble", "legs": "brass"}, at=(-0.45, 0.012, -0.5))
    high = 0.3815
    scene.model("Books", "table_books", {"cover0": "book0", "pages0": "pages", "cover1": "book2", "pages1": "pages"}, table_, at=(0.17, high, 0.13), turn=20)
    scene.model("Cup", "pottery", {"cup": "glaze", "coffee": "coffee"}, table_, at=(0.16, high + 0.0575, 0.12), turn=-35)
    scene.model("Bowl", "pottery", {"bowl": "glaze_dark"}, table_, at=(-0.17, high, 0.10))
    scene.model("Lemons", "fruit", {"lemons": "lemon"}, table_, at=(-0.17, high, 0.10), turn=30)
    scene.model("Vase", "pottery", {"tall": "glaze"}, table_, at=(-0.02, high, -0.22))
    scene.model("Twigs", "twigs", {"leaves": "dry_leaf", "stems": "stem"}, table_, at=(-0.02, high, -0.22))
    shelf_ = scene.model("Shelf", "shelf", {"boards": "walnut", "frame": "steel", "pages": "pages", **{f"books{i}": f"book{i}" for i in range(BOOK_COLORS)}},
                         at=(WIDE - 0.165, 0, -0.9), turn=-90)
    for name, part, look, at, size in [("Clay vase", "round", "glaze_clay", (0.16, 0.536, 0), 1.0), ("Dark vase", "round", "glaze_dark", (-0.16, 0.936, 0.0), 1.15),
                                       ("Tall vase", "tall", "glaze_clay", (0.42, 2.096, 0), 0.75), ("Small bowl", "bowl", "glaze", (-0.05, 1.736, 0), 0.72),
                                       ("Brass bowl", "bowl", "brass", (-0.45, 2.096, 0), 0.8)]:
        scene.model(name, "pottery", {part: look}, shelf_, at=at, scale=size)
    plant_ = scene.model("Plant", "pottery", {"planter": "glaze_clay", "soil": "soil"}, at=(-2.72, 0, -2.12))
    scene.model("Leaves", "plant", {"leaves": "leaf", "stems": "stem"}, plant_, at=(0, 0, 0))
    lamp_ = scene.model("Lamp", "lamp", {"stand": "brass", "shade": "brass", "lining": "lining", "bulb": "bulb"}, at=(1.28, 0, -2.32), turn=-150)
    scene.add("Lamp light", lamp_, at=(0.5, 1.54, 0), PointLight="(color: (1, 0.62, 0.30), intensity: 1.6, range: 5)")
    scene.model("Painting", "picture", {"frame": "walnut", "canvas": "painting"}, at=(-0.55, 1.78, -DEEP + 0.018))
    # Dust that shows where the sun reaches it.
    scene.add("Dust", at=(-1.0, 1.3, -0.4), ParticleEmitter="(settings: (rate: 9, prewarm: 14, max_particles: 160, shape: Box(size: (4.2, 2.2, 3.6)), "
              "lifetime: (min: 10, max: 16), speed: (min: 0, max: 0.02), wind: (0.012, -0.008, 0.006), turbulence: 0.05, turbulence_size: 0.7, "
              "size: (min: 0.002, max: 0.006), color: [(0, (1, 0.9, 0.75, 0)), (0.2, (1, 0.9, 0.75, 0.55)), (0.8, (1, 0.9, 0.75, 0.55)), (1, (1, 0.9, 0.75, 0))], soft: 0))")
    # What the window looks out on.
    scene.add("Lawn", at=(-34, -0.35, 0), scale=(60, 1, 90), MeshRenderer='(mesh: "plane", material: "materials/lawn.material.ron")')
    for i, (x, z, size) in enumerate([(-15, -6.5, 1.1), (-19, 3, 1.3), (-13, 9, 1.0), (-24, -14, 1.4), (-27, 11, 1.5), (-30, -2, 1.5)]):
        scene.add("Tree", at=(x, -0.4, z), turn=i * 77, scale=size * 0.6, Plant=f"(kind: Leafy, seed: {i + 1})")
    scene.add("Player", at=(2.0, 0.95, 1.75), Collider="(shape: Capsule(radius: 0.25, height: 1.7))", CharacterController="()",
                       Scripts='[(file: "scripts/walk.lua")]')
    scene.add("Camera", at=(2.25, 1.42, 1.95), turn=(48, -7, 0), Camera="(projection: Perspective(fov_y: 0.86, near: 0.05, far: 200))", AudioListener="(ignore_z: false, pan_strength: 0.8)",
              Scripts='[(file: "scripts/view.lua")]')
    scene.write("scenes/main.scene.ron", ENVIRONMENT)


def images():
    folder = GAME / "images"
    folder.mkdir(parents=True, exist_ok=True)
    with ThreadPoolExecutor(6) as workers:
        list(workers.map(lambda paint: paint(folder), textures.ALL))


if __name__ == "__main__":
    (GAME / "models").mkdir(parents=True, exist_ok=True)
    if "images" in sys.argv:
        images()
    for make in (shell, window, curtains, sofa, throw_blanket, table, shelf, lamps, pottery, plant, twigs, picture, rug, materials, main):
        make()
