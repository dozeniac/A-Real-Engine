"""Paints the images of games/quiet_room from numbers: wood, brick, plaster, cloth.
Every image repeats without a seam. Lengths are in meters."""
import numpy as np
from PIL import Image
from scipy import ndimage

SEED = 7


def noise(size, across, down, seed, falloff=1.0):
    """Soft noise from 0 to 1 that repeats, with waves of `across` and `down` pixels at most."""
    high, wide = size
    rng = np.random.default_rng(SEED + seed)
    fx = np.fft.fftfreq(wide)[None, :] * across
    fy = np.fft.fftfreq(high)[:, None] * down
    far = np.hypot(fx, fy)
    shape = np.where(far > 0, 1 / np.maximum(far, 1) ** (falloff + 1), 0)
    spectrum = np.fft.fft2(rng.standard_normal(size)) * shape
    out = np.fft.ifft2(spectrum).real
    low, high_ = np.percentile(out, (0.5, 99.5))
    return np.clip((out - low) / (high_ - low), 0, 1)


def grid(size, wide, high):
    y, x = np.mgrid[0:size[0], 0:size[1]]
    return (x + 0.5) * wide / size[1], (y + 0.5) * high / size[0]


def smooth(low, high, x):
    t = np.clip((x - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


def mix(a, b, t):
    t = np.asarray(t)[..., None]
    return np.asarray(a) * (1 - t) + np.asarray(b) * t


def bumps(height, meters):
    """Directions from heights in meters, with green pointing up."""
    pixel = meters / height.shape[1]
    dx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) / (2 * pixel)
    dy = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) / (2 * pixel)
    n = np.dstack([-dx, dy, np.ones_like(dx)])
    n /= np.linalg.norm(n, axis=2, keepdims=True)
    return n * 0.5 + 0.5


def save(folder, name, picture, quality=90):
    picture = np.clip(picture, 0, 1)
    Image.fromarray((picture * 255 + 0.5).astype(np.uint8)).save(
        folder / f"{name}.jpg", quality=quality, subsampling=0, optimize=True)


def write(folder, name, color, height, meters, rough, shade=None, metal=None):
    save(folder, name, color)
    save(folder, f"{name}_n", bumps(height, meters), 92)
    one = np.ones_like(rough)
    save(folder, f"{name}_s", np.dstack([one if shade is None else shade, rough, one if metal is None else metal]), 88)


def srgb(*color):
    return np.array(color) / 255


def grain(size, seed, wide, high):
    """Wood along x: rings that were cut lengthwise, fibers and pores."""
    x, y = grid(size, wide, high)
    slow = noise(size, size[1] * 0.9, size[0] * 0.5, seed)
    bend = noise(size, size[1] * 0.35, size[0] * 0.18, seed + 1)
    rings = (y / high * 16 + slow * 3.4 + bend * 0.9)
    ring = rings % 1.0
    ring = smooth(0, 0.75, ring) * (1 - smooth(0.86, 1.0, ring))
    fiber = noise(size, size[1] * 0.35, 5, seed + 2, 0.4)
    pore = noise(size, size[1] * 0.045, 2.4, seed + 3, 0.3)
    pore = smooth(0.7, 0.9, pore) * (0.35 + 0.65 * ring)
    return ring, fiber, pore


