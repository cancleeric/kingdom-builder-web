#!/usr/bin/env node
import http from 'node:http'
import { readFile } from 'node:fs/promises'
import { existsSync } from 'node:fs'
import { extname, join, normalize } from 'node:path'
import { fileURLToPath } from 'node:url'
import { homedir } from 'node:os'

const root = fileURLToPath(new URL('../rust/web/', import.meta.url))
const pwCandidates = [process.env.PLAYWRIGHT_PATH,
  fileURLToPath(new URL('../../boardgamegroup/node_modules/@playwright/test/index.mjs', import.meta.url)),
  join(homedir(), 'workspace/repos/boardgamegroup/node_modules/@playwright/test/index.mjs')]
const pw = pwCandidates.find(c => c && existsSync(c))
const { chromium } = await import(pw)
const types = { '.html': 'text/html', '.mjs': 'text/javascript', '.wasm': 'application/wasm' }
const server = http.createServer(async (req, res) => {
  const urlPath = req.url.split('?')[0]
  const path = normalize(join(root, urlPath === '/' ? 'index.html' : urlPath))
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
async function boardAt(query, viewport = { width: 1280, height: 800 }) {
  const page = await browser.newPage({ viewport })
  const errors = []
  page.on('pageerror', e => errors.push(String(e)))
  await page.goto(base + '/' + query)
  await page.waitForFunction(() => document.querySelector('#status')?.textContent?.includes('抽一張地形卡'), null, { timeout: 20000 })
  const board = await page.evaluate(() => [...document.querySelectorAll('#board .cell')].map(c => `${c.dataset.q},${c.dataset.r}:${c.getAttribute('fill')}`).sort().join('|'))
  return { page, board, errors }
}
const a = await boardAt('?seed=42')
const b = await boardAt('?seed=42', { width: 390, height: 844 })
check('same launch seed same board desktop/mobile', a.board === b.board)
const c = await boardAt('?seed=43')
check('different launch seed different board', a.board !== c.board)
const bad = await boardAt('?seed=x')
check('bad seed still loads', bad.board.length > 0 && bad.errors.length === 0, bad.errors.join(';'))
const evil = await boardAt('?evil=1')
check('unknown launch key still loads', evil.board.length > 0 && evil.errors.length === 0, evil.errors.join(';'))
check('no page errors seeded', a.errors.length === 0 && b.errors.length === 0)
await b.page.screenshot({ path: process.env.SCREENSHOT ?? 'docs/proof-launch.png' })
await browser.close()
server.close()
console.log(`\n${pass} PASS / ${fail} FAIL`)
process.exit(fail ? 1 : 0)
