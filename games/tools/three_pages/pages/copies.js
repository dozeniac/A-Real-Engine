// Copies of one shape that bring more than a place and a color, and a lens that
// shows what is on the screen so far, whole and only its middle.
import * as THREE from "three";

const scene = new THREE.Scene();
scene.background = new THREE.Color(0x6f8fa8);
const camera = new THREE.PerspectiveCamera(45, innerWidth / innerHeight, 0.1, 100);
camera.position.set(0, 4.5, 9);
camera.lookAt(0, 0.4, 0);
const renderer = new THREE.WebGLRenderer({ antialias: true });
renderer.setSize(innerWidth, innerHeight);
document.body.appendChild(renderer.domElement);
const sun = new THREE.DirectionalLight(0xffffff, 2.5);
sun.position.set(3, 6, 4);
scene.add(sun, new THREE.HemisphereLight(0xffffff, 0x777777, 1.2));
const ground = new THREE.Mesh(new THREE.PlaneGeometry(14, 9).rotateX(-Math.PI / 2), new THREE.MeshStandardMaterial({ color: 0x8a8578, roughness: 0.9 }));
scene.add(ground);

const COLORS = [0xc81e1e, 0xe08a1e, 0x2f9e44, 0x1c7ed6, 0x3a1a0a];
/** Fades each copy by a value of its own. */
function fading(material) {
  material.onBeforeCompile = (shader) => {
    shader.vertexShader = shader.vertexShader.replace("#include <common>", "#include <common>\nattribute float fade;\nvarying float vFade;")
      .replace("#include <begin_vertex>", "#include <begin_vertex>\nvFade = fade;");
    shader.fragmentShader = shader.fragmentShader.replace("#include <common>", "#include <common>\nvarying float vFade;")
      .replace("#include <alphamap_fragment>", "#include <alphamap_fragment>\ndiffuseColor.a *= vFade;");
  };
  return material;
}
function row(geometry, material, z, y = 0.02) {
  const copies = new THREE.InstancedMesh(geometry, material, 8);
  geometry.setAttribute("fade", new THREE.InstancedBufferAttribute(new Float32Array(8), 1));
  // The first picture shows one that is tucked away, as games do to get shaders ready.
  copies.setMatrixAt(0, new THREE.Matrix4().makeScale(0, 0, 0));
  copies.setColorAt(0, new THREE.Color(1, 1, 1));
  copies.count = 1;
  scene.add(copies);
  return () => {
    COLORS.forEach((color, i) => {
      copies.setMatrixAt(i, new THREE.Matrix4().makeRotationY(i).setPosition(i * 2 - 4, y, z));
      copies.setColorAt(i, new THREE.Color(color));
      geometry.attributes.fade.array[i] = 1 - i * 0.12;
    });
    copies.count = COLORS.length;
    copies.instanceMatrix.needsUpdate = copies.instanceColor.needsUpdate = geometry.attributes.fade.needsUpdate = true;
  };
}
const flat = () => new THREE.CircleGeometry(0.8, 24).rotateX(-Math.PI / 2);
const rows = [
  row(flat(), fading(new THREE.MeshStandardMaterial({ roughness: 0.07, transparent: true, depthWrite: false })), 2),
  row(flat(), fading(new THREE.MeshBasicMaterial({ transparent: true, depthWrite: false })), 0),
  row(new THREE.SphereGeometry(0.5, 24, 16), fading(new THREE.MeshStandardMaterial({ roughness: 0.5, transparent: true })), -2, 0.6),
];

// Two lenses on top: the left one shows the middle, larger, the right one all of it.
const top = new THREE.Scene();
const over = new THREE.OrthographicCamera(-1, 1, 1, -1, 0, 1);
const lens = (x, texture) => {
  const mesh = new THREE.Mesh(new THREE.PlaneGeometry(0.5, 0.5 * (innerWidth / innerHeight)), new THREE.ShaderMaterial({
    uniforms: { tScreen: { value: texture } }, depthTest: false, transparent: true,
    vertexShader: "varying vec2 vUv; void main() { vUv = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.); }",
    fragmentShader: `varying vec2 vUv; uniform sampler2D tScreen;
      void main() {
        float r = length(vUv - .5) * 2.;
        gl_FragColor = vec4(texture2D(tScreen, vUv).rgb * (1. - .6 * smoothstep(.8, 1., r)), step(r, 1.));
      }`,
  }));
  mesh.position.set(x, 0.5, 0);
  top.add(mesh);
};
const middle = new THREE.FramebufferTexture(200, 200);
const all = new THREE.FramebufferTexture(innerWidth, innerHeight);
lens(-0.7, middle);
lens(0.7, all);
let pictures = 0;
renderer.setAnimationLoop(() => {
  if (++pictures === 5) rows.forEach((run) => run());
  renderer.render(scene, camera);
  renderer.copyFramebufferToTexture(middle, new THREE.Vector2((innerWidth - 200) / 2, (innerHeight - 200) / 2));
  renderer.copyFramebufferToTexture(all);
  renderer.autoClear = false;
  renderer.render(top, over);
  renderer.autoClear = true;
});
