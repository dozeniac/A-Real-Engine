# Input actions: what was asked for

The owner's request of 2026-12-27 (Taskitty "Input actions"), in short but complete. Status: not started.

**Goal.** A modular, extensible input framework between devices and the game: scripts ask for actions (Move, Look, Jump,
Attack, Interact, Sprint, Pause, Navigate, Submit, Cancel), never for keys. Not a wrapper around the keyboard. Nothing
specific to one game, nothing that only fits keyboard and mouse.

1. **Manager**: starts and stops, registers devices, holds configurations, takes events, sends action events, handles
   contexts, players, plugging in and out, and can be switched off.
2. **Devices** behind one interface: keyboard, mouse, gamepad, touchscreen, joystick, own ones. Each has an id, type,
   name, connection, controls, values and abilities. New types need no change of the manager.
3. **Controls**: digital and analog. Values: bool, number, 2D and 3D vector.
4. **Actions**: id, name, description, type (Button, Value, Pass Through), value type, bindings, interactions,
   processors, enabled.
5. **Action maps** (Player, UI, Vehicle): on and off, lookup, list, bindings, priority, several at once, switching.
   Defined behavior when active maps use the same control.
6. **Bindings**: direct, composite, several per action, per device, groups, overrides, saved. Composites: 2D of four
   directions (normalization and what opposite keys do can be set), 1D axis, modifier plus key.
7. **Lifecycle**: Started, Performed, Canceled, deterministic, never twice. Buttons: pressed, held, released.
   Values: current and previous. Turning a map off cancels.
8. **Interactions**: Press, Release, Hold, Tap, Multi-Tap, each with settings, and own ones.
9. **Processors**: Dead zone (min, max, mode), Normalize, Invert, Scale, Clamp, Sensitivity, and own ones, in a fixed order.
10. **Control schemes** (keyboard and mouse, gamepad, touch): id, name, needed and optional devices, binding groups,
    condition. Chosen by the device used last, or by hand. Scripts do not notice.
11. **Players**: id, own actions, maps, scheme, paired devices and state. Join, leave, lose a device and get another.
    A device belongs to one player unless sharing is allowed.
12. **Rebinding while playing**: start, listen, take, cancel, back to the default, save, load, find conflicts. What
    happens on a conflict can be chosen: warn, refuse, allow.
13. **Plugging in and out**: events for connected, disconnected, changed, active device, scheme. A lost device cancels its
    actions. Nothing ever stays pressed.
14. **Configuration**: everything can be saved in a structured format with a version, stable ids, checks, defaults for
    missing fields and migration. Made in a visual editor or in files, loaded without code.
15. **API**: get a player, enable, disable and switch maps, get an action, react to started, performed and canceled,
    read a value, is pressed, is held, start rebinding.
16. **Processing**: event, control, state, bindings, processors, composites, interactions, action, events, values. Fast
    lookups, no needless allocations. Modes: by events, each frame, fixed steps. Defined buffering between them.
17. **Interface**: navigation, selection, submit, cancel, pointer, clicks, scrolling, typing. While a menu is open,
    the game gets no input.
18. **Tools in the editor**: input debugger (devices, controls, values, maps, actions, bindings, scheme), event monitor
    (actions, devices, maps, rebinding), binding inspector (names, controls, groups, conflicts, overrides).
19. **Open for** own devices, controls, interactions, processors, composites, schemes, handlers and ways to save.
20. **Reliable**: wrong bindings, lost devices and disabled actions do no harm, large maps, many devices, safe across
    threads where events come from others, no double subscriptions. Measured with benchmarks.
21. **Tests** with simulated devices: keyboard, mouse, gamepad, digital, analog, composites, lifecycle, press, release,
    hold, tap, processors, switching maps and schemes, players, plugging, rebinding, conflicts, saving, wrong
    configurations, cancellation, several devices at once, interface apart from the game.
22. **Example**: walking, looking, jumping, attacking, keyboard and mouse, gamepad, switching schemes, rebinding while
    playing, game and menu, two independent players.
23. **Before the code**: overview, module diagram, interfaces, data structures, diagrams of lifecycle and pipeline, API,
    plan. Then the working system, in phases: core, actions, advanced input, devices, players, customization, tools,
    checks. After each phase everything before still works. No placeholders.

## What this repository adds to it

- A crate of its own that only depends on `real_engine`. `real_engine/src/input.rs` stays as what devices report.
- Functions for scripts in all languages, nodes for visual scripting, an editor tab, tools for the assistant, a guide,
  the skill, and the presets and ready-made settings menus using it. Everything also in browsers and on phones.
- Real terms with a short explanation, no comparisons with other engines, Phosphor icons.
