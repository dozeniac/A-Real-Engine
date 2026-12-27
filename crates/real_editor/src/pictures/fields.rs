//! What scripts offer in the inspector: values with tooltips, other objects and
//! events, set with the mouse only, and played.

use std::path::Path;

use real_engine::prelude::{Transform, Vec3};
use real_scene::RawValue;

use super::nodes::Done;
use super::{Robot, PANEL_SIZES};
use crate::document::Node;
use crate::templates::{Game, Kind, Recipe};
use crate::workspace::Tab;

const BELL: &str = "local Bell = {
	speed = 2, -- How fast it swings, in turns per second.
	-- Who has to be near to hear it.
	guest = object(),
	label = \"Ding\",
	-- When somebody rings the bell.
	rung = event(),
}

function Bell:ring()
	print(self.label, self.guest and self.guest.name or 'nobody')
	self.rung:fire()
end

return Bell
";

const LAMP: &str = "local Lamp = { bright = true }

function Lamp:rise(height)
	self.entity.position = self.entity.position + vec(0, height or 1, 0)
end

function Lamp:go_out() end

return Lamp
";

const DOOR: &str = r#"(
    variables: [
        (name: "key", kind: Object, shown: true, about: "What opens it"),
        (name: "opened", kind: Event, shown: true, about: "When it is open"),
    ],
    nodes: {
        1: (kind: "on touch", at: (0.0, 0.0), next: {"then": 2}),
        2: (kind: "fire", of: "opened", at: (320.0, 0.0), with: {"value": From(1, "other")}),
    },
)"#;

fn node(name: &str, x: f32, script: &str) -> Node {
    let mut node = Node {
        name: name.into(),
        ..Node::default()
    };
    node.set_transform(&Transform::from_translation(Vec3::new(x, 1.0, 0.0)));
    for (name, text) in [
        ("MeshRenderer", "()".to_string()),
        ("Scripts", format!("[(file:\"scripts/{script}.lua\")]")),
    ] {
        let text = RawValue::from_boxed_ron(text.into()).expect("it is written well");
        node.components.insert(name.into(), text);
    }
    node
}

/// Opens a menu and looks for something in it.
fn choose(robot: &mut Robot, slot: &str, search: &str, row: &str) -> Done {
    let at = robot.spot(slot)?;
    robot.click(at);
    robot.wait(8);
    robot.write_text(search);
    robot.wait(3);
    let at = robot.spot(row)?;
    robot.click(at);
    robot.wait(3);
    Ok(())
}

/// Variables of nodes that hold an object and an event.
fn nodes_tab(robot: &mut Robot, folder: &Path) -> Done {
    let owner = robot.workspace().document.add(Node {
        name: "Door".into(),
        ..Node::default()
    });
    let language = crate::scripts::ScriptLanguage::Nodes;
    let file = robot.workspace().new_script("door", Some(owner), language);
    let file = file.ok_or("no script")?;
    robot.wait(3);
    let project = robot.workspace().project.path(&file);
    std::fs::write(project, DOOR).map_err(|error| error.to_string())?;
    robot.workspace().refresh();
    robot.wait(120);
    robot.workspace().show = Some(Tab::Nodes);
    robot.wait(20);
    let variable = robot.spot("variable opened")?;
    robot.click(variable);
    robot.wait(20);
    robot.save_picture(&folder.join("15-nodes.png"))
}

