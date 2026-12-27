//! Input by what a player wants, not by keys: scripts ask for "Jump", and a file says that
//! it is the space bar, the A button or a tap. See `memory-bank/input-actions.md`.
//!
//! Devices report values of controls. Bindings read them, composites join several,
//! processors change the value, and interactions decide when an action is performed.

use real_engine::prelude::*;

mod actions;
mod builtin;
mod compile;
mod composite;
mod config;
mod device;
mod event;
mod interaction;
mod path;
mod player;
mod processor;
mod rebind;
mod saved;
mod step;
mod value;

#[cfg(test)]
mod tests;

pub use actions::{Actions, Logged, FIRST};
pub use compile::{ActionId, Kinds};
pub use composite::Composite;
pub use config::{
    ActionConfig, ActionKind, BindingConfig, Context, InputConfig, MapConfig, Problem,
    SchemeConfig, UpdateMode, VERSION,
};
pub use device::{
    Control, ControlId, Device, DeviceId, DeviceKind, Devices, Driver, Reading, Report, Reporter,
};
pub use event::{ActionEvent, InputEvent, Outcome, Phase, Rebound};
pub use interaction::{Interaction, Memory, Moment};
pub use path::{shown, Part, Source};
pub use player::{ActionState, Focus, Player, Watched};
pub use processor::Processor;
pub use rebind::{OnConflict, Rebind, Shown};
pub use saved::{Overrides, Tuning, SENSITIVITY};
pub use step::{choice, setting, Known, Register, Setting, Step};
pub use value::{Value, ValueKind, LET_GO, PRESSED};

/// Set [`Focus`] with [`Actions::set_focus`] in a system before this.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WorkOutActions;

/// Keeps [`Actions`] up to date. They are empty until a configuration is set.
pub fn plugin(app: &mut App) {
    app.world.init_resource::<Actions>();
    app.add_systems(Stage::First, read.in_set(WorkOutActions));
    app.add_systems(Stage::FixedFirst, fixed);
    app.add_systems(Stage::FixedPost, end_fixed);
}

fn read(
    mut actions: ResMut<Actions>,
    mut input: ResMut<Input>,
    window: Res<WindowState>,
    time: Res<Time>,
) {
    actions.read(&mut input, &window);
    // Holding a button and moving through a menu take as long while the game rests.
    actions.update(time.real_delta);
}

fn fixed(mut actions: ResMut<Actions>, time: Res<Time>) {
    actions.fixed_update(time.fixed_delta);
}

fn end_fixed(mut actions: ResMut<Actions>) {
    actions.end_fixed_step();
}
