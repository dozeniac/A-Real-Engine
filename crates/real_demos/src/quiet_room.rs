//! The project in `games/quiet_room`: a room in the afternoon sun. Its light bounces off
//! the floor and the walls, see `BouncedLight`. Its files are built into the program, so
//! it also runs in a browser.

use real_engine::prelude::*;

macro_rules! project {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../../../games/quiet_room/", $name)).as_slice())),*]
    };
}

const FILES: &[(&str, &[u8])] = project![
    "images/brick.jpg",
    "images/brick_h.jpg",
    "images/brick_n.jpg",
    "images/brick_s.jpg",
    "images/cloth.jpg",
    "images/cloth_n.jpg",
    "images/cloth_s.jpg",
    "images/floor.jpg",
    "images/floor_n.jpg",
    "images/floor_s.jpg",
    "images/glaze.jpg",
    "images/glaze_n.jpg",
    "images/glaze_s.jpg",
    "images/leaf.jpg",
    "images/leaf_n.jpg",
    "images/leaf_s.jpg",
    "images/leather.jpg",
    "images/leather_n.jpg",
    "images/leather_s.jpg",
    "images/marble.jpg",
    "images/marble_n.jpg",
    "images/marble_s.jpg",
    "images/metal.jpg",
    "images/metal_n.jpg",
    "images/metal_s.jpg",
    "images/pages.jpg",
    "images/pages_n.jpg",
    "images/pages_s.jpg",
    "images/painting.jpg",
    "images/painting_n.jpg",
    "images/painting_s.jpg",
    "images/plaster.jpg",
    "images/plaster_n.jpg",
    "images/plaster_s.jpg",
    "images/rug.jpg",
    "images/rug_n.jpg",
    "images/rug_s.jpg",
    "images/walnut.jpg",
    "images/walnut_n.jpg",
    "images/walnut_s.jpg",
    "light/main.light",
    "materials/beams.material.ron",
    "materials/blanket.material.ron",
    "materials/book0.material.ron",
    "materials/book1.material.ron",
    "materials/book2.material.ron",
    "materials/book3.material.ron",
    "materials/book4.material.ron",
    "materials/book5.material.ron",
    "materials/brass.material.ron",
    "materials/brick.material.ron",
    "materials/bulb.material.ron",
    "materials/coffee.material.ron",
    "materials/curtain.material.ron",
    "materials/dry_leaf.material.ron",
    "materials/floor.material.ron",
    "materials/fringe.material.ron",
    "materials/glass.material.ron",
    "materials/glaze.material.ron",
    "materials/glaze_clay.material.ron",
    "materials/glaze_dark.material.ron",
    "materials/lawn.material.ron",
    "materials/leaf.material.ron",
    "materials/leather.material.ron",
    "materials/lemon.material.ron",
    "materials/lining.material.ron",
    "materials/marble.material.ron",
    "materials/pages.material.ron",
    "materials/paint.material.ron",
    "materials/painting.material.ron",
    "materials/pillow_cream.material.ron",
    "materials/pillow_green.material.ron",
    "materials/plaster.material.ron",
    "materials/rug.material.ron",
    "materials/soil.material.ron",
    "materials/steel.material.ron",
    "materials/stem.material.ron",
    "materials/walnut.material.ron",
    "models/blanket.glb",
    "models/curtains.glb",
    "models/fruit.glb",
    "models/lamp.glb",
    "models/picture.glb",
    "models/pillows.glb",
    "models/plant.glb",
    "models/pottery.glb",
    "models/room.glb",
    "models/rug.glb",
    "models/shelf.glb",
    "models/sofa.glb",
    "models/table.glb",
    "models/table_books.glb",
    "models/twigs.glb",
    "models/window.glb",
    "project.ron",
    "scenes/main.scene.ron",
    "scripts/view.lua",
    "scripts/walk.lua",
];

pub fn game(app: &mut App) {
    let files = FILES
        .iter()
        .map(|(name, bytes)| (name.to_string(), bytes.to_vec()));
    real_runtime::add_files(app, files.collect()).expect("the project is complete");
}

/// The camera moves by itself.
pub fn bot(_: &mut World, _: f32) {}
