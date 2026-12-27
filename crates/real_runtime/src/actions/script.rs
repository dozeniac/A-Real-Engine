//! What scripts can ask about actions and do with them.

use real_engine::prelude::*;
use real_input::{
    ActionState, Actions, DeviceId, InputEvent, OnConflict, Rebind, Rebound, Report, Tuning, Value,
    ValueKind, FIRST,
};
use real_script::{map, Args, Data, ScriptApi};

use super::{load, save, HearsActions};

/// The value of an action, as scripts know it.
pub(super) fn data(value: Value) -> Data {
    match value.kind() {
        ValueKind::Bool => value.is_on().into(),
        ValueKind::Number => value.number().into(),
        ValueKind::Vec2 | ValueKind::Vec3 => value.vec3().into(),
    }
}

/// How the choice of a new control ended.
pub(super) fn rebound(rebound: &Rebound) -> Data {
    let conflicts = rebound.conflicts.iter().map(|name| Data::from(&**name));
    map([
        ("action", (&*rebound.action).into()),
        ("result", rebound.outcome.name().into()),
        ("control", (&*rebound.control).into()),
        ("text", real_input::shown(&rebound.control).into()),
        ("conflicts", Data::List(conflicts.collect())),
    ])
}

/// Which player an argument means: the first one if it was left out.
fn player(args: Args, index: usize) -> Result<u32, String> {
    Ok(maybe_player(args, index)?.unwrap_or(FIRST))
}

fn maybe_player(args: Args, index: usize) -> Result<Option<u32>, String> {
    Ok(args
        .maybe_number(index)?
        .map(|number| number.max(0.0) as u32))
}

fn state<'a>(world: &'a World, args: Args) -> Result<&'a ActionState, String> {
    let actions = world.resource::<Actions>();
    actions.state(player(args, 1)?, args.text(0)?)
}

/// Whether a fixed step asks, which sees presses for itself.
fn in_fixed(world: &World) -> bool {
    world.resource::<Input>().is_in_fixed()
}

fn change(
    world: &mut World,
    change: impl FnOnce(&mut Actions) -> Result<(), String>,
) -> Result<(), String> {
    change(&mut world.resource_mut::<Actions>())
}

pub(super) fn functions(api: &mut ScriptApi) {
    ask(api);
    maps(api);
    rebinding(api);
    players(api);
    objects(api);
}

fn ask(api: &mut ScriptApi) {
    api.function(
        "actions.pressed",
        "action, [player]",
        "Whether the player just began to use an action, such as `\"Jump\"`. The Input tab of the editor says which key, button or finger that is. For an action that has to be held or tapped, it is the moment when that is done",
        |world, args| Ok(state(world, args)?.was_pressed(in_fixed(world))),
    )
    .function(
        "actions.held",
        "action, [player]",
        "Whether the player uses an action now, such as `\"Sprint\"`",
        |world, args| Ok(state(world, args)?.is_held()),
    )
    .function(
        "actions.released",
        "action, [player]",
        "Whether the player just stopped using an action",
        |world, args| Ok(state(world, args)?.was_released(in_fixed(world))),
    )
    .function(
        "actions.performed",
        "action, [player]",
        "Whether an action did what it is for: a button was pressed, held long enough or tapped, or a value changed",
        |world, args| Ok(state(world, args)?.was_performed(in_fixed(world))),
    )
    .function(
        "actions.value",
        "action, [player]",
        "How far an action is used, as a number: 0 or 1 for a button, and between them for a trigger",
        |world, args| Ok(state(world, args)?.value().number()),
    )
    .function(
        "actions.vector",
        "action, [player]",
        "The direction of an action, such as `\"Move\"`: X is right and Y is up or forward, at most 1 long. For `\"Look\"` it is how far to turn for this frame",
        |world, args| Ok(state(world, args)?.value().vec3()),
    )
    .function(
        "actions.last_value",
        "action, [player]",
        "The same as actions.value, one picture earlier",
        |world, args| Ok(state(world, args)?.previous().number()),
    )
    .function(
        "actions.last_vector",
        "action, [player]",
        "The same as actions.vector, one picture earlier",
        |world, args| Ok(state(world, args)?.previous().vec3()),
    )
    .function(
        "actions.prompt",
        "action, [player]",
        "What to write on the screen for an action, for the devices that the player uses now: `\"Space\"`, `\"A\"` or `\"W A S D\"`",
        |world, args| world.resource::<Actions>().prompt(player(args, 1)?, args.text(0)?),
    )
    .function(
        "actions.list",
        "[map]",
        "All actions, or those of one map, for a settings menu: a list of tables with `name`, `map`, `path`, `about` and `kind`, which is `\"button\"`, `\"value\"` or `\"pass through\"`",
        |world, args| {
            let wanted = args.maybe_text(0)?;
            let config = world.resource::<Actions>().config();
            let maps = config.maps.iter().filter(|map| wanted.is_none_or(|name| map.name.eq_ignore_ascii_case(name)));
            let list = maps.flat_map(|one| {
                one.actions.iter().map(|action| {
                    let kind = match action.kind {
                        real_input::ActionKind::Button => "button",
                        real_input::ActionKind::Value => "value",
                        real_input::ActionKind::PassThrough => "pass through",
                    };
                    map([
                        ("name", (&*action.name).into()),
                        ("map", (&*one.name).into()),
                        ("path", format!("{}/{}", one.name, action.name).into()),
                        ("about", (&*action.description).into()),
                        ("kind", kind.into()),
                    ])
                })
            });
            Ok(list.collect::<Vec<Data>>())
        },
    )
    .function(
        "actions.set_enabled",
        "on",
        "Whether actions work at all, for a film between two levels. Turned off, everything that was held is let go",
        |world, args| {
            world.resource_mut::<Actions>().set_enabled(args.flag(0)?);
            Ok(())
        },
    )
    .function(
        "actions.report",
        "control, value",
        "Moves a control as if a device had done it, such as `\"touch/jump\"` or one of a device of your own: `actions.report(\"wheel/angle\", 0.5)`. The value is a number, true or false, or a direction, and stays until the next one",
        |world, args| {
            let value: Value = match args.get(1) {
                Data::Bool(on) => (*on).into(),
                Data::Vector(way) => way.truncate().into(),
                _ => args.number(1)?.into(),
            };
            let control = args.text(0)?;
            if !control.contains('/') {
                return Err(format!("a control looks like `touch/jump`, not `{control}`"));
            }
            world.resource_mut::<Actions>().send(Report::Named(control.into(), value));
            Ok(())
        },
    );
}

