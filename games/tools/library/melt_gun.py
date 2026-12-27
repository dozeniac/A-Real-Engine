"""The files of the Melt Gun, which the library has and the game Meltdown shows.

Its scripts and shaders are in the folder `melt_gun`. The models and sounds there
are written by `cargo run -p real_props --example melt_gun`."""
from pathlib import Path

from parts import around_x, around_y, mesh, part, prefab, script, sensor

HERE = Path(__file__).parent / "melt_gun"
ENTRY = "melt-gun"
# Where it lies in every project, because its files name each other.
HOME = f"library/{ENTRY}"

GLASS = "(0.02, 0.03, 0.05, 0.55)"
# The buttons of the four guns: icon and color.
BUTTONS = [("fire", (0.4, 0.7, 1, 1)), ("line-segment", (1, 0.28, 0.22, 1)), ("atom", (0.62, 0.45, 1, 1)), ("bomb", (1, 0.6, 0.2, 1))]

# Effects fly along the axis Y, and what they belong to looks along -Z.
AHEAD = around_x(-90)
WHITE_HOT = (1, 0.69, 0.38)
EMBER = "(1, 0.45, 0.17)"


def emitter(**settings):
    return "(settings: (" + ", ".join(f"{name}: {value}" for name, value in settings.items()) + "))"


def span(low, high=None):
    return f"(min: {low}, max: {low if high is None else high})"


def curve(*steps):
    """Colors and how much of them is there, by the time from 0 to 1."""
    return "[" + ", ".join(f"({time}, ({r}, {g}, {b}, {share}))" for time, (r, g, b), share in steps) + "]"


def burst(count):
    return {"rate": 0, "duration": 0.1, "looping": "false", "bursts": f"[(time: 0, count: {count})]"}


def sparks(rate, angle=0.95, lifetime=(0.25, 0.85), speed=(2, 7), gravity=-12, **more):
    return emitter(**{
        "rate": rate, "max_particles": 400, "shape": f"Cone(angle: {angle}, radius: 0.05)", "lifetime": span(*lifetime),
        "speed": span(*speed), "gravity": f"(0, {gravity}, 0)", "size": span(0.018, 0.045), "stretch": 0.045,
        "color": curve((0, (1, 0.79, 0.32), 1), (0.6, (1, 0.346, 0.13), 1), (1, (1, 0.05, 0.003), 0)),
        "brightness": span(1.5, 3.5), "blend": "Additive", **more})


def flames(rate):
    return emitter(
        rate=rate, autoplay="false", max_particles=80, shape="Cone(angle: 1.1, radius: 0.1)", lifetime=span(0.3, 0.6),
        speed=span(0.2, 0.9), wind="(0, 1.7, 0)", drag=3, turbulence=1.5, turbulence_size=0.7, size=span(0.18, 0.42),
        size_curve="[(0, 0.6), (0.3, 1), (1, 0.2)]", rotation=span(0, 6.283), picture="Cloud",
        color=curve((0, (1, 0.69, 0.26), 0), (0.1, (1, 0.5, 0.12), 0.7), (0.4, (1, 0.14, 0.008), 0.35), (0.85, (0.25, 0.014, 0.001), 0)),
        blend="Additive", soft=0.15)


def smoke(rate, gray, size=0.9, **more):
    light, dark = (round(gray * 1.4, 4),) * 3, (gray,) * 3
    return emitter(**{
        "rate": rate, "max_particles": 70, "shape": "Sphere(radius: 0.12)", "lifetime": span(1.8, 3.4), "speed": span(0.1, 0.4),
        "wind": "(0.18, 1.1, 0)", "drag": 2, "turbulence": 0.5, "size": span(round(size * 0.35, 3), round(size * 0.7, 3)),
        "size_curve": "[(0, 0.5), (1, 2.6)]", "rotation": span(0, 6.283), "spin": span(-0.5, 0.5), "picture": "Cloud",
        "color": curve((0, dark, 0), (0.15, dark, 0.5), (1, light, 0)), "brightness": span(0.7, 1.1), "soft": 0.4,
        "light": "[(0, 0.8)]", **more})


def glow(color, size, bright):
    """A ball of light that stays where its object is."""
    return emitter(
        rate=50, prewarm=0.1, max_particles=12, space="Local", lifetime=span(0.09), speed=span(0),
        size=span(round(size * 0.8, 3), round(size * 1.15, 3)), rotation=span(0, 6.283),
        color=curve((0, color, 0), (0.3, color, 0.5), (1, color, 0)), brightness=span(bright), blend="Additive")


def trail(color, size, seconds):
    """What something fast leaves behind in the air for a moment."""
    return emitter(
        rate=260, max_particles=90, lifetime=span(seconds), speed=span(0), size=span(size), size_curve="[(0, 1), (1, 0.1)]",
        color=curve((0, color, 1), (0.3, color, 1), (1, color, 0)), blend="Additive")


