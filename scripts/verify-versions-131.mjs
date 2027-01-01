#!/usr/bin/env node
// boardgamegroup #131 切片：三組版號防漂移＋桌機/手機實際操作存證。
import http from 'node:http'
import { readFileSync, existsSync, mkdirSync, rmSync } from 'node:fs'
import { execFileSync } from 'node:child_process'
import { readFile } from 'node:fs/promises'
import { extname, join, normalize } from 'node:path'
import { fileURLToPath } from 'node:url'
import { homedir } from 'node:os'

const root = fileURLToPath(new URL('../rust/web/', import.meta.url))
const proof = fileURLToPath(new URL('../rust/docs/proof-131/', import.meta.url))
mkdirSync(proof, { recursive: true })
let pass = 0, fail = 0
const check = (name, ok, extra = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name} ${extra}`); ok ? pass++ : fail++ }

const cargo = readFileSync(new URL('../rust/crates/kingdom-core/Cargo.toml', import.meta.url), 'utf8')
const html = readFileSync(new URL('../rust/web/index.html', import.meta.url), 'utf8')
check('game version v0.2.7', cargo.includes('version = "0.2.7"') && html.includes('王國建造者 v0.2.7'))
check('core v0.2.83 badge', html.includes('桌遊核心 v0.2.83'))
check('core rev pinned df9d557', cargo.includes('rev = "df9d55754135a797a9b583efe53b4b137f4535fe"'))
check('engine API 1 badge', html.includes('颶風引擎 API 1'))

const pwCandidates = [process.env.PLAYWRIGHT_PATH,
  join(homedir(), 'workspace/repos/boardgamegroup/node_modules/@playwright/test/index.mjs')]
const { chromium } = await import(pwCandidates.find(c => c && existsSync(c)))
const types = { '.html': 'text/html', '.mjs': 'text/javascript', '.wasm': 'application/wasm' }
const server = http.createServer(async (req, res) => {
  const pathname = req.url.split('?')[0]
  const path = normalize(join(root, pathname === '/' ? 'index.html' : pathname))
  try {
    const data = await readFile(path)
    res.writeHead(200, { 'content-type': types[extname(path)] ?? 'application/octet-stream' })
    res.end(data)
  } catch { res.writeHead(404); res.end() }
})
await new Promise(r => server.listen(0, '127.0.0.1', r))
const base = `http://127.0.0.1:${server.address().port}`
const browser = await chromium.launch()

async function play(label, viewport, shot, record) {
  const context = await browser.newContext({ viewport })
  const frames = join(proof, 'frames-131')
  let frameNo = 0
  const snap = async page => { if (record) await page.screenshot({ path: join(frames, `f${String(frameNo++).padStart(3, '0')}.png`) }) }
  if (record) { rmSync(frames, { recursive: true, force: true }); mkdirSync(frames, { recursive: true }) }
  const page = await context.newPage()
  const errors = []
  page.on('pageerror', e => errors.push(String(e)))
  await page.goto(base + '/?seed=131')
  await page.waitForSelector('#draw:not([disabled])', { timeout: 10000 })
  const badge = await page.textContent('#version-badge')
  check(`${label} 三組版號可見`, badge.includes('王國建造者 v0.2.7 · 桌遊核心 v0.2.83 · 颶風引擎 API 1'), badge)
  await snap(page)
  await page.click('#draw')
  await snap(page)
  for (let i = 0; i < 3; i++) {
    await page.waitForSelector('polygon.valid', { timeout: 5000 })
    await page.click('polygon.valid')
    await page.waitForTimeout(200)
    await snap(page)
  }
  await page.waitForSelector('#endTurn:not([disabled])', { timeout: 5000 })
  await page.click('#endTurn')
  await page.waitForSelector('#draw:not([disabled])', { timeout: 15000 })
  const players = await page.textContent('#players')
  check(`${label} 放3間+Bot回合後剩37間`, players.includes('剩37間'), players.slice(0, 80))
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)
  check(`${label} 無橫向溢出`, overflow <= 0, String(overflow))
  check(`${label} 無頁面錯誤`, errors.length === 0, errors.join(';').slice(0, 200))
  await snap(page)
  await page.screenshot({ path: join(proof, shot) })
  await context.close()
  if (record) {
    execFileSync('ffmpeg', ['-y', '-framerate', '1', '-i', join(frames, 'f%03d.png'),
      '-c:v', 'libvpx-vp9', '-pix_fmt', 'yuv420p', '-b:v', '400k', join(proof, 'mobile.webm')],
      { stdio: 'ignore' })
    rmSync(frames, { recursive: true, force: true })
    check(`${label} 錄影 mobile.webm 已組裝`, existsSync(join(proof, 'mobile.webm')))
  }
}
await play('桌機1440', { width: 1440, height: 900 }, 'desktop-badge.png', false)
await play('手機390', { width: 390, height: 844 }, 'mobile-badge.png', true)
await browser.close()
server.close()
console.log(`\n${pass} PASS / ${fail} FAIL`)
console.log(fail ? 'verify-versions-131 FAIL' : 'verify-versions-131 ALL PASS')
process.exit(fail ? 1 : 0)
