// The copies of an InstancedMesh for shaders that read more of each one than its
// place and color. They become one shape then, because the engine only knows those two.
import { InstancedBufferAttribute, InstancedBufferGeometry } from "./core.js";

/** The matrix of each copy without its last row, and its color, as values of a shape. */
const COPY_ROWS = ["pageCopyX", "pageCopyY", "pageCopyZ"];
const COPY_COLOR = "pageCopyColor";

/** Whether a shader can ask the copies of an object for more than a place and a color. */
export function hasOwnValues(object) {
  if (!object.isInstancedMesh) return false;
  const { attributes } = object.geometry;
  for (const name in attributes) if (attributes[name].isInstancedBufferAttribute) return true;
  return false;
}

/** All copies of an object as one shape, for shaders that read values of their own for each. */
export function copiesAsShape(object) {
  const { geometry, instanceMatrix, instanceColor, count } = object;
  let shape = object._asShape;
  if (shape?.of !== geometry || shape.most !== instanceMatrix.count) {
    shape?.whole.dispose();
    const whole = new InstancedBufferGeometry();
    shape = object._asShape = { of: geometry, most: instanceMatrix.count, whole, version: -1, tint: -1, count: -1 };
    for (const name of COPY_ROWS) whole.setAttribute(name, new InstancedBufferAttribute(new Float32Array(shape.most * 4), 4));
  }
  const { whole } = shape;
  const { attributes } = whole;
  for (const name in geometry.attributes) attributes[name] = geometry.attributes[name];
  Object.assign(whole, { index: geometry.index, drawRange: geometry.drawRange, instanceCount: count });
  if (shape.version !== instanceMatrix.version || shape.count !== count) {
    Object.assign(shape, { version: instanceMatrix.version, count });
    const from = instanceMatrix.array;
    COPY_ROWS.forEach((name, row) => {
      const { array } = attributes[name];
      for (let i = 0; i < count * 4; i++) array[i] = from[i * 4 + row];
      attributes[name].needsUpdate = true;
    });
  }
  // The same numbers under a name of their own, as `color` belongs to the corners.
  if (instanceColor) attributes[COPY_COLOR] = instanceColor;
  return whole;
}

/** What a shader has to begin with to find the copies in such a shape. */
export const copiesInShader = (tinted) => `${COPY_ROWS.map((name) => `attribute vec4 ${name};\n`).join("")}
#define instanceMatrix mat4(${["x", "y", "z", "w"].map((column, i) => `${COPY_ROWS.map((row) => `${row}.${column}`).join()},${i === 3 ? "1.0" : "0.0"}`).join()})
${tinted ? `attribute vec3 ${COPY_COLOR};\n#define instanceColor ${COPY_COLOR}\n` : ""}`;
