// Tries the browser's side of the microphone in a real browser, without the
// world: Chromium's own test device beeps once a second, and the page hears
// it at the pace of real time. Then a page that is refused the microphone is
// told so.
//
//   node ci/web-microphone.mjs
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");

const script = fileURLToPath(
  new URL("../crates/adapters/earth-platform-web/src/microphone.js", import.meta.url),
);
const server = createServer(async (request, response) => {
  const js = request.url === "/microphone.js";
  response.setHeader("Content-Type", js ? "text/javascript" : "text/html");
  response.end(js ? await readFile(script) : "<!doctype html>");
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const url = `http://localhost:${server.address().port}/`;

/** Listens for some milliseconds in a page of its own. */
async function listen(page, milliseconds) {
  await page.goto(url);
  return page.evaluate(async (milliseconds) => {
    const { Microphone } = await import("/microphone.js");
    const seen = { rate: 0, samples: 0, loudest: 0, why: "", late: 0 };
    let closed = false;
    const microphone = new Microphone(
      (rate) => (seen.rate = rate),
      (samples) => {
        if (closed) seen.late++;
        seen.samples += samples.length;
        for (const one of samples) seen.loudest = Math.max(seen.loudest, Math.abs(one));
      },
      (why) => (seen.why = why),
    );
    const end = Date.now() + 10000;
    while (!seen.rate && !seen.why && Date.now() < end) {
      await new Promise((resolve) => setTimeout(resolve, 20));
    }
    await new Promise((resolve) => setTimeout(resolve, milliseconds));
    closed = true;
    microphone.close();
    await new Promise((resolve) => setTimeout(resolve, 200));
    return seen;
  }, milliseconds);
}

let browser;
try {
  browser = await chromium.launch({
    args: ["--use-fake-device-for-media-stream", "--use-fake-ui-for-media-stream"],
  });
  const heard = await listen(await browser.newPage(), 3000);
  const seconds = heard.samples / heard.rate;
  if (!(seconds > 2 && seconds < 4 && heard.loudest > 0.01) || heard.why || heard.late) {
    throw new Error(`the microphone was heard as ${JSON.stringify(heard)}`);
  }
  await browser.close();
  browser = await chromium.launch({ args: ["--use-fake-device-for-media-stream"] });
  const refused = await listen(await browser.newPage(), 0);
  if (!refused.why || refused.samples) {
    throw new Error(`a refused microphone was heard as ${JSON.stringify(refused)}`);
  }
  console.log(`the browser's microphone is heard (${seconds.toFixed(1)} s), and refused: "${refused.why}"`);
} finally {
  await browser?.close();
  server.close();
}
