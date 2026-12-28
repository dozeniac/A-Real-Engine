//! An island with a lake, a meadow and snowy hills to walk through. Open
//! `games/landscape` in the editor to change it. Its ground, snow and scene are written
//! by the example `landscape_files`.
//!
//! `--tour <folder> <size> <fingers>` saves pictures of the game and its menu, such as
//! `--tour shots 390x844 fingers`.

use real_demos::{landscape, launch};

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
            return landscape::tour(folder, size.unwrap_or((1280, 720)), fingers);
        }
    }
    launch(
        "A Real Engine: landscape",
        landscape::game,
        landscape::bot,
        &landscape::PICTURES,
    );
}
