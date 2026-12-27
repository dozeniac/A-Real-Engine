"""Shapes made from numbers, with places for images in meters, and a writer for .glb files."""
import json
import math
import struct

import numpy as np


class Shape:
    """Points, places in images and triangles. Normals are found when it is written."""

    def __init__(self, points, uv, triangles):
        self.points = np.asarray(points, float).reshape(-1, 3)
        self.uv = np.asarray(uv, float).reshape(-1, 2)
        self.triangles = np.asarray(triangles, int).reshape(-1, 3)

    def moved(self, x=0, y=0, z=0):
        return Shape(self.points + (x, y, z), self.uv, self.triangles)

    def turned(self, axis, degrees):
        c, s = math.cos(math.radians(degrees)), math.sin(math.radians(degrees))
        m = {"x": [[1, 0, 0], [0, c, -s], [0, s, c]], "y": [[c, 0, s], [0, 1, 0], [-s, 0, c]],
             "z": [[c, -s, 0], [s, c, 0], [0, 0, 1]]}[axis]
        return Shape(self.points @ np.array(m).T, self.uv, self.triangles)

    def scaled(self, x, y, z):
        return Shape(self.points * (x, y, z), self.uv, self.triangles)

    def images(self, wide, high, across=0.0, down=0.0):
        """How many meters an image covers."""
        return Shape(self.points, self.uv / (wide, high) + (across, down), self.triangles)

    def bent(self, change):
        return Shape(change(self.points), self.uv, self.triangles)


def join(*shapes):
    points, uv, triangles, start = [], [], [], 0
    for shape in shapes:
        points.append(shape.points)
        uv.append(shape.uv)
        triangles.append(shape.triangles + start)
        start += len(shape.points)
    return Shape(np.concatenate(points), np.concatenate(uv), np.concatenate(triangles))


def normals(shape):
    """Smooth ones, where large faces count for more. Points in the same place share theirs."""
    a, b, c = (shape.points[shape.triangles[:, i]] for i in range(3))
    flat = np.cross(b - a, c - a)
    _, same = np.unique(np.round(shape.points, 5), axis=0, return_inverse=True)
    same = same.reshape(-1)
    total = np.zeros((same.max() + 1, 3))
    for i in range(3):
        np.add.at(total, same[shape.triangles[:, i]], flat)
    out = total[same]
    return out / np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-12)


def sheet(points, uv, flip=False):
    """Joins rows of points. Seen from the side where columns go right and rows go down."""
    rows, columns = points.shape[:2]
    at = np.arange(rows * columns).reshape(rows, columns)
    a, b, c, d = at[:-1, :-1].ravel(), at[:-1, 1:].ravel(), at[1:, 1:].ravel(), at[1:, :-1].ravel()
    triangles = np.concatenate([np.stack([a, d, c], 1), np.stack([a, c, b], 1)])
    return Shape(points, uv, triangles[:, ::-1] if flip else triangles)


SIDES = [((1, 0, 0), (0, 0, -1), (0, 1, 0)), ((-1, 0, 0), (0, 0, 1), (0, 1, 0)), ((0, 1, 0), (1, 0, 0), (0, 0, -1)),
         ((0, -1, 0), (1, 0, 0), (0, 0, 1)), ((0, 0, 1), (1, 0, 0), (0, 1, 0)), ((0, 0, -1), (-1, 0, 0), (0, 1, 0))]


def box(size, round_=0.004, steps=2, inner=1, at=(0, 0, 0), along=None):
    """A box with round edges. Images lie on it in meters, by the place, so that boxes next to
    each other go on. Wood runs along `along`, or along the longest side."""
    size, at = np.array(size, float), np.array(at, float)
    round_ = min(max(round_, 1e-5), size.min() / 2 * 0.999)
    grain = int(np.argmax(size)) if along is None else "xyz".index(along)
    parts = []
    for normal, right, up in SIDES:
        normal, right, up = (np.array(v, float) for v in (normal, right, up))

        def line(length):
            half, flat = length / 2, length / 2 - round_
            angle = np.linspace(-math.pi / 4, 0, steps + 1)[:-1]
            edge = np.tan(angle)  # from the corner to where it is flat
            middle = np.linspace(-flat, flat, inner + 1)
            zero = np.zeros(len(edge))
            return (np.concatenate([zero - flat, middle, zero + flat]),
                    np.concatenate([edge, np.zeros(len(middle)), -edge[::-1]]))
        (x, bx), (y, by) = line(abs(size @ right)), line(abs(size @ up))
        y, by = y[::-1], by[::-1]
        gx, gy = np.meshgrid(x, y)
        ax, ay = np.meshgrid(bx, by)
        out = normal + ax[..., None] * right + ay[..., None] * up
        out /= np.linalg.norm(out, axis=2, keepdims=True)
        points = normal * (abs(size @ normal) / 2 - round_) + gx[..., None] * right + gy[..., None] * up + out * round_
        points = points + at
        axis = [int(np.argmax(np.abs(v))) for v in (right, up)]
        if axis[1] == grain:
            uv = np.dstack([points[..., axis[1]], points[..., axis[0]]])
        else:
            uv = np.dstack([points[..., axis[0]] * right[axis[0]], -points[..., axis[1]] * up[axis[1]]])
        parts.append(sheet(points, uv))
    return join(*parts)


