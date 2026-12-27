// Plays the small game about fields for objects and events in a Chrome of its
// own, with WebGPU and with WebGL, and presses its button. The pictures show
// what the scripts of every language heard.
//   real_editor --shot <folder> "fields web", then
//   node web/fields.mjs <folder>/web <folder for pictures>
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join } from "node:path";
import { inChrome, wait } from "./chrome.mjs";

const [game, pictures] = process.argv.slice(2);
const port = 8397;
const chromePort = 9461;
const size = [1280, 720];
// The middle of the button "Tell all".
const button = { x: 150, y: 372, button: "left", clickCount: 1 };
const types = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" };

const server = createServer(async (request, response) => {
  const { pathname } = new URL(request.url, "http://localhost");
  const file = pathname === "/" ? "/index.html" : pathname;
  try {
    const body = await readFile(join(game, file));
    response.writeHead(200, { "content-type": types[extname(file)] ?? "application/octet-stream" }).end(body);
  } catch {
    response.writeHead(404).end();
  }
}).listen(port, "127.0.0.1");

let bad = 0;
for (const [index, renderer] of ["webgpu", "webgl"].entries()) {
  bad += await inChrome({ port: chromePort + index, name: renderer, size, pictures }, async ({ send, run, look, problems }) => {
    await send("Page.navigate", { url: `http://localhost:${port}/?${renderer}` });
    for (let tries = 0; tries < 60 && !(await run(`!!document.querySelector("canvas")`)); tries++) await wait(500);
    await wait(5000);
    let bright = await look("start");
    for (let tries = 0; bright < 60 && tries < 15; tries++) await wait(1000).then(async () => (bright = await look("start")));
    if (bright < 60) problems.add("the picture is black");
    const mouse = (type) => send("Input.dispatchMouseEvent", { type, ...button });
    await mouse("mouseMoved");
    await wait(300);
    await mouse("mousePressed");
    await wait(150);
    await mouse("mouseReleased");
    await wait(800);
    await look("pressed");
    return "look at the pictures";
  });
}
server.close();
process.exit(bad ? 1 : 0);
