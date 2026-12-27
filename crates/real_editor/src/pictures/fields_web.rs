//! A small game that shows in a browser whether fields for objects and events
//! work in every language. Each script writes into the line it was given, and
//! its event calls the script of the next language.

use std::fmt::Write;
use std::path::Path;

use super::nodes::Done;
use super::Robot;
use crate::export::Target;
use crate::templates::{Game, Kind, Platform, Recipe};

const LUA: &str = "local Lua = { line = object(), usual = object(\"Usual\"), rung = event() }
function Lua:start()
	self.usual.text = \"found by its name\"
	self.rung:fire(\"Lua\")
end
function Lua:heard(who) self.line.text = \"Lua heard \" .. who end
return Lua
";

const JAVASCRIPT: &str = "export default class Js extends Script {
	line = object();
	rung = event();
	start() { this.rung.fire(\"JavaScript\"); }
	heard(who) { this.line.text = \"JavaScript heard \" + who; }
}
";

const TYPESCRIPT: &str = "export default class Ts extends Script {
	line: Entity | null = object();
	rung: ScriptEvent = event();
	start(): void { this.rung.fire(\"TypeScript\"); }
	heard(who: string): void { this.line!.text = \"TypeScript heard \" + who; }
}
";

const CSHARP: &str = "public class Cs : Script
{
	public Entity line;
	public Event rung;
	public override void Start() => rung.Fire(\"C#\");
	public void Heard(string who) => line.Text = \"C# heard \" + who;
}
";

const NODES: &str = r#"(
    variables: [
        (name: "line", kind: Object, shown: true),
        (name: "rung", kind: Event, shown: true),
    ],
    functions: [(name: "heard", takes: [("who", Text)])],
    nodes: {
        1: (kind: "on start", next: {"then": 2}),
        2: (kind: "fire", of: "rung", at: (300.0, 0.0), with: {"value": Text("Nodes")}),
        3: (kind: "function", of: "heard", at: (0.0, 200.0), next: {"then": 4}),
        4: (kind: "set object.text", at: (300.0, 200.0), with: {"object": From(5, "value"), "value": From(3, "who")}),
        5: (kind: "get", of: "line", at: (0.0, 330.0)),
    },
)"#;

const SCRIPTS: [(&str, &str, &str); 5] = [
    ("Lua", "scripts/lua.lua", LUA),
    ("JavaScript", "scripts/js.js", JAVASCRIPT),
    ("TypeScript", "scripts/ts.ts", TYPESCRIPT),
    ("C#", "scripts/Cs.cs", CSHARP),
    ("Nodes", "scripts/nodes.nodes.ron", NODES),
];

fn label(name: &str, x: f32, y: f32) -> String {
    format!(
        "(name: {name:?}, components: {{ \"UiElement\": (anchor: TopLeft, \
         position: ({x:.1}, {y:.1}), size: (420.0, 40.0)), \"UiText\": (text: \"nothing\") }}),"
    )
}

fn scene() -> String {
    let mut text = String::from("(version: 1, entities: [\n");
    for (index, (name, file, _)) in SCRIPTS.iter().enumerate() {
        let y = 40.0 + index as f32 * 56.0;
        text += &label(&format!("{name} line"), 30.0, y);
        text += &label(&format!("{name} called"), 470.0, y);
        let next = SCRIPTS[(index + 1) % SCRIPTS.len()].0;
        let _ = writeln!(
            text,
            "(name: {name:?}, components: {{ \"Transform\": (), \"Scripts\": [(file: {file:?}, values: {{\
             \"line\": Object(\"{name} line\"), \"rung\": Event([\
             (object: {next:?}, function: \"heard\"),\
             (object: \"{name} called\", function: \"object.text\", value: Some(Text(\"called by {name}\")))])}})] }}),"
        );
    }
    text += &label("Usual", 470.0, 330.0);
    let calls = SCRIPTS.map(|(name, ..)| {
        format!("(object: {name:?}, function: \"heard\", value: Some(Text(\"the button\")))")
    });
    let _ = writeln!(
        text,
        "(name: \"Button\", components: {{ \"UiElement\": (anchor: TopLeft, position: (30.0, 340.0), \
         size: (240.0, 64.0)), \"UiPanel\": (color: (0.03, 0.16, 0.5, 1.0)), \"UiText\": (text: \"Tell all\"), \
         \"UiButton\": (), \"Events\": {{\"on_click\": [{}]}} }}),\n])",
        calls.join(", ")
    );
    text
}

pub fn export(robot: &mut Robot, folder: &Path) -> Done {
    let project = folder.join(format!("project-{}-fields-web", std::process::id()));
    let mut recipe = Recipe::new("Fields", Kind::ThreeD, Game::Empty);
    recipe.platforms = vec![Platform::Desktop, Platform::Web, Platform::Mobile];
    robot.editor.create(&project, &recipe);
    robot.wait(3);
    std::fs::create_dir_all(project.join("scripts")).map_err(|error| error.to_string())?;
    for (_, file, text) in SCRIPTS {
        std::fs::write(project.join(file), text).map_err(|error| error.to_string())?;
    }
    robot.workspace().refresh();
    let objects = real_scene::Scene::from_ron(&format!("#![enable(implicit_some)]\n{}", scene()))
        .map_err(|problem| problem.to_string())?;
    robot.workspace().document.insert(&objects, None);
    robot.wait(5);
    if !robot.workspace().save() {
        return Err("the scene could not be saved".into());
    }
    robot.workspace().start();
    robot.wait(120);
    robot.save_picture(&folder.join("in-the-editor.png"))?;
    robot.workspace().stop();
    let place = folder.join("web");
    std::fs::create_dir_all(&place).map_err(|error| error.to_string())?;
    let made = robot.workspace().export_to(Target::Web, &place)?;
    println!("{}: {}", made.program().display(), made.summary());
    Ok(())
}
