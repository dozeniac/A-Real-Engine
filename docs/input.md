# Keys, gamepads and fingers

A game asks what the player wants to do, not which key is down. "Jump" is an **action**. That it
is the space bar, the A button of a gamepad or a finger on the screen is a **binding**, and players can
change it. So one script works with every device.

```lua
if actions.pressed("Jump") then
	self:jump()
end
```

![Two players on an island with crates, one with a keyboard and one with a gamepad](https://arealengine.com/img/docs/input-game.webp "One script moves both players.")

## The first action

Every project starts with actions such as Move, Look, Jump and Pause.

1. Open the tab **Input**, next to Scene and Game. The projects of the hub have the actions
   that their scripts use.
2. Press **New action** and give it a name, such as `Dash`.
3. Press the plus next to it, choose **Press a key or button…** and press the key.
4. Ask for it in a script: `actions.pressed("Dash")`. The line to copy stands under the action.

![The tab Input with the actions of a game and the keys of each one](https://arealengine.com/img/docs/input-tab.webp "Actions in the middle, and everything about the chosen one on the right.")

Everything is in one file of the project, `game.input.ron`, which is plain text.

## Ask in a script

| Function | What it says |
| --- | --- |
| `actions.pressed("Jump")` | The player just began, true for one frame |
| `actions.held("Sprint")` | They do it now |
| `actions.released("Jump")` | They just stopped |
| `actions.vector("Move")` | A direction: `x` is right, `y` is up or forward, at most 1 long |
| `actions.value("Vehicle/Throttle")` | A number, such as how far a trigger is pressed |
| `actions.performed("Heavy attack")` | It was held long enough or tapped, see [below](#hold-tap-and-double-tap) |

These also work in `fixed_update`, where every press counts exactly once.

An object can be told instead of asking. Add the component **HearsActions**, or call `hear_action`:

```lua
function Door:start()
	self.entity:hear_action("Interact")
end

function Door:on_perform(action, value, player)
	self:open()
end
```

`on_action(action, phase, value, player)` hears every step: `"started"`, `"performed"` and `"canceled"`. An
action that started always ends with `"canceled"`, also when its map is turned off or the gamepad is
unplugged, so nothing stays pressed. In the component **Events**, an action can call functions of other objects
without any script, and [visual scripts](visual-scripting.md) have nodes for all of it.

## Kinds of actions

- **Button**: pressed or not, such as jumping.
- **Value**: a number or a direction that follows the control, such as walking. If several keys are used, the one
  that is moved furthest counts.
- **Pass through**: every change of every control arrives, without choosing one of them.

## Maps

A **map** is a group of actions that are on or off together: `Player`, `Vehicle`, `Interface`.

```lua
actions.switch_to("Vehicle") -- the player gets into the car
actions.enable("Player")
actions.disable("Player")
```

The **context** of a map says when it works. Maps for the **game** rest by themselves while a
window of the interface is open or the player writes in a text field, so nobody shoots from the pause menu. Maps
for **menus** move through the interface. **Always** is for things such as Pause.

If two maps that are on use the same key, both hear it. Turn on **Consumes input** for one of them, and the maps
with a lower **priority** no longer get the keys that it uses. The tab warns about keys that do two things at once.

## Several keys as one

A binding can be made of several controls, a **composite**:

- **directions**: four keys, such as W, A, S and D, make a direction.
- **axis**: two keys make a number from -1 to 1.
- **together**: a key that only counts while another one is held, such as Shift + E.

## Hold, tap and double tap

An **interaction** says what the player has to do until an action is performed:

| Interaction | Performed |
| --- | --- |
| press | At once |
| release | When it is let go |
| hold | After a while. **Time** is in seconds |
| tap | When it is let go quickly |
| multi tap | After several quick presses |

Ask for it with `actions.performed`.

## Dead zones, sensitivity and more

A **processor** changes a value before the script gets it. They work from top to bottom:

| Processor | What it does |
| --- | --- |
| dead zone | Ignores small movements, because worn sticks never quite rest in the middle |
| normalize | Makes a direction at most 1 long, so that walking diagonally is not faster |
| invert | Turns directions around, such as up and down for looking |
| scale | Multiplies the value |
| clamp | Keeps it between two numbers |
| sensitivity | How strongly a movement counts. A **curve** above 1 makes small movements finer |
| per second | Turns the tilt of a stick into a step for this frame, so that stick and mouse can turn the same camera |

"Look" uses them, so `actions.vector("Look")` is how many degrees to turn in this frame, with every device.

## Players change their keys

![A window with actions and their keys, one of them just changed](https://arealengine.com/img/docs/input-rebind.webp "Players choose a key and press the new one.")

```lua
actions.rebind("Jump", { scheme = "Keyboard and mouse", on_conflict = "swap" })
```

The game then waits for the next key and does nothing else with it. Escape stops the waiting. If something else
has the key already, `on_conflict` decides: `"warn"` takes it and says so, `"refuse"` keeps the old one,
`"allow"` takes it silently, and `"swap"` gives the other action the old key. How it ended arrives in the script:

```lua
function Settings:start()
	self.entity:hear_action()
end

function Settings:on_input(what, player, more)
	if what == "rebound" and more.result == "bound" then
		actions.save()
	end
end
```

- `actions.controls("Jump")` lists the keys for a menu, and `actions.reset()` brings back the first ones.
- `actions.save()` keeps them. The next time the game starts they are there by themselves.
- `actions.set_sensitivity("Look", 1.5, { invert_y = true })` is for a slider and a switch.
- `actions.prompt("Jump")` is what to write on the screen, such as `Space`. With a gamepad in the hands it says `A`.

The game in `games/crate_crash` has such a window, in `scripts/rebind.lua`.

## Keyboard, gamepad or fingers

A **control scheme** is a set of devices that belong together, such as keyboard and mouse. The device used last
decides, and `actions.scheme()` names it. A player can also choose one: `actions.set_scheme("Gamepad")` then ignores the others.

On the screen, any button of the interface becomes a control with the component **TouchControl**. With `jump` as
its **control**, bindings use it as `touch/jump`. With **Stick** it gives a direction, and
what is inside follows the finger. **Only with fingers** hides it from everyone else. Also there without any button:
`touch/press`, a finger on the game, and `touch/drag`, how far it moved.

## Several players

```lua
function Game:start()
	self.entity:hear_action("Pause")
	actions.start_joining(4)
end

function Game:on_input(what, player)
	if what == "joined" then
		self:add_player(player)
	end
end
```

Whoever presses a button on a free gamepad now plays along. Everything takes a player as its last argument: `actions.vector("Move", 2)`. Each one has their own devices, maps and
keys. If a gamepad loses its connection, `on_input` says `"lost"`, and `"found"` when it is back with the same player.

A device belongs to one player, unless **Share devices** is on in the settings of a map. For two people at one
keyboard, make a second map with other keys and ask for `Second player/Move`.

## See what arrives

Press **Watch** in the tab Input while the game runs. It shows devices and what is pressed on them, every action with its
value, which of its bindings counts, and a list of what happened. An action that does nothing shows here why.

![The tab Input while a game runs, with pressed keys and a list of events](https://arealengine.com/img/docs/input-watch.webp "W and Space are held: Move and Jump light up.")

## Your own devices and rules, in Rust

The crate `real_input` holds all of this, and `Actions` is a resource. New kinds of processors, interactions and
composites are added by name and can then be chosen in files:

```rust
struct Double;

impl real_input::Processor for Double {
    fn apply(&self, value: Value, _delta: f32) -> Value {
        Value::new(value.kind(), value.vec3() * 2.0)
    }
}

let mut actions = app.world.resource_mut::<Actions>();
actions
    .kinds()
    .processors
    .add("double", "Twice as much", &[], |_| Ok(Arc::new(Double)));
```

A device of your own reports its controls with `actions.reporter()`, which can also be used from another thread:
`reporter.set("wheel/angle", 0.3)`. Scripts do the same with `actions.report`. For more, implement `Driver`.

## Read keys directly

`input.key_pressed("e")` and the other functions of `input` are still there, for tools and quick
tries. They do not know about menus, other devices or what players chose.
