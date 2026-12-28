//! The project in `games/landscape`: an island with a lake, a meadow and snowy hills to
//! walk and swim through. Its files are built into the program, so it also runs in a
//! browser.

use real_engine::prelude::*;

macro_rules! project {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../../../games/landscape/", $name)).as_slice())),*]
    };
}

const FILES: &[(&str, &[u8])] = project![
    "project.ron",
    "materials/brass.material.ron",
    "materials/grass.material.ron",
    "materials/ground.material.ron",
    "materials/polished.material.ron",
    "materials/red_paint.material.ron",
    "materials/sand.material.ron",
    "materials/snow.material.ron",
    "materials/snowball.material.ron",
    "materials/stone.material.ron",
    "materials/water.material.ron",
    "materials/wood.material.ron",
    "models/snow.glb",
    "models/snow_low.glb",
    "prefabs/interface.prefab.ron",
    "scenes/main.scene.ron",
    "scripts/controls.lua",
    "scripts/first_person.lua",
    "scripts/float.lua",
    "scripts/interface.lua",
    "scripts/pause.lua",
    "scripts/route.lua",
    "scripts/touch.lua",
    "scripts/trail.lua",
    "scripts/walk.lua",
    "sounds/music.ogg",
    "terrain/island.terrain",
];

pub fn game(app: &mut App) {
    let files = FILES
        .iter()
        .map(|(name, bytes)| (name.to_string(), bytes.to_vec()));
    real_runtime::add_files(app, files.collect()).expect("the project is complete");
}

/// Seconds that the bot stays at each place.
const STAY: f32 = 3.0;

/// Where the bot goes: X and Z of the player, and the place it looks at.
const STOPS: [([f32; 2], [f32; 3]); 7] = [
    ([-7.4, 15.4], [-1.0, 0.0, 4.0]),
    ([-13.5, 15.4], [-13.5, 0.8, 9.8]),
    ([-14.6, 23.6], [-20.0, 1.2, 19.4]),
    ([-3.4, 14.0], [0.6, 0.0, 5.0]),
    ([-1.0, 9.6], [0.4, -0.4, 4.0]),
    ([8.6, 10.6], [14.0, 2.4, 5.0]),
    ([5.0, -5.0], [8.4, 3.0, -1.8]),
];

/// When to take a picture of each place, and its name.
pub const PICTURES: [(f32, &str); 7] = [
    (2.8, "1-start"),
    (5.8, "2-meadow"),
    (8.8, "3-mirror"),
    (11.8, "4-shore"),
    (14.8, "5-swimming"),
    (17.8, "6-snow"),
    (20.8, "7-ice"),
];

/// Looks at one place after the other.
pub fn bot(world: &mut World, time: f32) {
    let stop = ((time / STAY) as usize).min(STOPS.len() - 1);
    let ([x, z], look) = STOPS[stop];
    let begins = time - stop as f32 * STAY < 0.1;
    let mut players = world.query::<(&Name, &mut Transform)>();
    if begins && stop > 0 {
        let player = players
            .iter_mut(world)
            .find(|(name, _)| name.as_str() == "Player");
        if let Some((_, mut place)) = player {
            // It falls the rest of the way.
            place.translation = Vec3::new(x, 4.5, z);
        }
    }
    let mut cameras = world.query_filtered::<&GlobalTransform, With<Camera>>();
    let Some(eye) = cameras.iter(world).next() else {
        return;
    };
    let way = Vec3::from(look) - eye.translation();
    let seen = eye.0.inverse().transform_vector3(way).normalize_or_zero();
    let turn = Vec2::new(seen.x.atan2(-seen.z), seen.y.clamp(-1.0, 1.0).asin()) * 3.0;
    let mut input = world.resource_mut::<Input>();
    input.set_pad_axis(GamepadAxis::RightStickX, turn.x.clamp(-1.0, 1.0));
    input.set_pad_axis(GamepadAxis::RightStickY, turn.y.clamp(-1.0, 1.0));
}

/// Pictures of the game and its menu at any size, with a mouse or with fingers.
#[cfg(not(target_arch = "wasm32"))]
pub fn tour(folder: &str, size: (u32, u32), fingers: bool) {
    real_engine::show_log();
    let mut app = App::new();
    app.insert_resource(real_audio::Audio::silent());
    game(&mut app);
    let camera = crate::Camera::new(folder, size);
    camera.prepare(&mut app);
    app.world.resource_mut::<Input>().touch_device = fingers;
    let mut tour = crate::tour::Tour { app, camera };
    tour.wait(1.5);
    tour.save("game");
    if fingers {
        tour.press("Pause");
    } else {
        // The mouse turns the view, so a key opens the menu.
        for down in [true, false] {
            let mut input = tour.app.world.resource_mut::<Input>();
            input.set_key(KeyCode::KeyP, down);
            tour.wait(0.05);
        }
    }
    tour.wait(0.5);
    tour.save("menu");
    for button in ["Sky", "Style", "Quality"] {
        tour.press(button);
    }
    tour.wait(1.5);
    tour.save("menu changed");
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 1.0 / 60.0;

    fn place(app: &mut App, wanted: &str) -> Vec3 {
        let world = &mut app.world;
        let mut all = world.query::<(&Name, &GlobalTransform)>();
        let found = all.iter(world).find(|(name, _)| name.as_str() == wanted);
        found.expect("it is in the scene").1.translation()
    }

    #[test]
    fn the_player_walks_and_so_do_others() {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        game(&mut app);
        for _ in 0..60 {
            app.tick(STEP);
        }
        let start = place(&mut app, "Player");
        assert!(start.y > 1.0, "the ground holds: {start}");
        let walker = place(&mut app, "Walker in the snow");
        app.world
            .resource_mut::<Input>()
            .set_key(KeyCode::KeyW, true);
        for _ in 0..60 {
            app.tick(STEP);
        }
        assert!(place(&mut app, "Player").distance(start) > 3.0);
        assert!(place(&mut app, "Walker in the snow").distance(walker) > 0.5);
    }
}
