// The light in surroundings that pages bake from a small scene. The engine wants
// three colors for them: from above, from the horizon and from below.
import { Color, SRGBColorSpace, Vector3 } from "./math.js";
import { Raycaster } from "./core.js";

/** How high the looks of each ring go up, in degrees, and how many go around. */
const RINGS = { above: [35, 65, 90], middle: [-10, 12], below: [-90, -65, -35] };
const LOOKS = 10;
/** Small lamps at the horizon would light up all of it, as one color stands for the whole ring. */
const BRIGHTEST_AT_HORIZON = 1;
/** What things without a light of their own give back, as nobody reckons the lamps here. */
const LIT = 0.5;

/** The color of an image at a place, if it can be read. */
function pixelOf(texture, uv) {
  const { image } = texture;
  if (!uv || !image?.width) return new Color(1, 1, 1);
  const wrap = (at) => at - Math.floor(at);
  const [u, v] = [wrap(uv.x), wrap(texture.flipY === false ? uv.y : 1 - uv.y)];
  const [x, y] = [Math.min(image.width - 1, Math.floor(u * image.width)), Math.min(image.height - 1, Math.floor(v * image.height))];
  const pixels = image.getContext?.("2d")?.getImageData(x, y, 1, 1).data;
  if (!pixels) return new Color(1, 1, 1);
  const color = new Color(pixels[0] / 255, pixels[1] / 255, pixels[2] / 255);
  return texture.colorSpace === SRGBColorSpace ? color.convertSRGBToLinear() : color;
}

function colorOf({ object, uv }) {
  const material = Array.isArray(object.material) ? object.material[0] : object.material;
  const color = material.color?.clone() ?? new Color(1, 1, 1);
  if (material.map) color.multiply(pixelOf(material.map, uv));
  if (!material.isMeshBasicMaterial) color.multiplyScalar(LIT);
  if (material.emissive) color.add(material.emissive.clone().multiplyScalar(material.emissiveIntensity ?? 1));
  return color;
}

/** Looks around in a scene from its middle. */
export function lightAround(scene) {
  if (scene._around) return null;
  scene.updateMatrixWorld(true);
  const behind = scene.background?.isColor ? scene.background : new Color(0, 0, 0);
  const ray = new Raycaster();
  const middle = new Vector3();
  const rings = {};
  for (const name in RINGS) {
    const sum = new Color(0, 0, 0);
    let count = 0;
    for (const high of RINGS[name]) {
      const up = (high * Math.PI) / 180;
      const weight = Math.max(0.1, Math.cos(up));
      for (let i = 0; i < LOOKS; i++) {
        const turn = ((i + 0.5) / LOOKS) * Math.PI * 2;
        ray.set(middle, new Vector3(Math.cos(turn) * Math.cos(up), Math.sin(up), Math.sin(turn) * Math.cos(up)));
        const [hit] = ray.intersectObjects(scene.children);
        const color = hit ? colorOf(hit) : behind.clone();
        const most = Math.max(color.r, color.g, color.b);
        if (name === "middle" && most > BRIGHTEST_AT_HORIZON) color.multiplyScalar(BRIGHTEST_AT_HORIZON / most);
        sum.add(color.multiplyScalar(weight));
        count += weight;
      }
    }
    rings[name] = sum.multiplyScalar(1 / count);
  }
  return rings;
}
