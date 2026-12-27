# Input actions: what was asked for

The owner's request of 2026-12-27 (Taskitty "Input actions"), in short but complete. Status: done, see `progress.md`.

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

# Design

**Overview.** Devices report values of controls. Bindings read controls, composites join several, processors change the
value, interactions decide when an action starts, performs and ends. Scripts only see actions.

```mermaid
flowchart LR
  W[window, gilrs] --> E[real_engine Input: ordered changes]
  T[other threads] --> R[Reporter]
  D[own Driver] --> V
  E --> V[Devices: values of controls]
  R --> V
  V --> B[bindings, composites] --> P[processors] --> I[interactions] --> A[action state]
  A --> Q[scripts ask]
  A --> N[events, on_action]
  A --> U[interface: navigate, submit, cancel]
  V --> L[rebinding listens]
  L --> B
```

**Where it is.** `crates/real_input`: `value`, `device` (kinds, layouts, `Driver`, `Reporter`), `builtin` (keyboard,
mouse, gamepads, touch from the engine's `Input`), `path` ("gamepad/left stick/up"), `config` (the file, checks,
migration), `step` ("dead zone(min=0.15)"), `processor`, `composite`, `interaction` (a trait and a register each),
`player`, `evaluate`, `rebind`, `actions` (the manager, a resource). `real_runtime/src/input.rs` joins it with projects,
scripts, saves and the interface.

**Data.** `InputConfig` (version, maps, schemes) > `MapConfig` (id, priority, context) > `ActionConfig` (id, kind, value)
> `BindingConfig` (id, control or composite with parts, groups). A player holds the state of every action, its devices,
its scheme and what it bound differently. Compiled bindings hold numbers of controls instead of names.

**A frame.** `Stage::First` (new, before the fixed steps): take changes, work out all actions. Mode `Frame`: once, and a
key that was down only between two frames counts for one. `Events`: once after every change, in order. `Fixed`: at each
fixed step. Presses are kept separately for `update` and `fixed_update`, so each sees each press exactly once.

**Life of an action.** Every Started is followed by exactly one Canceled; between them come none, one or several Performed.

```mermaid
stateDiagram-v2
  Waiting --> Started: control used
  Started --> Performed: interaction fulfilled
  Performed --> Performed: value changed
  Started --> Waiting: Canceled (let go, map off, device lost)
  Performed --> Waiting: Canceled
```

**Rules.**
- Several bindings of one action: the one moved furthest counts, the first one if equal.
- Several active maps: all of the same priority get a control. A map that `takes` its controls hides those in use from
  maps of lower priority.
- `Game` maps rest while a window of the interface or a text field is open. A button that was held when a map came on
  counts only after it was let go; values such as walking count at once.
- Scheme by itself: the device used last names the scheme, and bindings of all groups work. By hand: only its groups do.
- Player 1 has every device that nobody else has. A lost device is given back when one of its kind connects.
- Rebinding: everything else is deaf until the new control was let go.

**API.** `Actions` in Rust; `actions.*` for scripts in all languages.