def light(color, intensity, reach):
    return f"(color: {color}, intensity: {intensity}, range: {reach})"


def looped(name, volume):
    return f'(sound: "{HOME}/{name}.wav", volume: {volume}, looping: true, paused: {"false" if volume else "true"})'


def ray(name, color, sparks_, flames_, smoke_):
    """Everything about a beam that goes on for as long as the trigger is held."""
    band = mesh(f"{HOME}/beam.glb#beam", "%s")
    return prefab(
        part("Beam"),
        part("Core", MeshRenderer=band % f"{HOME}/beam_core.material.ron"),
        part("Halo", MeshRenderer=band % f"{HOME}/beam_halo.material.ron"),
        part("Muzzle light", PointLight=light("(1, 1, 1)", 0, 3)),
        part("Noise", AudioSource=looped(name, 0)),
        part("Hit"),
        part("Light", 5, at=(0, 0, -0.35), PointLight=light(color, 0, 6)),
        part("Sparks", 5, at=(0, 0, -0.03), turn=AHEAD, ParticleEmitter=sparks(sparks_, autoplay="false")),
        part("Flames", 5, at=(0, 0, -0.05), turn=AHEAD, ParticleEmitter=flames(flames_)),
        part("Smoke", 5, at=(0, 0, -0.1), turn=AHEAD, ParticleEmitter=smoke(smoke_, 0.07, autoplay="false")))


def material(shader, opacity=1):
    if shader == "beam":
        return (f'(surface: Lit, color: (0, 0, 0, {opacity}), params: (0, 1, 1, 0), transparency: Blend, '
                f'shader: Some("{HOME}/beam.wgsl"))\n')
    return f'(surface: Lit, color: (1, 1, 1, 1), params: (0.35, 0.42, 1, 0), shader: Some("{HOME}/{shader}.wgsl"))\n'


GUN = mesh(f"{HOME}/heat_beam.glb#gun", f"{HOME}/gun.material.ron")


def firing():
    """The gun that melts: its models, sounds and effects. It needs something that holds it."""
    purple, warm = (0.447, 0.326, 1), (1, 0.52, 0.13)
    files = {
        # One gun for a hand or a machine, with its settings in the Inspector.
        "weapon.prefab.ron": prefab(part("Melt weapon", Scripts=script(ENTRY, "fire")), part("Gun", MeshRenderer=GUN)),
        "gun.material.ron": material("gun"),
        "beam_core.material.ron": material("beam", 0.95),
        "beam_halo.material.ron": material("beam", 0.6),
        "heat_beam.prefab.ron": ray("heat_beam", "(1, 0.17, 0.02)", 90, 45, 10),
        "laser.prefab.ron": ray("laser", "(1, 0.07, 0.03)", 180, 12, 6),
        "flash.prefab.ron": prefab(part("Flash", PointLight=light("(1, 1, 1)", 5, 3), Scripts=script(ENTRY, "flash"))),
        "bolt.prefab.ron": prefab(
            part("Bolt", PointLight=light("(0.263, 0.101, 1)", 5, 4), Scripts=script(ENTRY, "shot")),
            part("Glow", ParticleEmitter=glow(purple, 0.42, 3)),
            part("Trail", ParticleEmitter=trail((0.263, 0.101, 1), 0.24, 0.14))),
        "charge.prefab.ron": prefab(
            part("Charge", PointLight=light(EMBER, 3, 3), Scripts=script(ENTRY, "shot")),
            part("Shell", scale=(0.09, 0.07, 0.09), MeshRenderer=mesh("cylinder", f"{HOME}/charge.material.ron")),
            part("Glow", ParticleEmitter=glow(warm, 0.26, 2)),
            part("Trail", ParticleEmitter=trail((1, 0.21, 0.02), 0.09, 0.25))),
        "charge.material.ron": "(surface: Lit, color: (0.051, 0.015, 0.005, 1), emissive: (3, 1.1, 0.2), params: (0, 0.6, 1, 0))\n",
        "burning.prefab.ron": prefab(
            part("Burning thermite", PointLight=light(EMBER, 9, 7), AudioSource=looped("burning", 0.56), Scripts=script(ENTRY, "burning")),
            part("Sparks", turn=AHEAD, ParticleEmitter=sparks(220, 0.6, (0.4, 1.1))),
            part("Glow", ParticleEmitter=glow(WHITE_HOT, 0.55, 4)),
            part("Smoke", turn=AHEAD, ParticleEmitter=smoke(14, 0.4))),
        "blast.prefab.ron": prefab(
            part("Blast", Scripts=script(ENTRY, "flash", '"seconds": Number(0.5), "stays": Number(5)')),
            part("Light", at=(0, 0, -0.5), PointLight=light("(0.63, 0.21, 0.54)", 40, 9)),
            part("Core", ParticleEmitter=emitter(
                **burst(5), lifetime=span(0.08, 0.18), speed=span(0, 0.5), size=span(1.2, 2),
                color=curve((0, (0.558, 0.46, 1), 1), (0.2, (0.5, 0.39, 1), 1), (1, (0.263, 0.101, 1), 0)),
                brightness=span(2), blend="Additive", soft=0.3)),
            part("Fire", turn=AHEAD, ParticleEmitter=emitter(
                **burst(18), shape="Cone(angle: 1.3, radius: 0.15)", lifetime=span(0.35, 0.8), speed=span(1, 4), drag=1.5,
                gravity="(0, 2.9, 0)", size=span(0.5, 1.2), size_curve="[(0, 0.5), (0.3, 1), (1, 1.4)]", rotation=span(0, 6.283),
                spin=span(-1, 1), picture="Cloud",
                color=curve((0, (1, 0.6, 0.21), 0.9), (0.3, (1, 0.2, 0.02), 0.6), (1, (0.3, 0.008, 0.001), 0)),
                brightness=span(0.9, 1.6), blend="Additive", soft=0.3)),
            part("Sparks", turn=AHEAD, ParticleEmitter=sparks(angle=1.3, lifetime=(0.4, 1.3), speed=(4, 14), gravity=-13.7, **burst(90))),
            part("Smoke", turn=AHEAD, ParticleEmitter=smoke(
                gray=0.06, size=1.6, **{**burst(10), "lifetime": span(2, 4), "speed": span(0.5, 1.5), "shape": "Cone(angle: 1.3, radius: 0.15)"}))),
    }
    files.update({file.name: file for file in sorted(HERE.iterdir()) if file.stem not in ("gun", "stand") or file.suffix in (".wgsl", ".glb")})
    return files


