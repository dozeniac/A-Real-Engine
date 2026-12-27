//! A room in the afternoon sun, as realistic as the engine can show it. It drifts from
//! view to view; click to walk. Open `games/quiet_room` in the editor to change it.

use real_demos::{launch, quiet_room};

fn main() {
    launch(
        "A Real Engine: quiet room",
        quiet_room::game,
        quiet_room::bot,
        &[
            (1.0, "room"),
            (12.0, "table"),
            (20.0, "sofa"),
            (28.0, "window"),
            (36.0, "shelf"),
        ],
    );
}