fn maps(api: &mut ScriptApi) {
    api.function(
        "actions.enable",
        "map, [player]",
        "Turns a map of actions on, such as `\"Player\"`, for one player or for all",
        |world, args| {
            let (map, player) = (args.text(0)?, maybe_player(args, 1)?);
            change(world, |actions| actions.set_map_enabled(player, map, true))
        },
    )
    .function(
        "actions.disable",
        "map, [player]",
        "Turns a map of actions off. What was held in it is let go",
        |world, args| {
            let (map, player) = (args.text(0)?, maybe_player(args, 1)?);
            change(world, |actions| actions.set_map_enabled(player, map, false))
        },
    )
    .function(
        "actions.switch_to",
        "map, [player]",
        "Turns a map on and the others for the game off, such as from `\"Player\"` to `\"Vehicle\"`. Those for menus stay as they are",
        |world, args| {
            let (map, player) = (args.text(0)?, maybe_player(args, 1)?);
            change(world, |actions| actions.switch_map(player, map))
        },
    )
    .function(
        "actions.is_enabled",
        "map, [player]",
        "Whether a map of actions is on",
        |world, args| world.resource::<Actions>().is_map_enabled(player(args, 1)?, args.text(0)?),
    )
    .function(
        "actions.enable_action",
        "action, on, [player]",
        "Turns a single action on or off, such as a jump that the player has not learned yet",
        |world, args| {
            let (action, on, player) = (args.text(0)?, args.flag(1)?, player(args, 2)?);
            change(world, |actions| actions.set_action_enabled(player, action, on))
        },
    );
}

/// What the last argument of `actions.rebind` and `actions.set_control` says.
fn rebind(args: Args, action: &str, options: usize) -> Result<Rebind, String> {
    let options = args.options(options)?;
    let mut ask = Rebind::new(action);
    let text = |name| Ok::<_, String>(options.text(name)?.map(String::from));
    ask.player = options.number("player", FIRST as f32)? as u32;
    ask.part = text("part")?;
    ask.scheme = text("scheme")?;
    ask.patience = options.number("seconds", ask.patience)?;
    if let Some(cancel) = text("cancel")? {
        ask.cancel = cancel;
    }
    if let Some(rule) = text("on_conflict")? {
        ask.on_conflict = OnConflict::named(&rule)?;
    }
    Ok(ask)
}

