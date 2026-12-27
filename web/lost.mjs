// Takes the graphics card away from games in a Chrome of its own, and fails when
// they do not go on afterwards, or do not say so when it goes away for good.
//   node ../a-real-engine-website/tools/serve.mjs, then
//   node web/lost.mjs [address] [folder for pictures] [names of games]
import { inChrome, wait } from "./chrome.mjs";

const [address = "http://localhost:8090", pictures, ...names] = process.argv.slice(2);
let port = 9701;

// Keeps what is needed to take the card away from a page alone.
const spy = `(() => {
  const open = HTMLCanvasElement.prototype.getContext;
  HTMLCanvasElement.prototype.getContext = function (kind, ...more) { const made = open.call(this, kind, ...more); if (kind === "webgl2" && made && this.isConnected) window.__gl = made; return made; };
  const ask = window.GPUAdapter?.prototype.requestDevice;
  if (ask) GPUAdapter.prototype.requestDevice = async function (...how) { return (window.__device = await ask.apply(this, how)); };
})()`;
const takeAway = `(() => {
  if (!window.__gl) return window.__device?.destroy();
  const lose = window.__gl.getExtension("WEBGL_lose_context");
  lose.loseContext();
  setTimeout(() => lose.restoreContext(), 700);
})()`;
const state = `document.documentElement.dataset.lost`;

const check = (game, renderer) => inChrome({ port: String(port++), name: `${game}-${renderer || "webgpu"}`, size: [812, 375], phone: true, pictures }, async ({ send, run, look, problems }) => {
  const until = async (expression, seconds) => {
    const start = Date.now();
    while (!(await run(expression))) {
      if (Date.now() - start > seconds * 1000) return problems.add(`waited ${seconds} s for ${expression}`) && NaN;
      await wait(50);
    }
    return ((Date.now() - start) / 1000).toFixed(1);
  };
  await send("Page.addScriptToEvaluateOnNewDocument", { source: spy });
  await send("Page.navigate", { url: `${address}/play/${game}/${renderer && `?${renderer}`}` });
  await until(`!!document.querySelector("canvas") && !document.querySelector("#status")`, 40);
  await wait(1000);
  const said = [];
  const goesOn = async (how) => {
    const bright = await look(`after ${how}`);
    const drawn = await run(`new Promise((done) => { let n = 0; const start = performance.now(); const next = (now) => now - start < 1000 ? (n++, requestAnimationFrame(next)) : done(n); requestAnimationFrame(next); })`);
    if (bright < 60 || drawn < 10) problems.add(`${how}: brightness ${bright}, ${drawn} pictures a second`);
    if (await run(`!!document.querySelector("#stopped, #away")`)) problems.add(`${how}: the page still says that it is gone`);
  };
  await look("before");
  // What a driver that starts again does to a browser.
  await send("Browser.crashGpuProcess");
  await until(`${state} === "back" || ${state} === "no"`, 5);
  await look("away");
  said.push(`back ${await until(`${state} === "no"`, 30)} s after a crash`);
  await goesOn("a crash");
  await run(takeAway);
  await until(`${state} === "back"`, 5);
  said.push(`${await until(`${state} === "no"`, 30)} s after it was taken away`);
  await goesOn("it was taken away");
  await run(takeAway);
  await until(`${state} === "yes" && !!document.querySelector("#stopped button")`, 10);
  await look("for good");
  said.push("then stops and says so");
  // Whatever the browser wrote about the crash itself is to be expected.
  for (const problem of problems) if (/CONTEXT_LOST|wgpu error|Shader translation error|report it to|context lost|Device was destroyed|device.*lost|external Instance|graphics card|Too many active/i.test(problem)) problems.delete(problem);
  return said.join(", ");
});

const games = names.length ? names : (await (await fetch(`${address}/play/games.txt`)).text()).trim().split("\n").map((line) => line.split(" ")[0]);
let bad = false;
for (const game of games) for (const renderer of ["", "webgl"]) bad = (await check(game, renderer)) || bad;
process.exit(bad ? 1 : 0);
