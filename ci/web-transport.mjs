// Tries the browser's side of WebTransport against the desktop's server, in
// a real browser and without the world: messages of every size there and
// back, a wrong certificate, and last words before being put out.
//
//   node ci/web-transport.mjs ECHO_PROGRAM
//
// ECHO_PROGRAM is the built example `echo` of earth-net-webtransport.
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");

const script = fileURLToPath(
  new URL("../crates/adapters/earth-platform-web/src/web_transport.js", import.meta.url),
);
const echo = spawn(process.argv[2], { stdio: ["ignore", "pipe", "inherit"] });
let browser;
let page_server;
try {
  const address = await new Promise((resolve, reject) => {
    let said = "";
    echo.on("error", reject);
    echo.on("exit", () => reject(new Error("the echo server stopped")));
    echo.stdout.on("data", (data) => {
      said += data;
      if (said.includes("\n")) resolve(said.trim());
    });
  });
  page_server = createServer(async (request, response) => {
    const js = request.url === "/web_transport.js";
    response.setHeader("Content-Type", js ? "text/javascript" : "text/html");
    response.end(js ? await readFile(script) : "<!doctype html>");
  });
  await new Promise((resolve) => page_server.listen(0, "127.0.0.1", resolve));
  browser = await chromium.launch();
  const page = await browser.newPage();
  await page.goto(`http://localhost:${page_server.address().port}/`);
  const problems = await page.evaluate(async (address) => {
    const { TransportSession, webTransportIsHere } = await import("/web_transport.js");
    if (!webTransportIsHere()) return ["this browser has no WebTransport"];
    const [url, digits] = address.split("#sha256=");
    const hash = Uint8Array.from(digits.match(/../g), (pair) => parseInt(pair, 16));
    const problems = [];
    // A session whose news is kept, and a way to wait for some of it.
    const join = (hash) => {
      const news = [];
      let wake = () => {};
      const add = (...one) => (news.push(one), wake());
      const session = new TransportSession(
        url,
        hash,
        () => add("opened"),
        (bytes, reliable) => add("arrived", bytes, reliable),
        (why) => add("closed", why),
      );
      const until = async (count) => {
        const end = Date.now() + 10000;
        while (news.length < count && Date.now() < end) {
          await new Promise((resolve) => ((wake = resolve), setTimeout(resolve, 200)));
        }
      };
      return { session, news, until };
    };
    const { session, news, until } = join(hash);
    await until(1);
    if (news[0]?.[0] !== "opened") return [`not opened: ${news}`];
    // Reliable ones come back in order.
    news.length = 0;
    const sizes = [0, 1, 1000, 70000, 1024 * 1024, 3];
    for (const size of sizes) session.send(new Uint8Array(size).fill(size % 251), true);
    await until(sizes.length);
    const back = news.map(([, bytes, reliable]) => [bytes.length, reliable]);
    if (JSON.stringify(back) !== JSON.stringify(sizes.map((size) => [size, true]))) {
      problems.push(`reliable messages came back as ${JSON.stringify(back)}`);
    }
    if (news.some(([, bytes]) => bytes.some((byte) => byte !== bytes.length % 251))) {
      problems.push("a reliable message was altered");
    }
    // Unreliable ones go as datagrams or, too large for that, by themselves.
    for (const size of [0, 100, 1000, 5000, 300000]) {
      news.length = 0;
      session.send(new Uint8Array(size).fill(7), false);
      await until(1);
      if (news[0]?.[1]?.length !== size || news[0][2] !== false) {
        problems.push(`an unreliable message of ${size} bytes came back as ${news[0]}`);
      }
    }
    // Whoever is put out still hears why.
    news.length = 0;
    session.send(new TextEncoder().encode("bye"), true);
    await until(2);
    if (news[0]?.[1]?.length !== 100000 || news[1]?.[0] !== "closed") {
      problems.push(`put out: ${news.map(([what, about]) => [what, about?.length])}`);
    }
    // Another certificate is not believed.
    const wrong = join(new Uint8Array(32).fill(9));
    await wrong.until(1);
    if (wrong.news[0]?.[0] !== "closed") problems.push(`wrong certificate: ${wrong.news}`);
    return problems;
  }, address);
  if (problems.length > 0) throw new Error(problems.join("\n"));
  console.log("the browser and the server understand each other over WebTransport");
} finally {
  await browser?.close();
  page_server?.close();
  echo.removeAllListeners("exit");
  echo.kill();
}