fn rebinding(api: &mut ScriptApi) {
    api.function(
        "actions.rebind",
        "action, [options]",
        "Waits for the next key or button of the player and gives it to an action. Until then nothing else hears it. How it ended is in actions.rebound, and scripts hear `on_input`. Options: `part` for one of several keys, such as `\"up\"` of `\"Move\"`, `scheme`, `player`, `cancel`, the control that ends it (`\"keyboard/escape\"`), `seconds` (8), and `on_conflict`, when another action has the control: `\"warn\"`, `\"refuse\"`, `\"allow\"` or `\"swap\"`",
        |world, args| {
            let ask = rebind(args, args.text(0)?, 1)?;
            change(world, |actions| actions.start_rebinding(ask))
        },
    )
    .function(
        "actions.is_rebinding",
        "",
        "Whether the game waits for a new key or button now",
        |world, _| Ok(world.resource::<Actions>().is_rebinding()),
    )
    .function(
        "actions.stop_rebinding",
        "",
        "Ends the waiting for a new key without a change",
        |world, _| {
            world.resource_mut::<Actions>().cancel_rebinding();
            Ok(())
        },
    )
    .function(
        "actions.rebound",
        "",
        "How the choice of a new key ended, in the frame in which it did, else nil: a table with `action`, `result` (`\"bound\"`, `\"refused\"`, `\"canceled\"` or `\"timed out\"`), `control`, `text` for the screen, and `conflicts`, other actions that use it",
        |world, _| {
            let events = world.resource::<Actions>().events().iter();
            let mut found = events.filter_map(|event| match event {
                InputEvent::Rebound(found) => Some(rebound(found)),
                _ => None,
            });
            Ok(found.next())
        },
    )
    .function(
        "actions.controls",
        "action, [player]",
        "The keys and buttons of an action, as this player has them: a list of tables with `control`, `text` for the screen, `part`, `schemes` and `changed`",
        |world, args| {
            let actions = world.resource::<Actions>();
            let controls = actions.controls(player(args, 1)?, args.text(0)?)?;
            let list = controls.into_iter().map(|one| {
                let schemes: Vec<Data> = one.groups.into_iter().map(Data::from).collect();
                map([
                    ("control", one.control.into()),
                    ("text", one.text.into()),
                    ("part", one.part.into()),
                    ("schemes", Data::List(schemes)),
                    ("changed", one.changed.into()),
                ])
            });
            Ok(list.collect::<Vec<Data>>())
        },
    )
    .function(
        "actions.set_control",
        "action, control, [options]",
        "Gives an action a key or button at once: `actions.set_control(\"Jump\", \"keyboard/j\")`. An empty text takes it away. Options: `part`, `scheme` and `player`",
        |world, args| {
            let ask = rebind(args, args.text(0)?, 2)?;
            let control = args.text(1)?;
            change(world, |actions| actions.set_control(&ask, control))
        },
    )
    .function(
        "actions.reset",
        "[action], [player]",
        "Back to the keys that the game came with, for one action or for all",
        |world, args| {
            let (action, player) = (args.maybe_text(0)?, player(args, 1)?);
            change(world, |actions| actions.reset_controls(player, action))
        },
    )
    .function(
        "actions.save",
        "[player]",
        "Keeps the keys and settings that a player chose. The next time they are there by themselves",
        |world, args| save(world, player(args, 0)?),
    )
    .function(
        "actions.load",
        "[player]",
        "Brings back what actions.save kept, for a menu that can be left without saving",
        |world, args| {
            let player = player(args, 0)?;
            change(world, |actions| actions.reset_controls(player, None))?;
            load(world, player);
            Ok(())
        },
    )
    .function(
        "actions.sensitivity",
        "action, [player]",
        "How strongly movements of an action count for this player: a table with `amount`, normally 1, `invert_x` and `invert_y`",
        |world, args| {
            let tuning = world.resource::<Actions>().tuning(player(args, 1)?, args.text(0)?)?;
            Ok(map([
                ("amount", tuning.sensitivity.into()),
                ("invert_x", tuning.invert_x.into()),
                ("invert_y", tuning.invert_y.into()),
            ]))
        },
    )
    .function(
        "actions.set_sensitivity",
        "action, amount, [options]",
        "How strongly movements of an action count: 2 turns the camera twice as fast. Options: `invert_x`, `invert_y` and `player`. What is left out stays",
        |world, args| {
            let action = args.text(0)?;
            let options = args.options(2)?;
            let player = options.number("player", FIRST as f32)? as u32;
            let known = world.resource::<Actions>().tuning(player, action)?;
            let tuning = Tuning {
                sensitivity: args.maybe_number(1)?.unwrap_or(known.sensitivity),
                invert_x: options.flag("invert_x", known.invert_x)?,
                invert_y: options.flag("invert_y", known.invert_y)?,
            };
            change(world, |actions| actions.set_tuning(player, action, tuning))
        },
    );
}

