"""Writes the scene, the prefabs and the project of games/crate_crash, which shows input
actions: two players, and keys that they change while playing.

    python games/tools/crate_crash/build.py

The scripts are written by hand. The actions come from the engine's usual ones."""
import math
from pathlib import Path

ROOT = Path(__file__).parents[3]
GAME = ROOT / "games/crate_crash"
USUAL = ROOT / "crates/real_input/src/usual.input.ron"
KEYS, PAD = "Keyboard and mouse", "Gamepad"
ISLAND = 15.0  # meters


def text(value):
    return '"' + value.replace("\\", "\\\\").replace('"', '\\"') + '"'


class File:
    def __init__(self):
        self.objects = []

    def add(self, name, parent=None, prefab=None, **components):
        self.objects.append((name, parent, prefab, components))
        return len(self.objects) - 1

    def write(self, path, environment=""):
        lines = ["(", "    version: 1,"]
        if environment:
            lines.append(f"    environment: Some(({environment})),")
        lines.append("    entities: [")
        for name, parent, prefab, components in self.objects:
            lines += ["        (", f"            name: Some({text(name)}),"]
            if parent is not None:
                lines.append(f"            parent: Some({parent}),")
            if prefab:
                lines.append(f"            prefab: Some({text(prefab)}),")
            lines.append("            components: {")
            lines += [f"                {text(key)}: {value}," for key, value in components.items()]
            lines += ["            },", "        ),"]
        lines += ["    ],", ")", ""]
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("\n".join(lines), encoding="utf-8", newline="\n")


def at(x, y, z, turn=0.0):
    half = math.radians(turn) / 2
    return f"(translation: ({x:.2f}, {y:.2f}, {z:.2f}), rotation: (0, {math.sin(half):.5f}, 0, {math.cos(half):.5f}))"


def script(name, values=""):
    return f'[(file: "scripts/{name}.lua", values: {{{values}}})]' if values else f'[(file: "scripts/{name}.lua")]'


# ----------------------------------------------------------------- prefabs

player = File()
player.add("Player", Transform="()", Collider="(shape: Capsule(radius: 0.4, height: 1.8))", CharacterController="()",
           Presence="(radius: 0.9)", Footsteps="()", Scripts=script("player"))
body = player.add("Body", 0, Transform="()")
player.add("Figure", body, Transform="(translation: (0, -0.9, 0))", Figure="(height: 1.8, hat: Cap)",
           AnimationPlayer='(model: "Person")', Limbs="()", AnimationStates="""(
                    states: [
                        (name: "Idle"),
                        (name: "Move", clips: [(clip: "Walk", at: 1.5), (clip: "Run", at: 6)], speed: 1.3),
                        (name: "Jump", looping: false),
                    ],
                    transitions: [
                        (from: "", to: "Jump", when: [(value: "grounded", is: Below(0.5))], fade: 0.1),
                        (from: "Jump", to: "Move", when: [(value: "grounded", is: Above(0.5)), (value: "speed", is: Above(0.3))], fade: 0.1),
                        (from: "Jump", to: "Idle", when: [(value: "grounded", is: Above(0.5))], fade: 0.15),
                        (from: "Idle", to: "Move", when: [(value: "speed", is: Above(0.3))], fade: 0.15),
                        (from: "Move", to: "Idle", when: [(value: "speed", is: Below(0.3))], fade: 0.2),
                    ],
                )""")
player.write(GAME / "prefabs/player.prefab.ron")

# ------------------------------------------------------------------- world

scene = File()
scene.add("Sun", Transform="(rotation: (-0.29317, 0.48398, 0.17615, 0.80547))",
          DirectionalLight="(color: (1, 0.95, 0.86), intensity: 3)")
scene.add("Camera", Transform="(translation: (0, 9, 13))", Camera="()", Scripts=script("camera"))
scene.add("Game", Transform="()", Scripts=script("game"))
island = scene.add("Island", Transform=at(0, -1.5, 0), Collider=f"(shape: Box(size: ({ISLAND}, 3, {ISLAND})))",
                   RigidBody="(kind: Fixed)")
scene.add("Ground", island, Transform="(translation: (0, -1.5, 0))",
          Prop=f"(kind: Block, size: ({ISLAND}, 3, {ISLAND}), body: Bricks, top: Grass, thick: 0.35, tufts: 0.5, moss: 0.5, solid: false)")
