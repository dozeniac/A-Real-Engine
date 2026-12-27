//! One or two players push crates off an island: walk, look around, jump, hit and sprint
//! with a keyboard, a gamepad or fingers. Escape opens the menu, where every key can be
//! changed. Open `games/crate_crash` in the editor to change it.
//!
//! `--tour <folder> <size> <fingers>` saves pictures of the game and its menus.

use real_demos::{crate_crash, launch};

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let arguments: Vec<String> = std::env::args().collect();
        let argument = |index: usize| arguments.get(index).map(String::as_str);
        if argument(1) == Some("--tour") {
            let size = argument(3).and_then(|size| size.split_once('x'));
            let size = size.and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)));
            let fingers = argument(4) == Some("fingers");
            let folder = argument(2).unwrap_or("shots");
            return crate_crash::tour::pictures(folder, size.unwrap_or((1280, 720)), fingers);
        }
    }
    launch(
        "A Real Engine: crate crash",
        crate_crash::game,
        crate_crash::bot,
        &[
            (0.4, "start"),
            (2.6, "hit"),
            (3.4, "two_players"),
            (6.5, "after"),
            (7.35, "paused"),
            (8.6, "controls"),
            (9.7, "waiting"),
            (10.6, "changed"),
        ],
    );
}