fn players(api: &mut ScriptApi) {
    api.function(
        "actions.scheme",
        "[player]",
        "Which devices the player uses now, by the name of the control scheme: `\"Keyboard and mouse\"`, `\"Gamepad\"` or `\"Touch\"`. Nil before anything was used",
        |world, args| {
            let scheme = world.resource::<Actions>().scheme(player(args, 0)?)?;
            Ok(scheme.map(String::from))
        },
    )
    .function(
        "actions.schemes",
        "",
        "The names of all control schemes",
        |world, _| {
            let schemes = world.resource::<Actions>().config().schemes.iter();
            Ok(schemes.map(|scheme| scheme.name.clone()).collect::<Vec<_>>())
        },
    )
    .function(
        "actions.set_scheme",
        "[scheme], [player]",
        "Uses only the keys and buttons of one control scheme. Without a name, the device used last decides again",
        |world, args| {
            let (scheme, player) = (args.maybe_text(0)?, player(args, 1)?);
            change(world, |actions| actions.set_scheme(player, scheme))
        },
    )
    .function(
        "actions.devices",
        "[player]",
        "Connected devices, or those that one player uses: a list of tables with `id`, `kind`, such as `\"gamepad\"`, and `name`",
        |world, args| {
            let actions = world.resource::<Actions>();
            let own = match maybe_player(args, 0)? {
                Some(player) => Some(actions.devices_of(player)?),
                None => None,
            };
            let all = actions.devices().iter().filter(|device| device.connected);
            let all = all.filter(|device| own.as_ref().is_none_or(|own| own.contains(&device.id)));
            let list = all.map(|device| {
                map([
                    ("id", f64::from(device.id.0).into()),
                    ("kind", device.kind.name().into()),
                    ("name", (&*device.name).into()),
                ])
            });
            Ok(list.collect::<Vec<Data>>())
        },
    )
    .function(
        "actions.players",
        "",
        "The numbers of all players. The first one is 1",
        |world, _| {
            let players = world.resource::<Actions>().players().iter();
            Ok(players.map(|player| f64::from(player.id)).collect::<Vec<_>>())
        },
    )
    .function(
        "actions.start_joining",
        "[most]",
        "Whoever presses a button on a device that nobody has joins the game with it, until there are `most` (4) players. The first one is player 1. Scripts hear `on_input`",
        |world, args| {
            let most = args.maybe_number(0)?.unwrap_or(4.0);
            world.resource_mut::<Actions>().start_joining(most as usize);
            Ok(())
        },
    )
    .function(
        "actions.stop_joining",
        "",
        "From now on nobody else joins. A player who is alone gets all devices",
        |world, _| {
            world.resource_mut::<Actions>().stop_joining();
            Ok(())
        },
    )
    .function(
        "actions.leave",
        "player",
        "Takes a player out of the game. Their devices are free again",
        |world, args| {
            let player = args.number(0)? as u32;
            change(world, |actions| actions.remove_player(player))
        },
    )
    .function(
        "actions.pair",
        "player, device",
        "Gives a device, by its id, to a player. Nobody else has it then, unless the settings let devices be shared",
        |world, args| {
            let (player, device) = (args.number(0)? as u32, DeviceId(args.number(1)? as u32));
            change(world, |actions| actions.pair(player, device))
        },
    );
}

fn objects(api: &mut ScriptApi) {
    api.method(
        "hear_action",
        "[action], [player]",
        "From now on the scripts of the object hear when players use an action, or any: `on_perform(action, value, player)` when it did what it is for, and `on_action(action, phase, value, player)` with the phases `\"started\"`, `\"performed\"` and `\"canceled\"`. Asking twice changes nothing. The component HearsActions does the same",
        |world, entity, args| {
            let action = args.maybe_text(0)?.unwrap_or_default();
            if !action.is_empty() {
                world.resource::<Actions>().find(action)?;
            }
            let player = maybe_player(args, 1)?.unwrap_or(0);
            let mut hears = world.entity_mut(entity);
            let Some(mut known) = hears.get_mut::<HearsActions>() else {
                let actions = if action.is_empty() { Vec::new() } else { vec![action.into()] };
                hears.insert(HearsActions { actions, player });
                return Ok(());
            };
            known.player = player;
            if action.is_empty() {
                known.actions.clear();
            } else if !known.actions.is_empty() && !known.actions.iter().any(|one| one.eq_ignore_ascii_case(action)) {
                known.actions.push(action.into());
            }
            Ok(())
        },
    )
    .method(
        "ignore_action",
        "[action]",
        "The scripts of the object no longer hear an action, or any",
        |world, entity, args| {
            let action = args.maybe_text(0)?;
            let mut object = world.entity_mut(entity);
            let Some(mut known) = object.get_mut::<HearsActions>() else {
                return Ok(());
            };
            if let Some(action) = action {
                known.actions.retain(|one| !one.eq_ignore_ascii_case(action));
            }
            // Without a name in it, it would hear everything.
            if action.is_none() || known.actions.is_empty() {
                object.remove::<HearsActions>();
            }
            Ok(())
        },
    );
}