scene.add("Sea", Transform="(translation: (0, -4, 0), scale: (260, 1, 260))",
          MeshRenderer='(mesh: "water plane", material: "water")')
CRATES = [(-3, -2, 10), (0, -3, 35), (3, -2, -15), (-4.6, 1.2, 60), (4.6, 1.2, 25), (-1.4, 0.2, 5), (1.6, 0.4, -30), (0, -5.4, 0)]
for number, (x, z, turn) in enumerate(CRATES):
    size = 1.0 + 0.25 * (number % 3 == 0)
    crate = scene.add("Crate", Transform=at(x, size / 2 + 0.05, z, turn), RigidBody="()",
                      Collider=f"(shape: Box(size: ({size}, {size}, {size})))", Scripts=script("crate"))
    kind = "Barrel" if number % 4 == 3 else "Crate"
    scene.add(kind, crate, Transform=f"(translation: (0, {-size / 2}, 0))",
              Prop=f"(kind: {kind}, size: ({size}, {size}, {size}), solid: false)")
for x, z, size, kind in [(-14, -22, 6, "Leafy"), (17, -26, 8, "Fir"), (3, -34, 9, "Leafy"), (-25, 6, 7, "Fir"), (25, 4, 7, "Leafy")]:
    isle = scene.add("Far island", Transform=at(x, -2.6, z, x * 7))
    scene.add("Ground", isle, Transform="(translation: (0, -3, 0))",
              Prop=f"(kind: Block, size: ({size}, 3, {size}), body: Bricks, top: Grass, thick: 0.35, tufts: 0.5, moss: 0.5, solid: false)")
    scene.add("Tree", isle, Transform="()", Plant=f"(kind: {kind})")

# --------------------------------------------------------------- interface


def words(value, size=24, align="Center", more=""):
    return f"(text: {text(value)}, size: {size}, align: {align}{more})"


OUTLINED = ", color: (1, 1, 1, 1), outline: 2"
hud = scene.add("Interface", UiElement="(fill: (1, 1))")
for number, side in ((1, "Left"), (2, "Right")):
    move = 28 if number == 1 else -28
    scene.add(f"Points {number}", hud, UiElement=f"(anchor: Top{side}, position: ({move}, 22))",
              UiText=words("", 26, f"Top{side}", OUTLINED))
scene.add("Hints", hud, UiElement="(anchor: Bottom, position: (0, -20), size: (-40, 0), fill: (1, 0))",
          UiText=words("", 20, "Bottom", OUTLINED))


def finger(name, anchor, place, size, icon, **more):
    return scene.add(f"Touch {name}", hud, UiElement=f"(anchor: {anchor}, position: {place}, size: ({size}, {size}), visible: false)",
                     UiPanel=f"(color: (0.02, 0.04, 0.08, 0.45), corner: {size / 2})", UiButton="(keyboard: false)",
                     TouchControl=f"(control: {text(name)}, only_with_fingers: true{more.get('stick', '')})",
                     **({"UiIcon": f"(name: {text(icon)}, size: {size * 0.45})"} if icon else {}))


stick = finger("move", "BottomLeft", "(34, -34)", 170, "", stick=", stick: true")
scene.add("Knob", stick, UiElement="(anchor: Center, size: (70, 70))", UiPanel="(color: (1, 1, 1, 0.75), corner: 35)")
finger("jump", "BottomRight", "(-34, -34)", 104, "arrow-fat-up")
finger("attack", "BottomRight", "(-156, -34)", 104, "hand-fist")
finger("sprint", "BottomRight", "(-34, -156)", 80, "lightning")
finger("pause", "TopLeft", "(24, 70)", 60, "pause")


def button(name, parent, kind, label, icon="", size="(260, 56)", **more):
    return scene.add(name, parent, "ui button", UiElement=f"(size: {size})", UiStyle=f"(look: {kind})", UiText=words(label, 24),
                     **({"UiIcon": f"(name: {text(icon)}, size: 28)"} if icon else {}), **more)


menu = scene.add("Menu", hud, UiElement="(anchor: Center, size: (380, 0), padding: (40, 34), order: 10, visible: false)",
                 UiStyle="(look: Panel)", UiWindow="()", UiFade="()", UiList="(gap: 14, align: Center)")
scene.add("Title", menu, UiElement="()", UiStyle="(look: Title)", UiText=words("Paused", 40))
button("Continue", menu, "Primary", "Continue", "play", UiOpen="(closes: true)")
button("Open controls", menu, "Secondary", "Controls", "game-controller", UiOpen='(opens: "Controls")')
button("Leave", menu, "Secondary", "Player 2 leaves", "sign-out", UiOpen="(closes: true)",
       Events='{"on_click": [(object: "Game", function: "send_away")]}')

