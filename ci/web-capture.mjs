// Serves the built browser client, opens it in a WebGPU-capable Chromium tab,
// waits for the world to be drawn and saves a screenshot.
//
//   node ci/web-capture.mjs <dist folder> <output.png> [options]
//     --query TEXT       the page address's query, such as "view=pier"
//     --tiles FOLDER     a tileset to serve at tiles/ beside the page, or
//                        a pack to serve as tiles.owpk, which the query
//                        then names: "tiles=tiles.owpk"
//     --wait-for TEXT    wait until a console line contains this text
//     --and-for TEXT     and until another line contains this text too
//     --seconds N        how long to wait at most (default 60); with no
//                        --wait-for, how long to wait before the screenshot
//     --size WxH         the page's size in pixels (default 1280x720); a
//                        smaller one is drawn sooner in software
//     --microphone beeps give the page a microphone that hears a beep every
//                        second, without asking
//     --hold-key KEY     once the awaited lines have come, click the page
//                        and hold this key down, such as "w"
//     --until TEXT       and let it go when a console line contains this
//                        text; needs --hold-key, and is waited for as long
//                        again as --seconds
//
// With WEB_CAPTURE_SWIFTSHADER set, the tab is drawn wholly by Chromium's own
// software renderer. Some machines need it: with the system's Vulkan driver
// the page runs there and its pictures come out empty.
//
// Exits non-zero if the page reports an error, the browser refuses a shader or
// anything else of the graphics, the page shows its failure message, or never
// prints the awaited line.
import { createServer } from "node:http";
import { open, readFile } from "node:fs/promises";
import { extname, join, normalize, sep } from "node:path";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");

const [folder, output, ...rest] = process.argv.slice(2);
const options = {
  query: "",
  tiles: "",
  "wait-for": "",
  "and-for": "",
  seconds: "60",
  size: "1280x720",
  microphone: "",
  "hold-key": "",
  until: "",
};
for (let index = 0; index < rest.length; index += 2) {
  const name = rest[index].replace(/^--/, "");
  if (!(name in options) || rest[index + 1] === undefined) {
    console.error(`unknown or incomplete option ${rest[index]}`);
    process.exit(2);
  }
  options[name] = rest[index + 1];
}
if ((options["hold-key"] === "") !== (options.until === "")) {
  console.error("--hold-key and --until go together");
  process.exit(2);
}
const [, width, height] = (/^(\d+)x(\d+)$/.exec(options.size) ?? []).map(Number);
if (!width || !height) {
  console.error("--size is a width and a height, such as 1280x720");
  process.exit(2);
}
if (!["", "beeps"].includes(options.microphone)) {
  console.error("--microphone can only be beeps");
  process.exit(2);
}
if (!folder || !output) {
  console.error("usage: node ci/web-capture.mjs <dist folder> <output.png> [options]");
  process.exit(2);
}
const waitSeconds = Number(options.seconds);
// How long the drawn frame is left to catch up after the awaited line.
const settleSeconds = 4;
// How long the screenshot itself may take.
const screenshotSeconds = 300;
const types = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" };

// How much of a pack the page has asked for.
const packed = { reads: 0, bytes: 0 };

// Answers a request for part of a file with that part alone.
async function sendPart(file, range, response) {
  const handle = await open(file);
  try {
    const { size } = await handle.stat();
    const [, first, last] = /^bytes=(\d+)-(\d*)$/.exec(range) ?? [];
    const start = Number(first);
    const end = last ? Math.min(Number(last), size - 1) : size - 1;
    if (first === undefined || start > end) {
      response.writeHead(416, { "content-range": `bytes */${size}` });
      response.end();
      return;
    }
    const body = Buffer.alloc(end - start + 1);
    await handle.read(body, 0, body.length, start);
    packed.reads += 1;
    packed.bytes += body.length;
    response.writeHead(206, {
      "content-type": "application/octet-stream",
      "content-range": `bytes ${start}-${end}/${size}`,
    });
    response.end(body);
  } finally {
    await handle.close();
  }
}

