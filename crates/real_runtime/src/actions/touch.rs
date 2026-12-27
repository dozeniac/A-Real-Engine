//! Buttons and sticks on the screen, which actions use like those of a gamepad.

use std::collections::BTreeMap;

use real_engine::prelude::*;
use real_input::{Actions, Value};
use real_ui::{UiElement, UiState};
use serde::{Deserialize, Serialize};

/// Makes a `UiButton` a control that actions can use, such as "touch/jump".
#[derive(Component, Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TouchControl {
    /// Its name behind "touch/", such as "jump".
    pub control: String,
    /// It has a direction, from its middle to the finger. What is inside of it follows.
    pub stick: bool,
    /// Hidden until the player uses fingers.
    pub only_with_fingers: bool,
}

/// What is held now, so that everything is let go too when its button disappears.
#[derive(Resource, Default)]
pub(super) struct Pressed(BTreeMap<String, Value>);

pub(super) fn report(
    controls: Query<(Entity, &TouchControl)>,
    children: Query<&Children>,
    mut elements: Query<&mut UiElement>,
    state: Res<UiState>,
    input: Res<Input>,
    mut actions: ResMut<Actions>,
    mut pressed: ResMut<Pressed>,
) {
    if controls.is_empty() && pressed.0.is_empty() {
        return;
    }
    let fingers = input.touch || input.touch_device;
    let mut now: BTreeMap<String, Value> = BTreeMap::new();
    for (entity, control) in &controls {
        // Asked first, so that parts which stay as they are do not count as changed.
        let is_wrong = control.only_with_fingers
            && elements
                .get(entity)
                .is_ok_and(|element| element.visible != fingers);
        if let Some(mut element) = elements.get_mut(entity).ok().filter(|_| is_wrong) {
            element.visible = fingers;
        }
        let at = state.held_at(entity);
        let value = match control.stick {
            true => Value::from(at.unwrap_or_default().clamp_length_max(1.0)),
            false => Value::from(at.is_some() as i32 as f32),
        };
        if control.stick {
            let half = elements
                .get(entity)
                .map_or(Vec2::ZERO, |element| element.size * 0.5);
            let place = value.vec2() * Vec2::new(1.0, -1.0) * half;
            for knob in children.get(entity).into_iter().flatten() {
                if let Ok(mut element) = elements.get_mut(*knob) {
                    if element.position != place {
                        element.position = place;
                    }
                }
            }
        }
        let known = now.entry(control.control.to_lowercase()).or_insert(value);
        if value.amount() > known.amount() {
            *known = value;
        }
    }
    for (name, before) in &pressed.0 {
        now.entry(name.clone())
            .or_insert(Value::none(before.kind()));
    }
    for (name, value) in &now {
        let before = pressed.0.get(name).map_or(0.0, |value| value.amount());
        if !name.is_empty()
            && pressed.0.get(name) != Some(value)
            && (before, value.amount()) != (0.0, 0.0)
        {
            actions.report(&format!("touch/{name}"), *value);
        }
    }
    now.retain(|_, value| value.amount() > 0.0);
    pressed.0 = now;
}
