// 實際操作驗證：開頁→抽卡→點格放 3 間→結束回合→Bot 自動回合，桌機＋手機截圖。
import { chromium } from "/home/hatch/workspace/repos/boardgamegroup/node_modules/playwright-core/index.mjs";
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join } from "node:path";

const root = new URL("../web/", import.meta.url).pathname;
const types = { ".html": "text/html", ".wasm": "application/wasm" };
const server = createServer(async (req, res) => {
  const name = req.url === "/" ? "index.html" : req.url.slice(1);
  try {
    const body = await readFile(join(root, name));
    res.writeHead(200, { "content-type": types[extname(name)] ?? "application/octet-stream" });
    res.end(body);
  } catch { res.writeHead(404); res.end(); }
});
await new Promise(r => server.listen(0, r));
const url = `http://127.0.0.1:${server.address().port}/`;
const browser = await chromium.launch({
  executablePath: process.env.HOME + "/.cache/ms-playwright/chromium_headless_shell-1259/chrome-headless-shell-linux64/chrome-headless-shell",
});

async function play(viewport, shot) {
  const page = await browser.newPage({ viewport });
  const errors = [];
  page.on("pageerror", e => errors.push(String(e)));
  await page.goto(url);
  await page.waitForSelector("#draw:not([disabled])", { timeout: 10000 });
  await page.click("#draw");
  for (let i = 0; i < 3; i++) {
    await page.waitForSelector("polygon.valid", { timeout: 5000 });
    await page.click("polygon.valid");
    await page.waitForTimeout(150);
  }
  const statusAfterPlace = await page.textContent("#status");
  await page.waitForSelector("#endTurn:not([disabled])", { timeout: 5000 });
  await page.click("#endTurn");
  // Bot 自動回合後回到真人抽卡
  await page.waitForSelector("#draw:not([disabled])", { timeout: 15000 });
  const players = await page.textContent("#players");
  const overflow = await page.evaluate(() => ({
    x: document.documentElement.scrollWidth - innerWidth,
    y: document.documentElement.scrollHeight - innerHeight,
  }));
  await page.screenshot({ path: shot });
  await page.close();
  return { statusAfterPlace, players, overflow, errors };
}

const desktop = await play({ width: 1440, height: 900 },
  new URL("../evidence/kingdom-desktop.png", import.meta.url).pathname);
console.log("desktop", JSON.stringify(desktop));
const mobile = await play({ width: 390, height: 844 },
  new URL("../evidence/kingdom-mobile.png", import.meta.url).pathname);
console.log("mobile", JSON.stringify(mobile));
await browser.close();
server.close();
const ok = !desktop.errors.length && !mobile.errors.length
  && desktop.overflow.x <= 0 && desktop.overflow.y <= 0
  && mobile.overflow.x <= 0 && mobile.overflow.y <= 0
  && desktop.players.includes("剩37間") && mobile.players.includes("剩37間");
console.log(ok ? "E2E PASS" : "E2E FAIL");
process.exit(ok ? 0 : 1);
