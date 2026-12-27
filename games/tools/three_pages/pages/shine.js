// Shiny and bumpy things in surroundings that a page bakes from a small scene:
// a sky from light to dark with bright panels, as many games do it.
import * as THREE from "three";

const scene = new THREE.Scene();
scene.background = new THREE.Color(0x6f8fa8);
const camera = new THREE.PerspectiveCamera(45, innerWidth / innerHeight, 0.1, 100);
camera.position.set(0, 1.7, 8);
camera.lookAt(0, 0.8, 0);
const renderer = new THREE.WebGLRenderer({ antialias: true });
renderer.setSize(innerWidth, innerHeight);
document.body.appendChild(renderer.domElement);

function paint(size, draw) {
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = size;
  draw(canvas.getContext("2d"), size);
  return canvas;
}
function bake() {
  const around = new THREE.Scene();
  const sky = new THREE.CanvasTexture(paint(64, (c, size) => {
    const colors = c.createLinearGradient(0, 0, 0, size);
    colors.addColorStop(0, "#bcd8ee");
    colors.addColorStop(1, "#3a3028");
    c.fillStyle = colors;
    c.fillRect(0, 0, size, size);
  }));
  sky.colorSpace = THREE.SRGBColorSpace;
  around.add(new THREE.Mesh(new THREE.SphereGeometry(50, 16, 12), new THREE.MeshBasicMaterial({ map: sky, side: THREE.BackSide })));
  const bright = new THREE.MeshBasicMaterial({ color: new THREE.Color(0xffffff).multiplyScalar(6) });
  for (const [x, y, z, w, h, d] of [[0, 26, 0, 30, 1, 14], [28, 8, -10, 1, 16, 22]]) {
    const panel = new THREE.Mesh(new THREE.BoxGeometry(w, h, d), bright);
    panel.position.set(x, y, z);
    around.add(panel);
  }
  return new THREE.PMREMGenerator(renderer).fromScene(around, 0.03).texture;
}
scene.environment = bake();
const sun = new THREE.DirectionalLight(0xffffff, 2);
sun.position.set(3, 6, 4);
scene.add(sun);

/** Waves as a normal map, reckoned from heights as pages do it. */
const bumps = new THREE.CanvasTexture(paint(256, (c, size) => {
  const height = (x, y) => 0.5 + 0.25 * Math.sin((x / size) * Math.PI * 16) + 0.25 * Math.sin((y / size) * Math.PI * 12);
  const image = c.createImageData(size, size);
  for (let y = 0; y < size; y++) for (let x = 0; x < size; x++) {
    const [dx, dy] = [(height(x - 1, y) - height(x + 1, y)) * 3, (height(x, y + 1) - height(x, y - 1)) * 3];
    const long = Math.hypot(dx, dy, 1);
    image.data.set([(dx / long + 1) * 127.5, (dy / long + 1) * 127.5, (1 / long + 1) * 127.5, 255], (y * size + x) * 4);
  }
  c.putImageData(image, 0, 0);
}));
bumps.wrapS = bumps.wrapT = THREE.RepeatWrapping;
const ground = new THREE.Mesh(new THREE.PlaneGeometry(16, 10).rotateX(-Math.PI / 2), new THREE.MeshStandardMaterial({ color: 0x55524c, roughness: 0.9 }));
scene.add(ground);
const small = new THREE.Vector2(0.1, 0.1);
const kinds = [
  { color: 0x170c07, roughness: 0.07 }, { color: 0x170c07, roughness: 0.07, normalMap: bumps, normalScale: small },
  { color: 0x9a2020, roughness: 0.5, normalMap: bumps }, { color: 0xcfd4d8, roughness: 0.25, metalness: 1 }, { color: 0xe0c060, roughness: 0.6, metalness: 0.5, normalMap: bumps, normalScale: small },
];
kinds.forEach((kind, i) => {
  const x = i * 1.9 - 3.8;
  const material = new THREE.MeshStandardMaterial(kind);
  const pool = new THREE.Mesh(new THREE.CircleGeometry(0.85, 24).rotateX(-Math.PI / 2), material);
  pool.position.set(x, 0.02, 2.6);
  const ball = new THREE.Mesh(new THREE.SphereGeometry(0.7, 32, 24), material);
  ball.position.set(x, 0.75, 0.6);
  const box = new THREE.Mesh(new THREE.BoxGeometry(1.4, 1.4, 1), material);
  box.position.set(x, 2.4, -1);
  scene.add(pool, ball, box);
});
renderer.setAnimationLoop(() => renderer.render(scene, camera));
