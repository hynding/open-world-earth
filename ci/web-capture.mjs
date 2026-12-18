// Serves the built browser client, opens it in a WebGPU-capable Chromium tab,
// waits for frames to be drawn and saves a screenshot.
//
//   node ci/web-capture.mjs <dist folder> <output.png> [seconds to wait]
//
// Exits non-zero if the page reports an error or shows its failure message.
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join, normalize } from "node:path";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");

const [folder, output, waitText] = process.argv.slice(2);
if (!folder || !output) {
  console.error("usage: node ci/web-capture.mjs <dist folder> <output.png> [seconds]");
  process.exit(2);
}
const waitSeconds = Number(waitText ?? 20);
const types = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" };

const server = createServer(async (request, response) => {
  const path = normalize(decodeURIComponent(new URL(request.url, "http://localhost").pathname));
  const file = join(folder, path === "/" ? "index.html" : path);
  try {
    const body = await readFile(file);
    response.writeHead(200, { "content-type": types[extname(file)] ?? "application/octet-stream" });
    response.end(body);
  } catch {
    response.writeHead(404);
    response.end();
  }
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const address = `http://127.0.0.1:${server.address().port}/`;

const browser = await chromium.launch({
  args: [
    "--enable-unsafe-webgpu",
    "--enable-features=Vulkan,WebGPU",
    "--use-angle=vulkan",
    "--ignore-gpu-blocklist",
    "--enable-webgpu-developer-features",
  ],
});
const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
const errors = [];
page.on("console", (message) => {
  if (message.type() === "error") errors.push(message.text());
  if (process.env.WEB_CAPTURE_VERBOSE) console.log(`[${message.type()}] ${message.text()}`);
});
page.on("pageerror", (error) => {
  // Bevy leaves the start function by throwing once its loop is scheduled.
  if (!String(error).includes("Using exceptions for control flow")) errors.push(String(error));
});

await page.goto(address);
await page.waitForTimeout(waitSeconds * 1000);
const message = await page.evaluate(() => {
  const element = document.getElementById("message");
  return element && !element.hidden ? element.textContent : "";
});
await page.screenshot({ path: output });
await browser.close();
server.close();

if (message) errors.push(`the page showed: ${message}`);
if (errors.length > 0) {
  console.error(errors.join("\n"));
  process.exit(1);
}
console.log(`saved ${output}`);