def screen():
    parts = [part("Melt Gun screen", UiElement="(fill: (1, 1))"),
             part("Crosshair", 0, UiElement="(anchor: Center)", UiIcon='(name: "plus", size: 22, outline: 2)'),
             part("Way", 0, UiElement="(anchor: Bottom, position: (0, -84))", UiText='(text: "Heat beam", size: 20, outline: 2)'),
             part("Ways", 0, UiElement="(anchor: Bottom, position: (0, -16))", UiList="(direction: Right, gap: 8)")]
    for index, (icon, color) in enumerate(BUTTONS):
        color = f"({', '.join(map(str, color))})"
        parts.append(part(f"Way {index + 1}", 3, UiElement="(size: (60, 60))",
                          UiPanel=f"(color: {GLASS}, corner: 16, border: 2, border_color: {color})",
                          UiIcon=f'(name: "{icon}", filled: true, size: 28, color: {color})', UiButton="(keyboard: false)"))
        parts.append(part("Key", len(parts) - 1, UiElement="(anchor: TopLeft, position: (7, 3))",
                          UiText=f'(text: "{index + 1}", size: 13, color: (0.75, 0.8, 0.88, 1))'))
    touch = len(parts)
    parts += [part("Touch", 0, UiElement="(fill: (1, 1), visible: false)"),
              part("Melt fire", touch, UiElement="(anchor: Right, position: (-28, 0), size: (112, 112))",
                   UiPanel=f"(color: {GLASS}, corner: 56)", UiIcon='(name: "fire", filled: true, size: 50)', UiButton="(keyboard: false)")]
    return prefab(*parts)


def holding():
    """The stand with the gun, and what lets a player hold it in every view."""
    def rock(name, at, turn, size):
        return part(name, at=at, turn=around_y(turn), scale=size, MeshRenderer=mesh("rock", "rock"), MeshCollider="()", Meltable="()")

    return {
        "melt-gun.prefab.ron": prefab(
            part("Melt Gun", Collider=sensor((1.9, 2.4, 1.9), (0, 1.2, 0)), Scripts=script(ENTRY, "stand")),
            part("Stand", Prop="(kind: Block, size: (0.8, 0.85, 0.8), body: Stone, top: Slabs, moss: 0.2)"),
            part("Shown gun", at=(0, 1.35, 0), turn=around_y(-60), scale=(3.2, 3.2, 3.2), MeshRenderer=GUN),
            part("Glow", at=(0, 1.7, -0.4), PointLight="(color: (0.4, 0.7, 1), intensity: 5, range: 4)"),
            rock("Large rock", (-1.35, -0.08, 1.3), 20, (2.0, 2.1, 1.9)),
            rock("Rock", (1.35, -0.06, 0.9), 130, (1.3, 1.25, 1.3))),
        "gun.prefab.ron": prefab(
            part("Melt Gun in hand", Scripts=f'[(file: "{HOME}/gun.lua"), (file: "{HOME}/fire.lua")]'), part("Gun", MeshRenderer=GUN)),
        "screen.prefab.ron": screen(),
        "stand.lua": HERE / "stand.lua",
        "gun.lua": HERE / "gun.lua",
    }
