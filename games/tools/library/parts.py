"""How prefabs and materials are written, for the builders of the library and of Meltdown."""
import json
import math


def part(name, parent=0, at=None, turn=None, scale=None, prefab=None, **components):
    """An object. `turn` is a quaternion, `at` and `scale` are three numbers."""
    place = []
    if at:
        place.append(f"translation: ({', '.join(map(str, at))})")
    if turn:
        place.append(f"rotation: ({', '.join(map(str, turn))})")
    if scale:
        place.append(f"scale: ({', '.join(map(str, scale))})")
    if place:
        components = {"Transform": f"({', '.join(place)})", **components}
    return name, parent, prefab, components


def prefab(*parts):
    lines = ["(", "    version: 1,", "    entities: ["]
    for index, (name, parent, file, components) in enumerate(parts):
        lines += ["        (", f"            name: Some({json.dumps(name)}),"]
        if index:
            lines.append(f"            parent: Some({parent}),")
        if file:
            lines.append(f"            prefab: Some({json.dumps(file)}),")
        if components:
            lines.append("            components: {")
            lines += [f"                {json.dumps(key)}: {value}," for key, value in components.items()]
            lines.append("            },")
        lines.append("        ),")
    return "\n".join(lines + ["    ],", ")", ""])


def around_y(degrees):
    half = math.radians(degrees) / 2
    return (0, round(math.sin(half), 4), 0, round(math.cos(half), 4))


def around_x(degrees):
    _, sine, _, cosine = around_y(degrees)
    return (sine, 0, 0, cosine)


def around_z(degrees):
    _, sine, _, cosine = around_y(degrees)
    return (0, 0, sine, cosine)


def mesh(shape, material):
    return f"(mesh: {json.dumps(shape)}, material: {json.dumps(material)})"


def script(entry, name, values=""):
    more = f", values: {{{values}}}" if values else ""
    return f'[(file: "library/{entry}/{name}.lua"{more})]'


def sensor(size, offset=(0, 0, 0)):
    size, offset = (", ".join(map(str, one)) for one in (size, offset))
    return f"(shape: Box(size: ({size})), offset: ({offset}), sensor: true)"


def lit(color, metal=0.0, rough=0.6, glow=(0, 0, 0)):
    r, g, b = color
    return f"(surface: Lit, color: ({r}, {g}, {b}, 1), emissive: ({', '.join(map(str, glow))}), params: ({metal}, {rough}, 0, 0))\n"
