//! Pictures of what a game shows before its first scene:
//! `cargo run -p real_runtime --example made_with -- <picture folder> [project folder]`.

use std::path::Path;

use real_engine::prelude::*;
use real_engine::render::Renderer;

const STEP: f32 = 1.0 / 30.0;
const SIZES: [(u32, u32); 4] = [(1280, 720), (390, 844), (844, 390), (2560, 1080)];
/// When there is a picture, in seconds: it appears, stays, and goes away over
/// the first scene.
const TIMES: [f32; 4] = [0.2, 1.0, 2.15, 2.35];

fn main() {
    let mut words = std::env::args().skip(1);
    let folder = words.next().expect("no folder for the pictures");
    let project = words.next().unwrap_or("games/coin_rush".into());
    std::fs::create_dir_all(&folder).expect("could not make the folder");
    for (width, height) in SIZES {
        let mut app = real_runtime::made_with::play(Path::new(&project)).expect("a project");
        let mut renderer = pollster::block_on(Renderer::headless(false)).expect("no graphics");
        {
            let mut window = app.world.resource_mut::<WindowState>();
            (window.width, window.height) = (width, height);
        }
        let mut seconds = 0.0;
        for at in TIMES {
            while seconds < at {
                app.tick(STEP);
                seconds += STEP;
            }
            let picture = renderer.capture(&mut app.world, width, height);
            let picture = picture.expect("could not draw");
            let name = format!("{folder}/{width}x{height}-{at}.png");
            let picture = image::RgbaImage::from_raw(picture.width, picture.height, picture.rgba);
            picture
                .expect("complete")
                .save(name)
                .expect("could not save");
        }
    }
}