pub fn tour(robot: &mut Robot, folder: &Path) -> Done {
    let project = folder.join(format!("project-{}-fields", std::process::id()));
    let recipe = Recipe::new("Fields", Kind::ThreeD, Game::Empty);
    robot.editor.create(&project, &recipe);
    robot.wait(3);
    let scripts = project.join("scripts");
    std::fs::create_dir_all(&scripts).map_err(|error| error.to_string())?;
    for (name, text) in [("bell", BELL), ("lamp", LAMP)] {
        let file = scripts.join(format!("{name}.lua"));
        std::fs::write(file, text).map_err(|error| error.to_string())?;
    }
    robot.workspace().refresh();
    let bell = robot.workspace().document.add(node("Bell", -1.5, "bell"));
    let lamp = robot.workspace().document.add(node("Lamp", 1.5, "lamp"));
    robot.workspace().select(bell, false);
    robot.workspace().show = Some(Tab::Scene);
    robot.wait(10);
    let name = |what: &str| folder.join(format!("{what}.png"));
    robot.save_picture(&name("01-fields"))?;

    let label = robot.spot("field guest")?;
    robot.point(label);
    robot.wait(60);
    robot.save_picture(&name("02-tooltip"))?;

    // An object from the list of objects is dragged into the field.
    let (row, slot) = (robot.spot("row Lamp")?, robot.spot("object guest")?);
    robot.point(row);
    robot.button(true);
    for step in 1..=8 {
        robot.point(row + (slot - row) * (step as f32 / 8.0));
    }
    robot.save_picture(&name("03-drag"))?;
    robot.button(false);
    robot.wait(3);
    if robot.workspace().selection != [bell] {
        return Err("dragging an object must not select it".into());
    }
    robot.click(slot);
    robot.wait(20);
    robot.save_picture(&name("04-objects"))?;
    robot.press(egui::Key::Escape, egui::Modifiers::NONE);
    robot.wait(3);

    let add = robot.spot("add to rung")?;
    robot.click(add);
    robot.wait(3);
    robot.save_picture(&name("05-new-call"))?;
    choose(robot, "object rung 0", "la", "choose Lamp")?;
    let at = robot.spot("function rung 0")?;
    robot.click(at);
    robot.wait(20);
    robot.save_picture(&name("06-functions"))?;
    let rise = robot.spot("call rise")?;
    robot.click(rise);
    robot.wait(3);
    let kind = robot.spot("value kind rung 0")?;
    robot.click(kind);
    robot.wait(20);
    robot.save_picture(&name("07-values"))?;
    let number = robot.words("Number")?;
    robot.click(number);
    robot.wait(3);
    let add = robot.spot("add to rung")?;
    robot.click(add);
    robot.wait(3);
    choose(robot, "object rung 1", "lamp", "choose Lamp")?;
    choose(robot, "function rung 1", "scale", "call object.scale")?;
    robot.wait(20);
    robot.save_picture(&name("08-event"))?;

    nodes_tab(robot, folder)?;
    robot.workspace().show = Some(Tab::Scene);
    robot.workspace().select(bell, false);
    robot.wait(5);

    // The same without a script, for being touched.
    let events = RawValue::from_boxed_ron("{}".into()).expect("it is written well");
    robot.workspace().document.edit(lamp, |node| {
        node.components.insert("Events".into(), events);
    });
    robot.workspace().select(lamp, false);
    robot.wait(10);
    robot.save_picture(&name("09-no-events"))?;
    let at = robot.spot("add event")?;
    robot.click(at);
    robot.wait(20);
    robot.save_picture(&name("10-events"))?;
    let at = robot.spot("event on_touch")?;
    robot.click(at);
    robot.wait(3);
    choose(robot, "object on_touch 0", "bell", "choose Bell")?;
    choose(robot, "function on_touch 0", "ring", "call ring")?;
    robot.wait(20);
    robot.save_picture(&name("11-touch"))?;

    // A new name is a new name everywhere, and what is gone is seen.
    robot
        .workspace()
        .document
        .edit(lamp, |node| node.name = "Street lamp".into());
    robot.workspace().commit();
    robot.workspace().select(bell, false);
    for &(width, height) in &PANEL_SIZES {
        robot.size = (width, height);
        robot.wait(20);
        robot.save_picture(&name(&format!("12-renamed-{width}")))?;
    }
    robot.size = super::SIZE;
    robot.wait(5);

    // Ringing it lifts the lamp by one, and makes it as large as before.
    robot.workspace().start();
    robot.wait(5);
    let live = robot.workspace().shown();
    let (from, to) = (live.entity(bell), live.entity(lamp));
    let (from, to) = (from.ok_or("no bell")?, to.ok_or("no lamp")?);
    let world = &mut live.app.world;
    let mut events = world.resource_mut::<real_script::ScriptEvents>();
    events.0.push(real_script::ScriptEvent {
        target: to,
        name: "on_touch",
        arguments: vec![from.into()],
    });
    robot.wait(5);
    let world = &robot.workspace().shown().app.world;
    let height = world.get::<Transform>(to).ok_or("no lamp")?.translation.y;
    robot.save_picture(&name("13-played"))?;
    if (height - 2.0).abs() > 0.01 {
        return Err(format!("the lamp is at {height} and not at 2"));
    }
    robot.workspace().stop();
    robot.workspace().document.remove(&[lamp]);
    robot.workspace().select(bell, false);
    robot.wait(20);
    robot.save_picture(&name("14-missing"))?;
    Ok(())
}
