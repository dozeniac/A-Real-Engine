//! The tool that finds out how light bounces off things.

use std::time::{Duration, Instant};

use real_engine::render::Bake;
use serde_json::Value;

use super::tools::{done, Answer, Context};

/// Small scenes are finished within the same call.
const PATIENCE: Duration = Duration::from_secs(3);
const STEP: Duration = Duration::from_millis(20);

pub(super) fn bake(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    workspace.refresh();
    let flag = |name: &str| arguments.get(name).and_then(Value::as_bool) == Some(true);
    if !flag("status") {
        let settings = match flag("quick") {
            true => Bake::QUICK,
            false => Bake::default(),
        };
        workspace.bake_light(settings).map_err(|problem| {
            format!(
                "{problem}. An object with the component BouncedLight has to stand in the middle \
                 of the room, with `size` a little larger than the room."
            )
        })?;
    } else if workspace.baking.is_none() {
        return done("No light is being found out: it is finished, or was never started.");
    }
    let start = Instant::now();
    loop {
        workspace.follow_light();
        let Some(baking) = &workspace.baking else {
            return done(
                "The light is found out and in use. Look at it with view_picture, and save the \
                 scene.",
            );
        };
        if start.elapsed() > PATIENCE {
            return done(format!(
                "{:.0} % is done. Ask again with `status` in a few seconds.",
                baking.done() * 100.0
            ));
        }
        std::thread::sleep(STEP);
    }
}