const server = createServer(async (request, response) => {
  const path = normalize(decodeURIComponent(new URL(request.url, "http://localhost").pathname));
  const tilesPrefix = `${sep}tiles${sep}`;
  let file = join(folder, path === sep ? "index.html" : path);
  if (options.tiles && path.startsWith(tilesPrefix)) {
    file = join(options.tiles, path.slice(tilesPrefix.length));
  }
  if (options.tiles.endsWith(".owpk") && path === `${sep}tiles.owpk`) file = options.tiles;
  try {
    if (request.headers.range) {
      await sendPart(file, request.headers.range, response);
      return;
    }
    const body = await readFile(file);
    response.writeHead(200, { "content-type": types[extname(file)] ?? "application/octet-stream" });
    response.end(body);
  } catch {
    response.writeHead(404);
    response.end();
  }
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const address = `http://127.0.0.1:${server.address().port}/${options.query ? "?" + options.query : ""}`;

const browser = await chromium.launch({
  args: [
    "--enable-unsafe-webgpu",
    "--enable-features=Vulkan,WebGPU",
    ...(process.env.WEB_CAPTURE_SWIFTSHADER
      ? ["--use-angle=swiftshader", "--use-vulkan=swiftshader"]
      : ["--use-angle=vulkan"]),
    "--ignore-gpu-blocklist",
    "--enable-webgpu-developer-features",
    ...(options.microphone
      ? ["--use-fake-device-for-media-stream", "--use-fake-ui-for-media-stream"]
      : []),
  ],
});
const page = await browser.newPage({ viewport: { width, height } });
const errors = [];
const lines = [];
let awaited = options["wait-for"] === "";
let alsoAwaited = options["and-for"] === "";
let reached = options.until === "";
page.on("console", (message) => {
  const text = message.text();
  // A tile that does not exist is a normal 404 at the edge of the tileset.
  if (message.type() === "error" && !text.includes("404")) errors.push(text);
  // What the viewer and the play session say is kept as the run's record.
  if (text.includes("earth_viewer") || text.includes("terrain") || text.startsWith("play: ")) {
    lines.push(text);
  }
  if (text.startsWith("graphics error: ")) errors.push(text);
  if (options["wait-for"] && text.includes(options["wait-for"])) awaited = true;
  if (options["and-for"] && text.includes(options["and-for"])) alsoAwaited = true;
  if (options.until && text.includes(options.until)) reached = true;
  if (process.env.WEB_CAPTURE_VERBOSE) console.log(`[${message.type()}] ${text}`);
});
page.on("pageerror", (error) => {
  // Bevy leaves the start function by throwing once its loop is scheduled.
  if (!String(error).includes("Using exceptions for control flow")) errors.push(String(error));
});

// What the browser says of the graphics it refuses, which it otherwise keeps to itself:
// a shader that the desktop takes may be refused here.
await page.addInitScript(() => {
  if (!globalThis.GPUAdapter) return;
  const askForDevice = GPUAdapter.prototype.requestDevice;
  GPUAdapter.prototype.requestDevice = async function (description) {
    const device = await askForDevice.call(this, description);
    let told = 0;
    device.addEventListener("uncapturederror", ({ error }) => {
      told += 1;
      if (told <= 12) console.error(`graphics error: ${error.message}`);
    });
    const makeModule = device.createShaderModule.bind(device);
    device.createShaderModule = (shader) => {
      const module = makeModule(shader);
      module.getCompilationInfo().then(({ messages }) => {
        for (const { type, lineNum, message } of messages) {
          if (type !== "error") continue;
          const before = shader.code.split("\n").slice(Math.max(0, lineNum - 12), lineNum + 2);
          console.error(`graphics error: shader line ${lineNum}: ${message}\n${before.join("\n")}`);
        }
      });
      return module;
    };
    return device;
  };
});

// What the page shows in place of the world, if it has stopped.
const shown = () =>
  page.evaluate(() => {
    const element = document.getElementById("message");
    return element && !element.hidden ? element.textContent : "";
  });

await page.goto(address);
if (options["wait-for"] || options["and-for"]) {
  const deadline = Date.now() + waitSeconds * 1000;
  while (!(awaited && alsoAwaited) && Date.now() < deadline) {
    await page.waitForTimeout(250);
    // Nothing more comes of a world whose graphics were refused.
    if (errors.length > 0) break;
  }
  await page.waitForTimeout(settleSeconds * 1000);
} else {
  await page.waitForTimeout(waitSeconds * 1000);
}
if (options["hold-key"] && awaited && alsoAwaited) {
  // The keys go to whatever has the focus: the canvas, once clicked.
  await page.mouse.click(width / 2, height / 2);
  await page.keyboard.down(options["hold-key"]);
  const deadline = Date.now() + waitSeconds * 1000;
  while (!reached && Date.now() < deadline) await page.waitForTimeout(250);
  await page.keyboard.up(options["hold-key"]);
  await page.waitForTimeout(settleSeconds * 1000);
}
const message = await shown();
// A software renderer can take many seconds over one heavy frame, and the
// screenshot waits for a frame.
await page.screenshot({ path: output, timeout: screenshotSeconds * 1000 });
await browser.close();
server.close();

for (const line of lines) console.log(line);
if (message) errors.push(`the page showed: ${message}`);
if (!awaited) errors.push(`no console line contained "${options["wait-for"]}" within ${waitSeconds} s`);
if (!alsoAwaited) errors.push(`no console line contained "${options["and-for"]}" within ${waitSeconds} s`);
if (!reached) {
  errors.push(`no console line contained "${options.until}" while ${options["hold-key"]} was held`);
}
if (errors.length > 0) {
  console.error(errors.join("\n"));
  process.exit(1);
}
if (packed.reads > 0) {
  console.log(`pack: ${packed.reads} parts read, ${(packed.bytes / 1e6).toFixed(1)} MB`);
}
console.log(`saved ${output}`);
