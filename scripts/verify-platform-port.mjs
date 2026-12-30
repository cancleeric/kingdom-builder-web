#!/usr/bin/env node
import http from 'node:http'
import { readFile } from 'node:fs/promises'
import { extname, join, normalize } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = fileURLToPath(new URL('../rust/web/', import.meta.url))
import { existsSync } from 'node:fs'
import { homedir } from 'node:os'
const pwCandidates = [process.env.PLAYWRIGHT_PATH,
  fileURLToPath(new URL('../../boardgamegroup/node_modules/@playwright/test/index.mjs', import.meta.url)),
  join(homedir(), 'workspace/repos/boardgamegroup/node_modules/@playwright/test/index.mjs')]
const pw = pwCandidates.find(c => c && existsSync(c))
const { chromium } = await import(pw)
const records = []
const types = { '.html': 'text/html', '.mjs': 'text/javascript', '.wasm': 'application/wasm' }
const server = http.createServer(async (req, res) => {
  if (req.url.startsWith('/api/v1/records') && req.method === 'POST') {
    let body = ''
    for await (const chunk of req) body += chunk
    records.push(JSON.parse(body))
    res.writeHead(201, { 'content-type': 'application/json' })
    return res.end(JSON.stringify({ ok: true, duplicate: false }))
  }
  if (req.url.includes('/leaderboard')) {
    res.writeHead(200, { 'content-type': 'application/json' })
    return res.end(JSON.stringify({ entries: records.map((r, i) => ({ rank: i + 1, display_name: 'P', best_score: 1, games: 1, wins: 1 })) }))
  }
  const path = normalize(join(root, req.url === '/' ? 'index.html' : req.url.split('?')[0]))
  try {
    const data = await readFile(path)
    res.writeHead(200, { 'content-type': types[extname(path)] ?? 'application/octet-stream' })
    res.end(data)
  } catch { res.writeHead(404); res.end() }
})
await new Promise(r => server.listen(0, '127.0.0.1', r))
const base = `http://127.0.0.1:${server.address().port}`
let pass = 0, fail = 0
const check = (name, ok, extra = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name} ${extra}`); ok ? pass++ : fail++ }

const browser = await chromium.launch()
const page = await browser.newPage({ viewport: { width: 390, height: 844 } })
const errors = []
page.on('pageerror', e => errors.push(String(e)))
await page.route('**/api/v1/**', route => route.abort())
await page.goto(base + '/')
await page.waitForFunction(() => document.querySelector('#status')?.textContent?.includes('抽一張地形卡'), null, { timeout: 20000 })
let done = false
for (let i = 0; i < 6000 && !done; i++) {
  done = await page.evaluate(() => document.querySelector('#status')?.textContent?.includes('遊戲結束') ?? false)
  if (done) break
  const acted = await page.evaluate(() => {
    const draw = document.querySelector('#draw')
    if (draw && !draw.disabled) { draw.click(); return 'draw' }
    const cell = document.querySelector('#board .valid')
    if (cell) { cell.dispatchEvent(new MouseEvent('click', { bubbles: true })); return 'place' }
    const end = document.querySelector('#endTurn')
    if (end && !end.disabled) { end.click(); return 'end' }
    return ''
  })
  await page.waitForTimeout(acted ? 60 : 500)
}
check('kingdom full game finished', done)
await page.waitForTimeout(800)
const queued = await page.evaluate(() => JSON.parse(localStorage.getItem('kingdom-builder-upload-queue') || '{}'))
check('offline full game queued in shared port', queued.entries?.length === 1, JSON.stringify(queued.entries?.length))
check('queue shape is shared port {entries,done}', Array.isArray(queued.done))
await page.unroute('**/api/v1/**')
await page.reload()
await page.waitForFunction(() => document.querySelector('#turnInfo')?.textContent?.includes('已上傳'), null, { timeout: 15000 }).catch(() => {})
check('record uploaded after reconnect', records.length === 1 && records[0].game_id === 'kingdom-builder', JSON.stringify(records[0]?.game_id))
const after = await page.evaluate(() => JSON.parse(localStorage.getItem('kingdom-builder-upload-queue') || '{}'))
check('queue drained, done recorded', after.entries?.length === 0 && after.done?.length === 1)
check('no page errors', errors.length === 0, errors.join(';').slice(0, 200))
await page.screenshot({ path: process.env.SCREENSHOT ?? 'docs/proof-platform-port.png' }).catch(() => {})
await browser.close()
server.close()
console.log(`\n${pass} PASS / ${fail} FAIL`)
process.exit(fail ? 1 : 0)
