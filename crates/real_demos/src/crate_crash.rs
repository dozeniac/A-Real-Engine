//! The project in `games/crate_crash`: one or two players push crates off an island. It
//! shows input actions, and keys that players change in a menu while they play. Its files
//! are built into the program, so it also runs in a browser. The scene is written by
//! `games/tools/crate_crash/build.py`.

#[cfg(not(target_arch = "wasm32"))]
pub mod tour;

use real_engine::input::{GamepadAxis, GamepadButton, KeyCode};
use real_engine::prelude::*;

use crate::STEP;

macro_rules! project {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../../../games/crate_crash/", $name)).as_slice())),*]
    };
}

const FILES: &[(&str, &[u8])] = project![
    "project.ron",
    "game.input.ron",
    "scenes/main.scene.ron",
    "prefabs/player.prefab.ron",
    "scripts/camera.lua",
    "scripts/crate.lua",
    "scripts/game.lua",
    "scripts/player.lua",
    "scripts/rebind.lua",
];

pub fn game(app: &mut App) {
    let files = FILES
        .iter()
        .map(|(name, bytes)| (name.to_string(), bytes.to_vec()));
    real_runtime::add_files(app, files.collect()).expect("the project is complete");
}

/// Which keys the bot holds, and from when to when.
const KEYS: [(KeyCode, f32, f32); 8] = [
    (KeyCode::KeyW, 0.5, 2.3),
    (KeyCode::Space, 1.0, 1.1),
    (KeyCode::KeyW, 3.4, 4.2),
    (KeyCode::Escape, 7.0, 7.1),
    (KeyCode::ArrowDown, 7.4, 7.45),
    (KeyCode::ArrowDown, 7.55, 7.6),
    (KeyCode::Enter, 7.8, 7.9),
    (KeyCode::KeyJ, 10.0, 10.1),
];
/// The gamepad of the second player.
const PADS: [(GamepadButton, f32, f32); 3] = [
    (GamepadButton::South, 2.8, 2.9),
    (GamepadButton::South, 3.8, 3.9),
    (GamepadButton::RightTrigger2, 5.0, 5.1),
];
/// Its number.
const PAD: u32 = 1;
/// When it hits.
const HITS: [f32; 4] = [2.5, 3.0, 4.4, 5.0];

pub fn bot(world: &mut World, time: f32) {
    // The button with the key for jumping.
    let button = place_of(world, "Jump/Keyboard and mouse");
    let mut input = world.resource_mut::<Input>();
    let on = |from: f32, to: f32| (from..to).contains(&time);
    if on(0.2, 0.2 + STEP) {
        input.add_pad(PAD, "Gamepad");
    }
    for key in KEYS.map(|(key, ..)| key) {
        let held = KEYS.iter().any(|&(k, from, to)| k == key && on(from, to));
        input.set_key(key, held);
    }
    for button in PADS.map(|(button, ..)| button) {
        let held = PADS
            .iter()
            .any(|&(b, from, to)| b == button && on(from, to));
        input.set_pad_of(PAD, button, held);
    }
    input.set_pad_axis_of(PAD, GamepadAxis::LeftStickY, on(4.0, 4.4) as i32 as f32);
    let choose = on(9.0, 9.1);
    if let Some(at) = button.filter(|_| on(8.8, 9.2)) {
        input.cursor = at;
    }
    let hits = HITS.iter().any(|&from| on(from, from + 0.1));
    input.set_mouse(MouseButton::Left, hits || choose);
}

fn place_of(world: &mut World, name: &str) -> Option<Vec2> {
    let mut named = world.query::<(Entity, &Name)>();
    let found = named.iter(world).find(|(_, other)| other.as_str() == name);
    let entity = found?.0;
    Some(world.resource::<real_ui::UiState>().area(entity)?.center())
}

#[cfg(test)]
mod tests {
    use super::*;
    use real_input::Actions;

    #[test]
    fn a_second_player_joins_and_the_first_one_changes_a_key() {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        game(&mut app);
        let players = |app: &mut App| {
            let mut names = app.world.query::<&Name>();
            let names = names.iter(&app.world);
            names.filter(|name| name.as_str() == "Player").count()
        };
        for frame in 0..(11.0 / STEP) as u32 {
            bot(&mut app.world, frame as f32 * STEP);
            app.tick(STEP);
            if frame == 60 {
                assert_eq!(players(&mut app), 1);
            }
        }
        assert_eq!(players(&mut app), 2);
        let jump = app.world.resource::<Actions>().prompt(1, "Jump").unwrap();
        assert_eq!(jump, "J");
    }
}
