# Textures

The texture generator draws textures for ground, walls and floors: grass, dirt, sand, snow,
ice, lava, bricks, stone, planks, tiles and more. You pick a kind, change it until it fits
your game, and save it. No other program is needed, and the images are yours to use
in any game.

![Balls with grass, dirt, bricks, ice, lava, planks and other textures](https://arealengine.com/img/docs/texture-kinds.webp "Built-in kinds in the realistic look.")

## Make a texture

1. In the **Assets** tab, choose **Add > New texture…**. You can also select a material and press
   **Texture generator…** in the Inspector.
2. Pick a kind on the left and a look on the right.
3. Change the settings below it. The preview follows while you drag.
4. Give it a name and press **Save**. If an object is selected, **Put on** saves it and puts
   it on that object.

![The texture generator with mossy stone blocks on a ball](https://arealengine.com/img/docs/texture-window.webp "Stone blocks with moss in the gaps.")

The preview shows the texture on a ball, repeated side by side (**Tiled**), or as separate
images (**Maps**). Drag over the ball to turn the light, which shows how deep the
bumps are. Every texture repeats without a visible seam.

Below the preview are **Variations**: the same settings with another random start (seed).
Click one that you like better.

## Looks

![The same bricks in every look](https://arealengine.com/img/docs/texture-looks.webp "One kind in every look.")

- **Realistic**: fine detail, as in a photo.
- **Stylized**: painted, with larger shapes.
- **Low poly**: flat faces and few colors.
- **Pixel art**: a small image with hard pixels.

## Settings

- **Density** is how many bricks, stones or planks lie side by side in the image.
- **Gaps** makes the joints between them wider.
- **Relief** makes bumps higher, and **Wear** adds cracks, chips and stains.
- **Gloss** goes from dry to polished or wet.
- **Emission** is how bright lava shines.
- Under **Colors**, each kind has three colors with names, such as bricks, other bricks and
  mortar. **Variation** is how much the color differs from part to part.
- **Cover** puts moss, snow, dirt, sand, water or plaster on top. Moss grows in the gaps first, snow lies on
  what is high, water fills what is low, and plaster has fallen off in places.
- **Resolution** is the size of the images in pixels. **Real width** is how many meters of
  ground or wall one image covers.

![A cobbled floor, a brick wall, a wooden box, a ball of lava and a block of ice](https://arealengine.com/img/docs/texture-scene.webp "Put on objects, each repeated to its real size.")

**Put on** repeats the texture so that bricks keep their real size on a large wall. You can
change that yourself with **Repeat** in the material.

## What is saved

| File | What it is |
| --- | --- |
| `textures/Bricks.texture.ron` | The settings (recipe), to change it later |
| `images/Bricks.png` | The color, without light or shadows in it |
| `images/Bricks_normal.png` | The normal map: which way each bump faces |
| `images/Bricks_surface.png` | Ambient occlusion in red, roughness in green, metallic in blue |
| `images/Bricks_height.png` | The height map, for depth close up (parallax). Not for pixel art |
| `images/Lava_glow.png` | The emission map. Only for lava |
| `materials/Bricks.material.ron` | A material that uses all of them |

To change a texture, double-click it in the **Assets** tab. All objects with its material
follow when you save. If you painted over an image in another program, the editor asks
before it replaces that. Exported games contain the images and the material, not the
settings.

## With an assistant

An assistant uses `texture_get` to list all kinds and `texture_set` to make or change a
texture and put it on objects. It gets a picture of the result. Ask for
"an old brick wall with moss, in pixel art", for example.
