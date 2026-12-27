//! Pictures of the game and its menus at any size, with a mouse or with fingers.

use real_engine::input::TouchPhase;
use real_engine::prelude::*;

use super::game;
use crate::tour::Tour;
use crate::Camera;

pub fn pictures(folder: &str, size: (u32, u32), fingers: bool) {
    real_engine::show_log();
    let mut app = App::new();
    app.insert_resource(real_audio::Audio::silent());
    game(&mut app);
    let camera = Camera::new(folder, size);
    camera.prepare(&mut app);
    app.world.resource_mut::<Input>().touch_device = fingers;
    let mut tour = Tour { app, camera };
    tour.wait(1.0);
    if fingers {
        // One finger walks while another one hits.
        let stick = tour.find("Touch move") + Vec2::new(10.0, -40.0);
        let hit = tour.find("Touch attack");
        for (finger, at) in [(1, stick), (2, hit)] {
            let mut input = tour.app.world.resource_mut::<Input>();
            input.set_touch(finger, TouchPhase::Started, at);
            tour.wait(0.3);
        }
        tour.save("playing");
        let mut input = tour.app.world.resource_mut::<Input>();
        input.release_all();
    }
    tour.save("game");
    for window in ["Menu", "Controls"] {
        let mut names = tour.app.world.query::<(&Name, &mut real_ui::UiElement)>();
        for (name, mut element) in names.iter_mut(&mut tour.app.world) {
            match name.as_str() {
                "Menu" | "Controls" => element.visible = name.as_str() == window,
                _ => {}
            }
        }
        tour.wait(0.5);
        tour.save(&window.to_lowercase());
    }
}
