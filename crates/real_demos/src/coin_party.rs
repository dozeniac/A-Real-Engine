//! The project in `games/coin_party`: a game over the network, where friends push crates
//! and collect coins on an island. One hosts, the others join with a code. Its files are
//! built into the program, so it also runs in a browser. The scene is written by
//! `games/tools/coin_party/build.py`.

#[cfg(not(target_arch = "wasm32"))]
pub mod tour;

use real_engine::prelude::*;

macro_rules! project {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../../../games/coin_party/", $name)).as_slice())),*]
    };
}

const FILES: &[(&str, &[u8])] = project![
    "project.ron",
    "game.input.ron",
    "scenes/main.scene.ron",
    "prefabs/coin.prefab.ron",
    "prefabs/player.prefab.ron",
    "scripts/camera.lua",
    "scripts/game.lua",
    "scripts/coin.lua",
    "scripts/menu.lua",
    "scripts/player.lua",
];

pub fn game(app: &mut App) {
    let files = FILES
        .iter()
        .map(|(name, bytes)| (name.to_string(), bytes.to_vec()));
    real_runtime::add_files(app, files.collect()).expect("the project is complete");
}
