//! How long the input of one picture takes, with many more actions than a game has:
//! `cargo run --release -p real_input --example speed`.

use std::time::Instant;

use real_engine::prelude::*;
use real_input::{ActionConfig, Actions, BindingConfig, InputConfig, MapConfig};

const FRAMES: u32 = 20_000;

fn config(maps: usize, actions: usize) -> InputConfig {
    let keys = real_engine::names::KEYS;
    let action = |index: usize| ActionConfig {
        name: format!("Action {index}"),
        bindings: (0..3)
            .map(|binding| BindingConfig {
                control: format!("keyboard/{}", keys[(index * 3 + binding) % keys.len()]),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    let map = |index: usize| MapConfig {
        name: format!("Map {index}"),
        priority: index as i32,
        actions: (0..actions).map(action).collect(),
        ..Default::default()
    };
    InputConfig {
        maps: (0..maps).map(map).collect(),
        ..Default::default()
    }
}

fn main() {
    let cases = [
        ("a usual game", InputConfig::usual(), 1),
        ("1000 actions, 16 devices, 4 players", config(10, 100), 4),
    ];
    for (name, config, players) in cases {
        let start = Instant::now();
        let mut actions = Actions::new(config);
        println!(
            "{name}: made in {:.2} ms",
            start.elapsed().as_secs_f64() * 1e3
        );
        for _ in 1..players {
            actions.add_player();
        }
        let (mut input, window) = (Input::default(), WindowState::default());
        for pad in 1..=(players as u32 * 4 - 3) {
            input.add_pad(pad, "Pad");
        }
        let start = Instant::now();
        for frame in 0..FRAMES {
            input.set_key(KeyCode::KeyW, frame % 20 < 10);
            input.mouse_delta = Vec2::new((frame % 7) as f32, 1.0);
            actions.read(&mut input, &window);
            actions.update(1.0 / 60.0);
        }
        println!(
            "  {:.2} µs for a picture",
            start.elapsed().as_secs_f64() * 1e6 / f64::from(FRAMES)
        );
    }
}