window = scene.add("Controls", hud, UiElement="(anchor: Center, size: (720, -32), fill: (0, 1), order: 11, visible: false)",
                   UiStyle="(look: Panel)", UiWindow="()", UiFade="()", Scripts=script("rebind"))
top = scene.add("Head", window, UiElement="(anchor: Top, position: (0, 22), size: (-56, 56), fill: (1, 0))")
scene.add("Title", top, UiElement="(anchor: Left)", UiStyle="(look: Title)", UiText=words("Controls", 34, "Left"))
scene.add("Close", top, "ui icon button", UiElement="(anchor: Right, size: (52, 52))", UiStyle="(look: Plain)",
          UiIcon='(name: "x", size: 28)', UiOpen="(closes: true)", UiHint='(text: "Close")')
rows = scene.add("Rows", window, UiElement="(anchor: Top, position: (0, 90), size: (-56, -230), fill: (1, 1))",
                 UiScroll="()", UiList="(gap: 8, align: Start)")


def row(label, *cells):
    line = scene.add(label, rows, UiElement="(size: (-22, 50), fill: (1, 0))")
    scene.add("Label", line, UiElement="(anchor: Left)", UiStyle="(look: Text)", UiText=words(label, 23, "Left"))
    for place, name in zip((-216, 0), cells):
        if name:
            scene.add(name, line, "ui button", UiElement=f"(anchor: Right, position: ({place}, 0), size: (208, 48))",
                      UiStyle="(look: Field)", UiText=words("", 21))
    return line


def heading(line, *labels):
    for place, label in zip((-216, 0), labels):
        scene.add("Heading", line, UiElement=f"(anchor: Right, position: ({place}, 0), size: (208, 48))",
                  UiStyle="(look: Note)", UiText=words(label, 20))


heading(row("Action"), "Keyboard, mouse", "Gamepad")
for label, part in (("Forward", "up"), ("Back", "down"), ("Left", "left"), ("Right", "right")):
    row(label, f"Move/{KEYS}/{part}", f"Move/{PAD}" if part == "up" else "")
for action in ("Jump", "Attack", "Sprint", "Pause"):
    row(action, f"{action}/{KEYS}", f"{action}/{PAD}")
line = row("Looking around")
scene.add("Sensitivity", line, "ui slider", UiElement="(anchor: Right, size: (424, 22))", UiBar="(value: 0.44, slider: true)")
line = row("Play with")
scene.add("Scheme", line, "ui stepper", UiElement="(anchor: Right, size: (424, 48))",
          UiChoice=f'(options: ["The one used last", {text(KEYS)}, {text(PAD)}, "Touch"], chosen: 0)')
scene.add("Message", window, UiElement="(anchor: Bottom, position: (0, -92), size: (-56, 30), fill: (1, 0))",
          UiStyle="(look: Note)", UiText=words("Choose a key to change it.", 20, "Left"))
foot = scene.add("Foot", window, UiElement="(anchor: Bottom, position: (0, -20), size: (-56, 56), fill: (1, 0))")
button("Reset", foot, "Outlined", "Reset all keys", "arrow-counter-clockwise", size="(250, 54), anchor: Left")
button("Done", foot, "Primary", "Done", "check", size="(180, 54), anchor: Right", UiOpen="(closes: true)")

scene.write(GAME / "scenes/main.scene.ron", """
        sky: (0.0134, 0.1473, 0.7484, 1),
        horizon: (0.5071, 0.7484, 0.9331, 1),
        skybox: (clouds: 0.46),
        ambient: 0.8,
        fog_density: 0.004,
        shadow_distance: 40,
        shadow_softness: 1.5,
        ambient_occlusion: 0.7,
        look: (contrast: 1.08, saturation: 1.12, temperature: 0.08, bloom: 0.3, bloom_threshold: 0.8, vignette: 0.15),
    """)
(GAME / "project.ron").write_text("""(
    name: "Crate crash",
    main_scene: "scenes/main.scene.ron",
    input: "game.input.ron",
    platforms: [Desktop, Web, Mobile],
)
""", encoding="utf-8", newline="\n")
(GAME / "game.input.ron").write_text(USUAL.read_text(encoding="utf-8"), encoding="utf-8", newline="\n")
