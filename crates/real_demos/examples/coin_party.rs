//! A game over the network: one player hosts, the others join with a code and
//! collect coins with them. Open `games/coin_party` in the editor to change it.
//!
//! `--tour <folder> [size]` lets two players meet in one program and saves pictures of both.
//! `--host <folder>` waits for a guest from elsewhere.

use real_demos::{coin_party, launch};

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let arguments: Vec<String> = std::env::args().collect();
        let part = arguments.get(1).map(String::as_str);
        if part == Some("--host") {
            let folder = arguments.get(2).map_or("shots", String::as_str);
            return coin_party::tour::host(folder, (1280, 720));
        }
        if part == Some("--tour") {
            let size = arguments.get(3).and_then(|size| size.split_once('x'));
            let size = size.and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)));
            let folder = arguments.get(2).map_or("shots", String::as_str);
            return coin_party::tour::pictures(folder, size.unwrap_or((1280, 720)));
        }
    }
    launch(
        "A Real Engine: coin party",
        coin_party::game,
        |_, _| {},
        &[(0.5, "menu")],
    );
}
