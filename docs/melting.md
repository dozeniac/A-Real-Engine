# Rock that melts

Rock, walls and pillars can melt while the game runs. Where they are hit, they
glow, run down and get holes that one can look and walk through. Then they cool
down to scorched glass. The Melt Gun from the [library](library.md) does this, and your own scripts can.

![A boulder that is melted open by a beam](https://arealengine.com/img/docs/melt-beam.webp "The heat beam opens a boulder with a crystal inside")

## Rock and a gun in one minute

1. Choose **Create > Melting > Meltable rock**. It appears on the ground.
2. Open the **Library** tab, choose **Systems** and add the **Melt Gun**. It lies on a stand. The game needs
   an object named **Player**, which the game types of new projects have.
3. Press Play, walk to the stand, look at the rock and hold the left mouse button.

To make something of your own melt, select it and add the component **Meltable**.
It needs a mesh. A model works too: add it to the topmost object of the model.
Things are solid if they have a **Collider** or a **MeshCollider**, and then what is
solid follows the holes.

![The states of melting rock](https://arealengine.com/img/docs/melt-states.webp "Cold, glowing, running down, a crater, a hole, and cooled down")

## The Melt Gun

| Way | What it does |
| --- | --- |
| **Heat beam** | A wide beam that heats rock until it runs |
| **Cutting laser** | A thin beam that cuts deep |
| **Plasma cannon** | Bolts that blast a crater at once |
| **Thermite launcher** | Charges that stick where they land and burn their way in for six seconds |

![The four ways of the Melt Gun](https://arealengine.com/img/docs/melt-weapons.webp "Heat beam, cutting laser, plasma cannon and thermite launcher")

It is made of scripts, models, sounds and particles, which lie in the folder `library/melt-gun` of your project. So
you can change all of it. Three of its files are for your scenes:

- `melt-gun.prefab.ron` is the stand with the gun.
- `gun.prefab.ron` is the gun in the hand of the player, with a crosshair and buttons for fingers.
- `weapon.prefab.ron` is only the gun, for a hand, a machine or an enemy of your own.

The script `fire.lua` on the gun has these settings in the Inspector:

- **Kind**: `heat beam`, `laser`, `plasma` or `thermite`.
- **By player**: the left mouse button and the right trigger of a gamepad fire.
- **Firing**: fires all the time, for machines.
- **Aim**: `view` for the middle of the screen, `mouse`, or `forward`, where the gun itself points.
- **Power** and **Size**: how quickly things melt, and how large the holes get.
- **Range**, **Volume** and **Color**. With all zeros, the color is the usual one.
- **Muzzle**: where shots begin, if you give the gun a model of your own.

The model is the part named **Gun**. Give that part another name, and the script leaves your own model as it is.

## What melts, and how

The component **Meltable** has these settings:

- **Detail**: how fine the holes are. The longest side is divided into so many
  cells. 64 is right for a boulder of three meters. Give long walls more, or build
  them from several pieces.
- **Hardness**: harder things melt more slowly.
- **Cooling** and **Spreading**: how quickly it gets cold, and how quickly heat goes
  through it.
- **Dripping**: how much runs down.
- **Inside** and **Glow**: the color where it broke open, and how strong it shines.
- **Solid**: turn it off, and what is solid keeps its first shape.

The material **rock** and the meshes **rock**, **tall rock** and **flat rock** come with
the engine. Other materials melt too, and keep their colors where they were not hit.

## In scripts

Heat something without the gun, for example around a torch or a lava pool:

```lua
function Torch:update(dt)
    -- Place, radius, and how much hotter it gets in one second.
    melt.heat(self.entity.world_position, 0.5, 4 * dt)
end
```

Rock softens at a heat of 1.5, and nothing gets hotter than 3. With a second place
at the end, `melt.heat(from, 0.2, 9 * dt, to)` heats along a line. One more number says how much
of the heat arrives there, from 0 to 1. An explosion cuts its crater at once, and can throw hot pieces:

```lua
melt.blast(place, 1.2)
melt.blast(hit.point, 1.2, 1, hit.normal * 6) -- its power, and where the pieces fly
```

Ask what happened:

```lua
if melt.gone(find("Door")) > 0.3 then
    find("Hint").text = "The way is free"
end
```

`melt.gone` gives how much of an object is gone, from 0 to 1. `melt.temperature(place)`
says how hot it is there, `melt.is_hot()` whether anything still glows, and
`melt.ray(origin, direction)` what a look through the holes meets. `melt.reset()` makes
everything whole again.

Other scripts can use the gun as well. This turret burns whoever comes near, and the
rock in between. It is the prefab `weapon.prefab.ron`, with **By player** turned off and this script added:

```lua
function Turret:update()
    local player = find("Player")
    local gun = self.entity:script("fire")
    gun:aim_at(player.world_position)
    gun:hold(player.world_position:distance(self.entity.world_position) < 12)
end
```

`gun:choose("laser")` changes its kind, `gun:shoot()` shoots once, `gun.target` says what it hits, and `gun:clear()`
takes away what still flies and burns, which goes well with `melt.reset()`. For phones, give fingers a button:
`gun:hold(button.held)`.

In C# the functions are in `Melt`, such as `Melt.Blast(place, 1.2f)`. In JavaScript two words are
written together, as in `melt.isHot()`. All of them are in the [script functions](script-api.md).

## In Rust

The crate is `real_melt`:

```rust
let hole = real_melt::Heat { melt: 1.5, ..real_melt::Heat::ball(place, 0.6, 2.0) };
real_melt::heat(world, &hole);
```

## Meltdown

`games/meltdown` is a small game with all of this: a quarry, five crystals locked up
in rock, and the Melt Gun in the player's hands. It works with a mouse, a gamepad and fingers. Open it
in the editor, or play it:

```
cargo run -p real_demos --example meltdown
```

![The quarry of Meltdown](https://arealengine.com/img/docs/melt-quarry.webp "Meltdown: the light of the crystals shows where they are")

## Good to know

- Rock that is cold costs nothing. While something glows, the heat takes some time of
  the processor, and more **Detail** takes more.
- On the lower quality levels the rock has simpler light and fewer sparks fly. The
  holes stay the same.
- Things that fall and roll, with a dynamic **RigidBody**, get holes too, but keep the
  shape they had for collisions.
- Small pieces that lose their hold fall down. Large ones stay where they are.
- Holes are not kept in saved games.
- Closed meshes work best. A plane has no inside that could melt.
- Ground is another matter: [ground to dig in](terrain.md) can be dug, but does not melt.