def floor(folder):
    """Oak boards, two meters by two."""
    n, meters = 2048, 2.0
    size, rows = (n, n), 13
    x, y = grid(size, meters, meters)
    wide = meters / rows
    row = np.minimum((y / wide).astype(int), rows - 1)
    rng = np.random.default_rng(SEED)
    start = rng.random(rows) * meters
    parts = 2
    along = (x + start[row]) % meters
    board = (along / (meters / parts)).astype(int) % parts
    number = row * parts + board
    count = rows * parts
    ring, fiber, pore = grain(size, 10, meters, meters)
    # Each board is cut out of another part of the tree.
    shift = rng.integers(0, n, (count, 2))
    yy, xx = np.mgrid[0:n, 0:n]
    sy, sx = (yy + shift[number, 0]) % n, (xx + shift[number, 1]) % n
    ring, fiber, pore = ring[sy, sx], fiber[sy, sx], pore[sy, sx]
    tone = rng.random(count)[number]
    warm = rng.random(count)[number]
    color = mix(srgb(178, 138, 98), srgb(150, 110, 74), ring * 0.65)
    color = mix(color, srgb(198, 162, 122), fiber * 0.35)
    color = mix(color, srgb(74, 44, 24), pore * 0.6)
    color = color * (0.80 + tone * 0.30)[..., None]
    color = color * mix(srgb(255, 250, 240), srgb(255, 236, 214), warm)
    to_side = np.minimum(y % wide, wide - y % wide)
    part = meters / parts
    to_end = np.minimum(along % part, part - along % part)
    edge = np.minimum(to_side, to_end)
    gap = 1 - smooth(0.0004, 0.0016, edge)
    bevel = smooth(0, 0.004, edge)
    color = color * (1 - gap * 0.85)[..., None]
    wear = noise(size, 700, 700, 20)
    height = bevel * 0.0009 - pore * 0.00006 + fiber * 0.00003 + noise(size, 900, 260, 21) * 0.0008
    rough = 0.30 + ring * 0.05 + pore * 0.2 + wear * 0.16 + gap * 0.4 - fiber * 0.03
    write(folder, "floor", color, height, meters, rough, 1 - gap * 0.7)


def walnut(folder):
    """One wide board, 1.2 meters long and 0.6 high, along x."""
    size, meters = (1024, 2048), 1.2
    ring, fiber, pore = grain(size, 40, meters, 0.6)
    color = mix(srgb(112, 72, 46), srgb(66, 40, 26), ring * 0.85)
    color = mix(color, srgb(140, 94, 60), fiber * 0.4)
    color = mix(color, srgb(34, 20, 13), pore * 0.6)
    height = -pore * 0.00005 + fiber * 0.00002
    rough = 0.36 + pore * 0.22 + ring * 0.05 + noise(size, 700, 400, 47) * 0.1
    write(folder, "walnut", color, height, meters, rough)


def brick(folder):
    """Old bricks, 1.84 meters by 1.8."""
    n, wide, high = 2048, 1.84, 1.8
    size, columns, rows = (n, n), 8, 24
    x, y = grid(size, wide, high)
    bw, bh = wide / columns, high / rows
    wobble = 0.0035
    x = x + (noise(size, 160, 160, 60) - 0.5) * wobble + (noise(size, 34, 34, 61) - 0.5) * 0.0028
    y = y + (noise(size, 200, 160, 62) - 0.5) * wobble + (noise(size, 30, 30, 63) - 0.5) * 0.0028
    row = np.floor(y / bh).astype(int) % rows
    along = x / bw + (row % 2) * 0.5
    column = np.floor(along).astype(int) % columns
    number = row * columns + column
    rng = np.random.default_rng(SEED + 5)
    count = rows * columns
    fx, fy = (along % 1 - 0.5) * bw, (y / bh % 1 - 0.5) * bh
    half = np.array([bw / 2 - 0.0055, bh / 2 - 0.0055])
    r = 0.005
    dx, dy = np.abs(fx) - half[0] + r, np.abs(fy) - half[1] + r
    out = np.hypot(np.maximum(dx, 0), np.maximum(dy, 0)) + np.minimum(np.maximum(dx, dy), 0) - r
    inside = 1 - smooth(-0.0045, 0.0012, out)
    rough_noise = noise(size, 60, 60, 64)
    grit = noise(size, 7, 7, 65, 0.3)
    pits = smooth(0.72, 0.86, noise(size, 22, 22, 66, 0.5)) * inside
    deep = rng.random(count)[number]
    lean = (rng.random(count)[number] - 0.5) * fx / bw + (rng.random(count)[number] - 0.5) * fy / bh
    top = 0.78 + deep * 0.16 + lean * 0.14 + rough_noise * 0.08
    mortar = 0.34 + rough_noise * 0.16 + grit * 0.05
    height = mortar * (1 - inside) + top * inside - pits * 0.22 + grit * 0.02
    tone = rng.random(count)[number]
    kinds = np.array([[146, 90, 72], [130, 76, 62], [160, 108, 86], [112, 70, 60], [170, 126, 102]]) / 255
    which = rng.choice(5, count, p=[0.32, 0.26, 0.2, 0.12, 0.1])[number]
    color = kinds[which] * (0.86 + tone * 0.24)[..., None]
    spots = noise(size, 120, 120, 67)
    color = mix(color, color * 0.62, smooth(0.55, 0.95, spots) * 0.7)
    color = mix(color, srgb(206, 186, 164), smooth(0.62, 0.95, noise(size, 260, 260, 68)) * 0.35)
    color = color * (0.86 + grit * 0.28)[..., None]
    color = mix(color, srgb(70, 40, 32), pits * 0.6)
    joint = mix(srgb(176, 164, 148), srgb(146, 134, 120), rough_noise) * (0.9 + grit * 0.18)[..., None]
    color = mix(joint, color, inside)
    shade = 0.55 + 0.45 * smooth(0.3, 0.8, ndimage.gaussian_filter(height, 3, mode="wrap"))
    rough = 0.86 + grit * 0.1
    write(folder, "brick", color, height * 0.011, wide, rough, shade)
    save(folder, "brick_h", np.dstack([height] * 3), 92)


