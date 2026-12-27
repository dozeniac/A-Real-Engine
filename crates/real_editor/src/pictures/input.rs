//! The tab Input in all its states and sizes, used with mouse and keys.

use std::path::Path;

use real_engine::input::{Input, KeyCode};

use super::nodes::Done;
use super::{Robot, PANEL_SIZES};
use crate::templates::{Game, Kind, Recipe};
use crate::workspace::Tab;

fn click(robot: &mut Robot, spot: &str) -> Done {
    let at = robot.spot(spot)?;
    robot.click(at);
    robot.wait(4);
    Ok(())
}

fn click_words(robot: &mut Robot, words: &str) -> Done {
    let at = robot.words(words)?;
    robot.click(at);
    robot.wait(4);
    Ok(())
}

fn game_key(robot: &mut Robot, key: KeyCode, down: bool) -> Done {
    let play = robot
        .workspace()
        .play
        .as_mut()
        .ok_or("the game does not run")?;
    play.live
        .app
        .world
        .resource_mut::<Input>()
        .set_key(key, down);
    Ok(())
}

pub fn tour(robot: &mut Robot, folder: &Path) -> Done {
    let project = folder.join(format!("project-{}-input", std::process::id()));
    robot.editor.create(
        &project,
        &Recipe::new("Input", Kind::ThreeD, Game::Platformer),
    );
    robot.wait(5);
    robot.size = (1600, 900);
    robot.workspace().show = Some(Tab::Input);
    robot.wait(10);
    let name = |what: &str| folder.join(format!("{what}.png"));
    robot.save_picture(&name("01-first"))?;

    // A key is added by pressing it.
    click(robot, "action Jump")?;
    robot.save_picture(&name("02-action"))?;
    click(robot, "add Jump")?;
    // Menus fade in.
    robot.wait(20);
    robot.save_picture(&name("03-add"))?;
    click_words(robot, "Press a key or button…")?;
    robot.wait(20);
    robot.save_picture(&name("04-press"))?;
    let input = robot
        .workspace()
        .input
        .listening()
        .ok_or("nobody listens")?;
    input.set_key(KeyCode::KeyC, true);
    robot.wait(5);
    let config = robot.workspace().input.config().clone();
    let jump = &config.maps[0]
        .actions
        .iter()
        .find(|one| one.name == "Jump")
        .ok_or("no Jump")?;
    let last = jump.bindings.last().ok_or("no keys")?;
    if last.control != "keyboard/c" || last.groups != ["Keyboard and mouse"] {
        return Err(format!("the key is {last:?}"));
    }
    let file = std::fs::read_to_string(project.join(&robot.workspace().project.settings.input));
    if !file
        .map_err(|error| error.to_string())?
        .contains("keyboard/c")
    {
        return Err("the file was not written".into());
    }
    // The same key also dives.
    robot.save_picture(&name("05-twice"))?;
    click_words(robot, "Keys used twice")?;
    robot.wait(20);
    robot.save_picture(&name("06-conflict"))?;
    robot.point(egui::pos2(5.0, 5.0));
    robot.click(egui::pos2(700.0, 8.0));
    robot.wait(5);

    click(robot, "binding Move W A S D")?;
    robot.save_picture(&name("07-directions"))?;
    click_words(robot, "W")?;
    robot.wait(20);
    robot.save_picture(&name("07-list"))?;
    robot.click(egui::pos2(700.0, 8.0));
    robot.wait(5);
    click(robot, "binding Look Right stick")?;
    robot.save_picture(&name("08-steps"))?;
    click(robot, "scheme Gamepad")?;
    robot.save_picture(&name("09-scheme"))?;
    click(robot, "map Interface")?;
    robot.wait(5);
    robot.save_picture(&name("10-map"))?;
    click(robot, "new action")?;
    robot.save_picture(&name("11-new-action"))?;

    // Watching, first without a game.
    click(robot, "input Watch")?;
    robot.save_picture(&name("12-watch-empty"))?;
    click_words(robot, "Play here")?;
    robot.wait(30);
    game_key(robot, KeyCode::KeyW, true)?;
    robot.wait(4);
    game_key(robot, KeyCode::Space, true)?;
    robot.wait(12);
    robot.save_picture(&name("13-watch"))?;
    click_words(robot, "Move")?;
    robot.wait(4);
    robot.save_picture(&name("14-watch-keys"))?;
    click(robot, "input Controls")?;
    robot.save_picture(&name("15-lit"))?;
    robot.workspace().stop();
    robot.wait(3);
    robot.workspace().input.go_to("Player/Jump");
    for (label, size) in [
        ("narrow", PANEL_SIZES[0]),
        ("small", PANEL_SIZES[1]),
        ("large", PANEL_SIZES[PANEL_SIZES.len() - 1]),
    ] {
        robot.size = size;
        robot.workspace().show = Some(Tab::Input);
        robot.wait(10);
        robot.save_picture(&name(&format!("16-{label}")))?;
    }
    // One step back takes the new action away again.
    if !robot.workspace().step_input(false) {
        return Err("nothing to undo".into());
    }
    Ok(())
}