def ripples(points, size, seed):
    """Soft unevenness between -1 and 1."""
    rng = np.random.default_rng(seed)
    out = np.zeros(len(points))
    for scale, strength in [(1, 0.6), (2.1, 0.3), (4.3, 0.15)]:
        for _ in range(3):
            way = rng.standard_normal(3)
            way *= scale * math.tau / size / np.linalg.norm(way)
            out += np.sin(points @ way + rng.random() * math.tau) * strength / 1.7
    return out


def cushion(size, round_=0.06, puff=0.03, seed=1, uneven=0.006, inner=22):
    """A filled cushion: fuller in the middle, with small dents."""
    shape = box(size, round_, 6, inner)
    p, half = shape.points, np.array(size) / 2
    n = normals(shape)
    share = np.clip(np.abs(p) / half, 0, 1)
    lift = np.zeros_like(p)
    for axis in range(3):
        others = [i for i in range(3) if i != axis]
        inside = np.prod(1 - share[:, others] ** 2.6, axis=1)
        lift[:, axis] = n[:, axis] ** 3 * inside * puff
    dents = ripples(p, 0.45, seed)[:, None] * n * uneven
    return Shape(p + lift + dents, shape.uv, shape.triangles)


def pillow(wide, high, thick, seed=1):
    """A thrown pillow with pointed corners and a seam."""
    n = 34
    s = np.linspace(-1, 1, n)
    s = np.sign(s) * (1 - (1 - np.abs(s)) ** 1.35)
    x, y = np.meshgrid(s, s[::-1])
    pinch = 1 - 0.14 * (1 - x ** 2) * np.abs(y) ** 2
    pinch2 = 1 - 0.14 * (1 - y ** 2) * np.abs(x) ** 2
    px, py = x * pinch2 * wide / 2, y * pinch * high / 2
    body = np.clip((1 - x ** 2) * (1 - y ** 2), 0, 1) ** 0.58 * thick / 2
    sides = []
    for sign in (1, -1):
        flat = np.dstack([px, py, np.zeros_like(px)]).reshape(-1, 3)
        folds = (ripples(flat, 0.3, seed + sign) * 0.016).reshape(x.shape)
        folds = folds * np.clip((1 - x ** 2) * (1 - y ** 2) * 3, 0, 1)
        points = np.dstack([px, py, sign * (body + folds)])
        sides.append(sheet(points, np.dstack([px * sign, -py]), sign < 0))
    return join(*sides)


def lathe(profile, sides=48, caps=True):
    """Turns a line of (radius, height), from below to above, around the middle."""
    line = np.array(profile, float)
    long = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(line, axis=0).T))])
    angle = np.linspace(0, math.tau, sides + 1)
    points = np.zeros((len(line), sides + 1, 3))
    points[..., 0] = line[:, :1] * np.cos(angle)
    points[..., 1] = line[:, 1:]
    points[..., 2] = -line[:, :1] * np.sin(angle)
    wide = max(line[:, 0].max() * math.tau, 1e-6)
    uv = np.dstack(np.meshgrid(angle / math.tau * wide, -long))
    return sheet(points[::-1], uv[::-1])


def curve(points, steps=8):
    """A soft line through points."""
    p = np.array(points, float)
    p = np.concatenate([[2 * p[0] - p[1]], p, [2 * p[-1] - p[-2]]])
    out = []
    for i in range(1, len(p) - 2):
        for t in np.arange(steps) / steps:
            a, b, c, d = p[i - 1:i + 3]
            out.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t ** 2 + (3 * b - a - 3 * c + d) * t ** 3))
    return np.array(out + [p[-2]])


