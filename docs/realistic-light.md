# Realistic light

Light in a real room comes from everywhere: the sun falls on the floor, the floor
lights the ceiling, and a red wall gives its color to the sofa next to it. Dust in the
air makes beams visible, and the eye gets used to dark corners. This guide shows how to
give your own scenes that look.

![A living room in the afternoon sun. Beams come through three windows onto a leather sofa](https://arealengine.com/img/docs/quiet-room.webp "The sun is the only strong light here. Everything in the shade is lit by what bounces off the floor and the walls.")

The room in these pictures is the demo **Quiet room**. Open the folder `games/quiet_room`
of the source code in the editor to look at all of its settings.

## Bounced light (global illumination)

1. Choose **Create > Light > Bounced light** and put it into the middle of the room.
2. Set **Size** in meters, a little larger than the room, walls included.
3. Press **Bake light**. You can go on working in the meantime.

The engine follows light on its way from surface to surface and remembers what arrives at
every place. That costs next to nothing while the game runs. The result is a file in the
folder `light`, which belongs to the project.

![The editor with the room open and the object Bounced light selected](https://arealengine.com/img/docs/bounced-light-editor.webp "The object Bounced light, its settings, and the button that bakes the light.")

![Light from the sky alone](https://arealengine.com/img/docs/bounced-light-without.webp) ![With bounced light](https://arealengine.com/img/docs/bounced-light-with.webp "The same room. With bounced light, the sun on the floor also lights the walls.")

- **Quick** gives a rough first look in a moment.
- **Spacing** is how far apart the places are at which light is known. Less shows finer
  shade, and takes longer and more memory. A quarter of a meter is good for a room.
- **Strength** makes the bounced light weaker or stronger.
- Light bounces off everything that stands still. Things with physics that move,
  figures and cameras are left out, but they are lit by it like everything else.
- After you moved a wall or changed a lamp, press the button again.

For several rooms use one object each. The camera takes the smallest one that it is in.
Outside, the light of the sky is usually enough.

## Volumetric light

**Volumetric light** in the scene's environment shows the sun and lamps in the air itself:
beams through windows and between trees, and a cone below a street lamp. 1 is a dusty
hall, and 0.2 a clear morning. The beams follow the shadows, so something has to stand in
the way of the light to part it.

![Beams of light through the windows of a room](https://arealengine.com/img/docs/light-beams.webp "Volumetric light, with a few slow particles as dust.")

It needs a sky in the picture and the quality **Bloom**, so it is off on Low.
The first eight lamps show in the air.

## The camera

Under **Post-processing** in the scene's environment:

- **Depth of field** (lens blur) blurs what is nearer or farther than the sharp things. A little of it goes
  a long way: 0.1 to 0.3.
- **Focus distance** is the distance in meters that is sharp. With 0, the camera looks at what is
  in the middle of the picture, as a photographer would.
- **Auto exposure** makes the picture brighter in dark places and darker in the sun, with a
  short delay, as when you come out of a cellar.

![Books, a cup and a bowl on a marble table, with the room behind them out of focus](https://arealengine.com/img/docs/lens-blur.webp "Depth of field pulls the eye to the table.")

## What else makes it look real

- **Real sizes.** A door is 2 meters high, a table 0.4 to 0.75. Light and blur depend on it.
- **Rounded edges.** Nothing real has a perfectly sharp edge. A bevel of a few millimeters
  catches the light.
- **Materials with bumps** and a roughness that changes over the surface. Polished wood is
  about 0.3, plaster 0.9.
- **Few and calm colors.** White walls are gray at about 0.8, never 1.
- **One strong light** and little else.
- **Thin things let light through.** Curtains and leaves glow when the sun is behind them:
  the second number of **Extra** of an ordinary material says how much.

## In code

An assistant uses `light_bake`, and `environment_set` with
`(air_light: 0.8, look: (blur: 0.15, focus: 0.0, adaptation: 0.5))`. From a command line, an
editor built from source finds out the light of a scene with
`cargo run --release -p real_editor -- --light games/quiet_room scenes/main.scene.ron`.
