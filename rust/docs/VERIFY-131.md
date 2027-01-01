# #131 切片驗證：王國建造者 v0.2.7（boardgamegroup #131）

玩家看得到：有。開頁標題列顯示「王國建造者 v0.2.7 · 桌遊核心
v0.2.83 · 颶風引擎 API 1」（手機 390 首屏可見，截圖
docs/proof-131/mobile-badge.png、錄影 docs/proof-131/mobile.webm
實際抽卡放 3 間＋結束回合）。

## 本批做了什麼

- boardgame-core v0.2.6（rev 9bc126a）→ v0.2.83 現行版
  （rev df9d55754135a797a9b583efe53b4b137f4535fe），Cargo.lock 同步。
- 遊戲升版 v0.2.6→v0.2.7（kingdom-core／kingdom-wasm），wasm 重建。
- 三組版號徽章＋防漂移 scripts/verify-versions-131.mjs
  （版號／徽章／core rev／引擎 API＋桌機手機實際操作）。
- 附帶還原遠端 develop 分支：遠端只剩 main（無 rust/），
  以本地 origin/develop 2ce95fb（PR #219 merge）原樣推回，
  未動 main。

## 證據

- cargo test 26 passed。
- verify-versions-131 13/13 ALL PASS（桌機 1440＋手機 390
  抽卡放 3 間剩 37 間、Bot 回合、無溢出、無頁面錯誤＋錄影）。
- verify-platform-port 6/6：離線完整局入共用 PlatformPort
  佇列、重連上傳 kingdom-builder 記錄、佇列排空。
- verify-launch 5/5：同 seed 同版圖（桌機／手機）。

## blocked 明標（#131 不關單）

- 原 repo Rust 5.6%（rs 90,737B／js·ts·mjs 1,524,382B，含
  React 殼／server／mapEditor／i18n 未翻寫、後端耦合未拆）；
  呈現仍 SVG/DOM 投影，非颶風引擎 GPU 渲染。
- iPhone 實機未驗；未公開部署；平台 MOD 包版號對齊另批。
- 只併 develop，main 未動。