def tube(path, radius, sides=14, closed=False):
    path = np.array(path, float)
    count = len(path)
    radius = np.broadcast_to(np.asarray(radius, float), (count,))
    if closed:
        way = np.roll(path, -1, 0) - np.roll(path, 1, 0)
    else:
        way = np.gradient(path, axis=0)
    way /= np.linalg.norm(way, axis=1, keepdims=True)
    side = np.cross(way[0], (0.31, 0.9, 0.17))
    rings = []
    for i in range(count):
        side = side - way[i] * (side @ way[i])
        side /= np.linalg.norm(side)
        other = np.cross(way[i], side)
        angle = np.linspace(0, math.tau, sides + 1)
        rings.append(path[i] + (np.cos(angle)[:, None] * side + np.sin(angle)[:, None] * other) * radius[i])
    if closed:
        rings.append(rings[0])
    rings = np.array(rings)
    long = np.arange(len(rings)) * np.linalg.norm(np.diff(path, axis=0), axis=1).mean()
    uv = np.dstack(np.meshgrid(np.linspace(0, math.tau * radius.max(), sides + 1), long))[..., ::-1]
    body = sheet(rings, uv, True)
    if closed:
        return body
    ends = []
    for ring, middle, flip in ((rings[0], path[0], True), (rings[-1], path[-1], False)):
        points = np.stack([np.broadcast_to(middle, ring.shape), ring])
        ends.append(sheet(points, np.zeros((*points.shape[:2], 2)), flip))
    return join(body, *ends)


def rounded_line(wide, high, round_, steps=6):
    """A closed line around a rectangle with round corners, as (x, y)."""
    out = []
    for cx, cy, start in ((1, 1, 0), (-1, 1, 90), (-1, -1, 180), (1, -1, 270)):
        middle = np.array([cx * (wide / 2 - round_), cy * (high / 2 - round_)])
        for a in np.radians(np.linspace(start, start + 90, steps)):
            out.append(middle + round_ * np.array([math.cos(a), math.sin(a)]))
    return np.array(out)


def area(shape):
    a, b, c = (shape.points[shape.triangles[:, i]] for i in range(3))
    return np.linalg.norm(np.cross(b - a, c - a), axis=1) / 2


def write_glb(path, shapes):
    """Writes {name: Shape}."""
    data, views, accessors, meshes = bytearray(), [], [], []

    def add(values, kind, component, target, borders=False):
        blob = values.tobytes()
        views.append({"buffer": 0, "byteOffset": len(data), "byteLength": len(blob), "target": target})
        data.extend(blob + b"\0" * (-len(blob) % 4))
        accessor = {"bufferView": len(views) - 1, "componentType": component, "count": len(values), "type": kind}
        if borders:
            accessor["min"], accessor["max"] = (getattr(values, f)(0).tolist() for f in ("min", "max"))
        accessors.append(accessor)
        return len(accessors) - 1
    for name, shape in shapes.items():
        # What has no area only costs.
        kept = shape.triangles[area(shape) > 1e-10]
        whole = Shape(shape.points, shape.uv, kept)
        meshes.append({"name": name, "primitives": [{
            "attributes": {
                "POSITION": add(whole.points.astype("<f4"), "VEC3", 5126, 34962, True),
                "NORMAL": add(normals(whole).astype("<f4"), "VEC3", 5126, 34962),
                "TEXCOORD_0": add(whole.uv.astype("<f4"), "VEC2", 5126, 34962),
            },
            "indices": add(whole.triangles.astype("<u4").ravel(), "SCALAR", 5125, 34963),
        }]})
    text = json.dumps({
        "asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": list(range(len(meshes)))}],
        "nodes": [{"name": mesh["name"], "mesh": i} for i, mesh in enumerate(meshes)],
        "meshes": meshes, "accessors": accessors, "bufferViews": views, "buffers": [{"byteLength": len(data)}],
    }).encode()
    text += b" " * (-len(text) % 4)
    whole = struct.pack("<III", 0x46546C67, 2, 28 + len(text) + len(data))
    whole += struct.pack("<II", len(text), 0x4E4F534A) + text
    whole += struct.pack("<II", len(data), 0x004E4942) + data
    path.write_bytes(whole)
