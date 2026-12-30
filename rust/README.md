# 王國建造者 Rust 四層版 v0.2.4

平台 boardgamegroup ＞ 遊戲 kingdom-core ＞ 桌遊核心 boardgame-core ＞ 颶風遊戲引擎。
規則全在 `crates/kingdom-core`（翻寫自 kingdom-builder-web `src/core`＋`src/engine`＋`src/ai` 共 10 模組），
`kingdom-wasm` 為薄殼，`web/index.html` 單畫面只投影狀態、送命令。
單人可玩：1 真人＋1–3 Bot（簡單／中等／困難）。終局產 boardgame-core GameRecord JSON，
經平台上傳佇列 SyncQueue 收集（離線先入列，平台未接時保留不丟）。

建置：`cargo test`；wasm：`cargo build -p kingdom-wasm --target wasm32-unknown-unknown --release`，
產物複製為 `web/kingdom_wasm.wasm` 後以靜態站開啟 `web/`。

未做明標：連線（平台房間）、平台註冊上架、颶風引擎 GPU 渲染、React 殼／mapEditor／i18n／LIDS 翻寫、
官方規則對齊（相鄰規則與多張目標卡計分照原碼簡化定義，見 `docs/ANALYSIS-PLAN.md`）。