def plaster(folder):
    n, meters = 1024, 1.6
    size = (n, n)
    broad = noise(size, 420, 420, 80)
    trowel = noise(size, 260, 60, 81) * 0.6 + noise(size, 60, 220, 82) * 0.4
    grit = noise(size, 6, 6, 83, 0.3)
    tone = 0.97 + broad * 0.03 - trowel * 0.02
    color = srgb(232, 226, 215) * tone[..., None]
    height = trowel * 0.0016 + broad * 0.002 + grit * 0.00012
    write(folder, "plaster", color, height, meters, 0.86 + trowel * 0.1)


def weave(size, threads):
    """Threads that go over and under each other: heights, and which lies on top."""
    x, y = grid(size, threads, threads)
    x = x + (noise(size, 300, 300, 90) - 0.5) * 0.7
    y = y + (noise(size, 300, 300, 91) - 0.5) * 0.7
    over = (np.floor(x) + np.floor(y)) % 2
    cx, cy = np.abs(np.sin(x * np.pi)), np.abs(np.sin(y * np.pi))
    up = np.sqrt(cx) * (0.55 + 0.45 * cy)
    across = np.sqrt(cy) * (0.55 + 0.45 * cx)
    return np.where(over > 0.5, up, across), over, np.floor(x), np.floor(y)


def cloth(folder):
    """Linen in a neutral tone that materials color, 0.3 meters wide."""
    n, meters = 1024, 0.3
    size, threads = (n, n), 96
    height, over, tx, ty = weave(size, threads)
    slub = noise(size, 260, 8, 92) * (1 - over) + noise(size, 8, 260, 93) * over
    fuzz = noise(size, 4, 4, 94, 0.2)
    tone = 0.62 + height * 0.26 + slub * 0.12 + fuzz * 0.06
    write(folder, "cloth", np.dstack([tone] * 3), height * 0.0005 + slub * 0.0002, meters,
          0.88 + fuzz * 0.1, 0.6 + 0.4 * height)


def leather(folder):
    n, meters = 1024, 0.4
    size = (n, n)
    rng = np.random.default_rng(SEED + 9)
    from scipy.spatial import cKDTree
    count = 11000
    points = rng.random((count, 2)) * n
    x, y = np.meshgrid(np.arange(n) + 0.5, np.arange(n) + 0.5)
    bend = 14
    xx = x + (noise(size, 90, 90, 100) - 0.5) * bend
    yy = y + (noise(size, 90, 90, 101) - 0.5) * bend
    near, _ = cKDTree(points, boxsize=n).query(np.dstack([xx % n, yy % n]).reshape(-1, 2), k=2)
    gap = (near[:, 1] - near[:, 0]).reshape(size)
    cell = smooth(0.2, 4.0, gap)
    crease = smooth(0.80, 0.97, noise(size, 300, 120, 102, 0.6))
    broad = noise(size, 400, 400, 103)
    color = mix(srgb(112, 64, 38), srgb(142, 88, 55), cell * 0.25 + broad * 0.75)
    color = mix(color, srgb(74, 34, 17), crease * 0.45)
    height = cell * 0.00012 - crease * 0.0003 + broad * 0.0004
    rough = 0.50 - cell * 0.12 + broad * 0.14 + crease * 0.12
    write(folder, "leather", color, height, meters, rough, 0.75 + cell * 0.25)


