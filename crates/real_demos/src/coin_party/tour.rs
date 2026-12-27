//! Two players in one program, who find each other through a real lobby and
//! connection. Pictures of both.

use std::time::{Duration, Instant};

use real_engine::prelude::*;

use super::game;
use crate::tour::Tour;
use crate::{Camera, STEP};

const PATIENCE: Duration = Duration::from_secs(20);
const PATIENCE_WITH_A_BROWSER: Duration = Duration::from_secs(90);

fn player(folder: &str, name: &str, size: (u32, u32)) -> Tour {
    let mut app = App::new();
    app.insert_resource(real_audio::Audio::silent());
    game(&mut app);
    app.insert_resource(real_script::Saves::default());
    app.world
        .resource_mut::<real_script::Saves>()
        .write("name", &name.into())
        .expect("it is kept in memory");
    let camera = Camera::new(folder, size);
    camera.prepare(&mut app);
    Tour { app, camera }
}

/// Time passes for both, as fast as outside.
fn together(players: &mut [Tour; 2], seconds: f32) {
    for _ in 0..(seconds / STEP) as u32 {
        let begin = Instant::now();
        players.iter_mut().for_each(|one| one.app.tick(STEP));
        std::thread::sleep(Duration::from_secs_f32(STEP).saturating_sub(begin.elapsed()));
    }
}

fn save(players: &mut [Tour; 2], name: &str) {
    for (player, side) in players.iter_mut().zip(["host", "guest"]) {
        player
            .camera
            .save(&mut player.app, &format!("{name}-{side}"));
    }
}

fn hold(player: &mut Tour, key: KeyCode, down: bool) {
    player.app.world.resource_mut::<Input>().set_key(key, down);
}

fn find(player: &mut Tour, name: &str) -> Vec<Entity> {
    let mut names = player.app.world.query::<(Entity, &Name)>();
    let names = names.iter(&player.app.world);
    let found = names.filter(|(_, other)| other.as_str() == name);
    found.map(|(entity, _)| entity).collect()
}

fn figures(player: &mut Tour) -> usize {
    find(player, "Player").len()
}

pub fn pictures(folder: &str, size: (u32, u32)) {
    real_engine::show_log();
    let mut players = ["Ada", "Ben"].map(|name| player(folder, name, size));
    together(&mut players, 0.5);
    save(&mut players, "1-menu");
    players[0].press("Host");
    together(&mut players, 1.0);
    // Without a code it is the newest game in the same network.
    players[1].press("Join");
    let begin = Instant::now();
    while players.iter_mut().any(|one| figures(one) < 2) {
        if begin.elapsed() > PATIENCE {
            save(&mut players, "failed");
            panic!("they do not find each other");
        }
        together(&mut players, 0.1);
    }
    println!("together after {:.1} s", begin.elapsed().as_secs_f32());
    together(&mut players, 1.0);
    save(&mut players, "2-joined");
    // A coin in the way of each, so that both take one.
    let host = &mut players[0];
    let (figures, coins) = (find(host, "Player"), find(host, "Coin"));
    for ((figure, coin), way) in figures.into_iter().zip(coins).zip([Vec3::NEG_Z, Vec3::X]) {
        let world = &mut host.app.world;
        let place = world
            .get::<Transform>(figure)
            .expect("it stands there")
            .translation;
        let mut coin = world.get_mut::<Transform>(coin).expect("it lies there");
        coin.translation = place + way * 1.6;
    }
    hold(&mut players[1], KeyCode::KeyW, true);
    together(&mut players, 0.6);
    hold(&mut players[0], KeyCode::KeyD, true);
    together(&mut players, 0.4);
    save(&mut players, "3-running");
    hold(&mut players[0], KeyCode::KeyD, false);
    together(&mut players, 0.3);
    for down in [true, false] {
        let mut input = players[1].app.world.resource_mut::<Input>();
        input.set_mouse(MouseButton::Left, down);
        together(&mut players, 0.15);
    }
    save(&mut players, "4-pushed");
    hold(&mut players[1], KeyCode::KeyW, false);
    hold(&mut players[1], KeyCode::KeyA, true);
    together(&mut players, 1.2);
    hold(&mut players[1], KeyCode::KeyA, false);
    hold(&mut players[1], KeyCode::KeyS, true);
    together(&mut players, 1.5);
    hold(&mut players[1], KeyCode::KeyS, false);
    save(&mut players, "5-later");
    hold(&mut players[1], KeyCode::Escape, true);
    together(&mut players, 0.1);
    hold(&mut players[1], KeyCode::Escape, false);
    together(&mut players, 0.5);
    save(&mut players, "6-paused");
    players[0]
        .app
        .world
        .resource_mut::<Input>()
        .set_key(KeyCode::Escape, true);
    together(&mut players, 0.4);
    players[0].press("Leave");
    together(&mut players, 1.0);
    save(&mut players, "7-host-left");
}

/// Hosts a game and waits for somebody, such as a browser: `node web/party.mjs`.
pub fn host(folder: &str, size: (u32, u32)) {
    real_engine::show_log();
    let mut host = player(folder, "Ada", size);
    host.wait(0.5);
    host.press("Host");
    let begin = Instant::now();
    let wait = |host: &mut Tour| {
        host.app.tick(STEP);
        std::thread::sleep(Duration::from_secs_f32(STEP));
    };
    while figures(&mut host) < 2 {
        assert!(begin.elapsed() < PATIENCE_WITH_A_BROWSER, "nobody joined");
        wait(&mut host);
    }
    println!("somebody joined");
    // They walk around, and leave.
    let came = Instant::now();
    let mut is_pictured = false;
    while figures(&mut host) > 1 && came.elapsed() < 2 * PATIENCE {
        wait(&mut host);
        if !is_pictured && came.elapsed().as_secs_f32() > 4.0 {
            is_pictured = true;
            host.save("host");
        }
    }
    println!("{} there at the end", figures(&mut host));
}
