// A real browser joins a game that a program on this computer hosts.
//   web\build.ps1 coin_party -Package real_demos
//   cargo build -p real_demos --example coin_party
//   node web/party.mjs <the program coin_party> <folder for pictures>
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { inChrome, wait } from "./chrome.mjs";

const [program, pictures] = process.argv.slice(2);
const game = fileURLToPath(new URL("../dist/web/coin_party", import.meta.url));
const port = 8397;
const size = [1280, 720];
// Where the field for the code, the button Join and Leave are.
const code = { x: 640, y: 361 };
const join_ = { x: 640, y: 433 };
const types = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" };

const server = createServer(async (request, response) => {
  const { pathname } = new URL(request.url, "http://localhost");
  try {
    const body = await readFile(join(game, pathname === "/" ? "/index.html" : pathname));
    response.writeHead(200, { "content-type": types[extname(pathname)] ?? (pathname === "/" ? "text/html" : "application/octet-stream") }).end(body);
  } catch {
    response.writeHead(404).end();
  }
}).listen(port, "127.0.0.1");

const host = spawn(program, ["--host", pictures], { stdio: ["ignore", "pipe", "ignore"] });
let said = "";
host.stdout.on("data", (text) => (said += text));
const ended = new Promise((done) => host.on("exit", done));

let bad = await inChrome({ port: 9471, name: "guest", size, pictures }, async ({ send, run, look, problems }) => {
  await send("Page.navigate", { url: `http://localhost:${port}/` });
  for (let tries = 0; tries < 60 && !(await run(`!!document.querySelector("canvas")`)); tries++) await wait(500);
  await wait(6000);
  await look("menu");
  const click = async (at) => {
    for (const type of ["mouseMoved", "mousePressed", "mouseReleased"]) {
      await send("Input.dispatchMouseEvent", { type, ...at, button: "left", clickCount: 1 });
      await wait(150);
    }
  };
  await click(code);
  for (const text of "127.0.0.1") {
    await send("Input.dispatchKeyEvent", { type: "keyDown", key: text, text, code: text === "." ? "Period" : `Digit${text}` });
    await send("Input.dispatchKeyEvent", { type: "keyUp", key: text, code: text === "." ? "Period" : `Digit${text}` });
    await wait(60);
  }
  await look("address");
  await click(join_);
  for (let tries = 0; tries < 40 && !said.includes("joined"); tries++) await wait(500);
  if (!said.includes("joined")) problems.add("the browser did not get in");
  // The scene of the host has to appear first.
  await wait(1000);
  await send("Input.dispatchKeyEvent", { type: "keyDown", key: "a", code: "KeyA", windowsVirtualKeyCode: 65 });
  await wait(700);
  await send("Input.dispatchKeyEvent", { type: "keyUp", key: "a", code: "KeyA" });
  await wait(1500);
  await look("playing");
  await wait(2500);
  // As when somebody closes the tab.
  await send("Page.navigate", { url: "about:blank" });
  await wait(1500);
  if (!said.includes("1 there at the end")) problems.add("the host does not notice that the browser left");
  return "look at the pictures";
});
// The browser is closed now, and its player has to go.
const closed = Date.now();
await Promise.race([ended, wait(60000)]);
console.log(`the host ended ${((Date.now() - closed) / 1000).toFixed(1)} s after the browser`);
host.kill();
server.close();
if (!said.includes("1 there at the end")) bad = 1;
console.log(said.trim());
process.exit(bad ? 1 : 0);