def rug(folder):
    """A woven rug, 2.4 by 1.6 meters, that does not repeat."""
    size, wide, high = (1408, 2112), 2.4, 1.6
    x, y = grid(size, wide, high)
    step = 0.02
    gx, gy = np.floor(x / step) * step + step / 2, np.floor(y / step) * step + step / 2
    cx, cy = np.abs(gx - wide / 2), np.abs(gy - high / 2)
    cream, rust, blue, dark = srgb(206, 190, 162), srgb(146, 66, 44), srgb(46, 66, 84), srgb(44, 38, 38)
    ochre = srgb(188, 138, 70)
    color = np.broadcast_to(cream, (*size, 3)).copy()

    def put(mask, tone):
        color[mask] = tone
    edge = np.minimum(wide / 2 - cx, high / 2 - cy)
    put(edge < 0.24, rust)
    put((edge > 0.1) & (edge < 0.14), cream)
    zig = np.abs(((gx + gy) / 0.08) % 2 - 1)
    put((edge > 0.14) & (edge < 0.2) & (zig > 0.5), blue)
    put(edge < 0.04, dark)
    inner = edge > 0.24
    for middle in (-0.62, 0.0, 0.62):
        far = np.abs(gx - wide / 2 - middle) / 0.30 + cy / 0.50
        put(inner & (far < 1.0), blue)
        put(inner & (far < 0.84), cream)
        put(inner & (far < 0.72), rust)
        put(inner & (far < 0.44), ochre)
        put(inner & (far < 0.24), dark)
    small = (np.abs((gx / 0.16) % 1 - 0.5) + np.abs((gy / 0.16) % 1 - 0.5)) < 0.18
    blank = np.all(np.isclose(color, cream), axis=2) & inner
    put(blank & small & (cy > 0.2), ochre)
    knots = np.abs(np.sin(x / 0.004 * np.pi)) ** 0.7 * np.abs(np.sin(y / 0.005 * np.pi)) ** 0.7
    fuzz = noise(size, 5, 5, 111, 0.2)
    lines = noise(size, 900, 7, 112, 0.4)
    broad = noise(size, 600, 600, 113)
    color = color * (0.52 + knots * 0.34 + fuzz * 0.16 + lines * 0.16 + broad * 0.1)[..., None]
    height = knots * 0.0016 + fuzz * 0.0007 + lines * 0.0004
    write(folder, "rug", color, height, wide, 0.93 + fuzz * 0.06, 0.55 + 0.45 * knots)


def marble(folder):
    n, meters = 1024, 0.9
    size = (n, n)
    veins = np.zeros(size)
    for index, (scale, power, strength) in enumerate([(520, 26, 0.9), (330, 34, 0.55), (160, 40, 0.3)]):
        field = noise(size, scale, scale * 0.8, 120 + index, 1.0)
        line = 1 - np.abs(field * 2 - 1)
        veins = np.maximum(veins, line ** power * strength * (0.4 + noise(size, 300, 300, 130 + index)))
    clouds = noise(size, 420, 420, 124)
    color = mix(srgb(236, 233, 228), srgb(206, 204, 202), clouds * 0.7)
    color = mix(color, srgb(112, 110, 114), np.clip(veins, 0, 1) * 0.8)
    write(folder, "marble", color, clouds * 0.00005, meters, 0.14 + veins * 0.1 + clouds * 0.05)


def metal(folder):
    """Brushed, in a neutral tone, 0.3 meters wide."""
    size, meters = (512, 1024), 0.3
    lines = noise(size, 800, 2.2, 140, 0.2)
    spots = noise(size, 200, 160, 141)
    tone = 0.9 + lines * 0.08 - spots * 0.05
    write(folder, "metal", np.dstack([tone] * 3), lines * 0.000012, meters, 0.55 + lines * 0.2 + spots * 0.25)


