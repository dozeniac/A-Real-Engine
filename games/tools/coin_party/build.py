"""Writes the scene, the prefabs and the project of games/coin_party, which shows a game over
the network: one player hosts, the others join with a code.

    python games/tools/coin_party/build.py

The scripts are written by hand. The actions come from the engine's usual ones."""
import math
from pathlib import Path

ROOT = Path(__file__).parents[3]
GAME = ROOT / "games/coin_party"
USUAL = ROOT / "crates/real_input/src/usual.input.ron"
ISLAND = 16.0  # meters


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
           Presence="(radius: 0.9)", Footsteps="()", Networked="()", Scripts=script("player"))
player.add("Figure", 0, Transform="(translation: (0, -0.9, 0))", Figure="(height: 1.8, hat: Cap)",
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

coin = File()
coin.add("Coin", Transform="()", Collider="(shape: Sphere(radius: 0.5), sensor: true)", RigidBody="(kind: Fixed)",
        Networked="(moved_by: Nobody)", Scripts=script("coin"))
coin.add("Shape", 0, Transform="(translation: (0, -0.3, 0))", Prop="(kind: Coin, size: (0.6, 0.6, 0.2), solid: false)")
coin.write(GAME / "prefabs/coin.prefab.ron")

# ------------------------------------------------------------------- world

scene = File()
scene.add("Sun", Transform="(rotation: (-0.29317, 0.48398, 0.17615, 0.80547))",
          DirectionalLight="(color: (1, 0.95, 0.86), intensity: 3)")
scene.add("Camera", Transform="(translation: (0, 6, 9))", Camera="()", Scripts=script("camera"))
scene.add("Game", Transform="()", Networked="(moved_by: Nobody)", Scripts=script("game"))
island = scene.add("Island", Transform=at(0, -1.5, 0), Collider=f"(shape: Box(size: ({ISLAND}, 3, {ISLAND})))",
                   RigidBody="(kind: Fixed)")
scene.add("Ground", island, Transform="(translation: (0, -1.5, 0))",
          Prop=f"(kind: Block, size: ({ISLAND}, 3, {ISLAND}), body: Bricks, top: Grass, thick: 0.35, tufts: 0.5, moss: 0.5, solid: false)")
scene.add("Sea", Transform="(translation: (0, -4, 0), scale: (260, 1, 260))",
          MeshRenderer='(mesh: "water plane", material: "water")')
for number, (x, z, turn) in enumerate([(-4, -3, 10), (0, -5, 35), (4, -2, -15), (-5, 3, 60), (5, 4, 25)]):
    crate = scene.add("Crate", Transform=at(x, 0.55, z, turn), RigidBody="()", Networked="(moved_by: Host)",
                      Collider="(shape: Box(size: (1, 1, 1)))")
    scene.add("Shape", crate, Transform="(translation: (0, -0.5, 0))", Prop="(kind: Crate, size: (1, 1, 1), solid: false)")
for x, z, size, kind in [(-14, -22, 6, "Leafy"), (17, -26, 8, "Fir"), (3, -34, 9, "Leafy"), (-25, 6, 7, "Fir"), (25, 4, 7, "Leafy")]:
    isle = scene.add("Far island", Transform=at(x, -2.6, z, x * 7))
    scene.add("Ground", isle, Transform="(translation: (0, -3, 0))",
              Prop=f"(kind: Block, size: ({size}, 3, {size}), body: Bricks, top: Grass, thick: 0.35, tufts: 0.5, moss: 0.5, solid: false)")
    scene.add("Tree", isle, Transform="()", Plant=f"(kind: {kind})")

# --------------------------------------------------------------- interface


def words(value, size=24, align="Center", more=""):
    return f"(text: {text(value)}, size: {size}, align: {align}{more})"


OUTLINED = ", color: (1, 1, 1, 1), outline: 2"
hud = scene.add("Interface", UiElement="(fill: (1, 1))", Scripts=script("menu"))
scene.add("Points", hud, UiElement="(anchor: TopLeft, position: (28, 22), visible: false)", UiText=words("", 26, "TopLeft", OUTLINED))
scene.add("Status", hud, UiElement="(anchor: TopRight, position: (-28, 22), visible: false)", UiText=words("", 26, "TopRight", OUTLINED))


def finger(name, anchor, place, size, icon, **more):
    return scene.add(f"Touch {name}", hud, UiElement=f"(anchor: {anchor}, position: {place}, size: ({size}, {size}), visible: false)",
                     UiPanel=f"(color: (0.02, 0.04, 0.08, 0.45), corner: {size / 2})", UiButton="(keyboard: false)",
                     TouchControl=f"(control: {text(name)}, only_with_fingers: true{more.get('stick', '')})",
                     **({"UiIcon": f"(name: {text(icon)}, size: {size * 0.45})"} if icon else {}))


stick = finger("move", "BottomLeft", "(34, -34)", 170, "", stick=", stick: true")
scene.add("Knob", stick, UiElement="(anchor: Center, size: (70, 70))", UiPanel="(color: (1, 1, 1, 0.75), corner: 35)")
finger("jump", "BottomRight", "(-34, -34)", 104, "arrow-fat-up")
finger("attack", "BottomRight", "(-156, -34)", 104, "hand-fist")
finger("pause", "Top", "(0, 20)", 60, "pause")


def button(name, parent, kind, label, icon="", size="(260, 56)", **more):
    return scene.add(name, parent, "ui button", UiElement=f"(size: {size})", UiStyle=f"(look: {kind})", UiText=words(label, 24),
                     **({"UiIcon": f"(name: {text(icon)}, size: 28)"} if icon else {}), **more)


WIDE = "(320, 58)"
menu = scene.add("Menu", hud, UiElement="(anchor: Center, size: (420, 0), padding: (40, 32), order: 10)",
                 UiStyle="(look: Panel)", UiWindow="()", UiList="(gap: 14, align: Center)")
scene.add("Title", menu, UiElement="()", UiStyle="(look: Title)", UiText=words("Coin party", 44))
scene.add("Name", menu, "ui text field", UiElement=f"(size: {WIDE}, padding: (18, 0))", UiField='(hint: "Your name", longest: 14)')
button("Host", menu, "Primary", "Host a game", "users-three", WIDE)
scene.add("Code", menu, "ui text field", UiElement=f"(size: {WIDE}, padding: (18, 0))", UiField='(hint: "Code or address", longest: 40)')
button("Join", menu, "Secondary", "Join", "sign-in", WIDE)
button("Alone", menu, "Outlined", "Play alone", "user", WIDE)
scene.add("Problem", menu, UiElement="(size: (330, 0))", UiStyle="(look: Note)", UiText=words("", 20))

pause = scene.add("Pause", hud, UiElement="(anchor: Center, size: (380, 0), padding: (40, 34), order: 11, visible: false)",
                  UiStyle="(look: Panel)", UiWindow="()", UiFade="()", UiList="(gap: 14, align: Center)")
scene.add("Title", pause, UiElement="()", UiStyle="(look: Title)", UiText=words("The game goes on", 34))
scene.add("Address", pause, UiElement="(size: (300, 0), visible: false)", UiStyle="(look: Note)", UiText=words("", 20))
button("Continue", pause, "Primary", "Continue", "play")
button("Leave", pause, "Secondary", "Leave", "sign-out")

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
    name: "Coin party",
    main_scene: "scenes/main.scene.ron",
    input: "game.input.ron",
    platforms: [Desktop, Web, Mobile],
)
""", encoding="utf-8", newline="\n")
(GAME / "game.input.ron").write_text(USUAL.read_text(encoding="utf-8"), encoding="utf-8", newline="\n")