def glaze(folder):
    """Speckled stoneware, 0.4 meters wide."""
    n, meters = 1024, 0.4
    size = (n, n)
    spots = smooth(0.80, 0.9, noise(size, 9, 9, 150, 0.6)) * smooth(0.3, 0.7, noise(size, 60, 60, 151))
    broad = noise(size, 300, 200, 152)
    color = mix(srgb(222, 214, 198), srgb(198, 186, 166), broad * 0.6)
    color = mix(color, srgb(96, 72, 52), spots * 0.75)
    rings = noise(size, 5000, 14, 153, 0.6)
    write(folder, "glaze", color, rings * 0.0004 + broad * 0.0006, meters, 0.24 + spots * 0.25 + broad * 0.12)


def painting(folder):
    """Hills in mist, for the wall."""
    size = (1024, 768)
    x, y = grid(size, 1, 1)
    sky = mix(srgb(226, 196, 156), srgb(122, 146, 158), 1 - smooth(0.0, 0.62, y))
    sun = np.exp(-(((x - 0.64) / 0.07) ** 2 + ((y - 0.34) / 0.0525) ** 2) ** 2)
    color = mix(sky, srgb(250, 232, 196), sun * 0.9)
    tones = [srgb(170, 164, 152), srgb(128, 136, 132), srgb(84, 104, 102), srgb(48, 70, 70), srgb(26, 40, 42)]
    for index, tone in enumerate(tones):
        line = noise((8, size[1]), 420 / (1 + index * 0.35), 1, 160 + index, 0.8)[3]
        top = 0.46 + index * 0.11 - (line - 0.5) * (0.2 - index * 0.015)
        cover = smooth(-0.002, 0.004, y - top[None, :])
        fog = mix(tone, srgb(212, 196, 170), np.exp(-np.maximum(y - top[None, :], 0) * 9) * 0 + smooth(0.02, 0.24, y - top[None, :]) * 0.5)
        color = mix(color, fog, cover)
    brush = noise(size, 90, 9, 170, 0.5)
    canvas = np.abs(np.sin(x * 768 / 3 * np.pi)) * np.abs(np.sin(y * 1024 / 3 * np.pi))
    color = color * (0.9 + brush * 0.16)[..., None]
    write(folder, "painting", color, brush * 0.0006 + canvas * 0.0002, 0.6, 0.62 + brush * 0.2)


def pages(folder):
    """The edges of the pages of a book, 0.1 meters wide."""
    size = (256, 256)
    lines = noise(size, 2000, 2.5, 180, 0.1)
    color = srgb(226, 214, 190) * (0.74 + lines * 0.3)[..., None]
    write(folder, "pages", color, lines * 0.0002, 0.1, 0.9 + lines * 0.05)


ALL = [floor, walnut, brick, plaster, cloth, leather, rug, marble, metal, glaze, painting, pages]


def leaf(folder):
    """One leaf along x, with its veins."""
    size = (512, 768)
    x, y = grid(size, 1, 1)
    side = np.abs(y - 0.5) * 2
    middle = np.exp(-(side / 0.022) ** 2)
    along = x - side * 0.17 - side ** 2 * 0.03
    wave = (along * 11) % 1
    vein = np.exp(-((np.minimum(wave, 1 - wave)) / 0.055) ** 2) * (1 - side * 0.5)
    small = noise(size, 40, 30, 190, 0.6)
    broad = noise(size, 400, 300, 191)
    color = mix(srgb(46, 88, 38), srgb(72, 114, 46), broad)
    color = color * (0.86 + small * 0.24)[..., None]
    color = mix(color, srgb(150, 172, 98), np.clip(middle * 0.85 + vein * 0.45, 0, 1))
    swell = np.abs(np.sin(along * 11 * np.pi)) ** 0.6 * (1 - side * 0.4)
    height = swell * 0.0045 - middle * 0.003 + small * 0.0008
    write(folder, "leaf", color, height, 0.3, 0.42 + small * 0.12, 0.8 + 0.2 * swell)


ALL.append(leaf)
