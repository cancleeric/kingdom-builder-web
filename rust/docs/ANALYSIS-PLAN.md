# 王國建造者 Rust 翻寫＋平台四層化（2026-12-30）

## 分析（開工前盤點）
- repo `cancleeric/kingdom-builder-web`（公開），只有 main、無 develop；本批建 develop＋feat 分支，只併 develop，main／生產不動。
- 現況 0% Rust：React+TS+Vite+Pixi 前端、Zustand store（gameStore 1,142 行）、server/ WebSocket 連線、mapEditor、multiplayer、i18n、auth(LIDS)。
- 規則層已分離：`src/core/` 7 模組（hex 151／terrain 133／quadrants 378／board 550／rules 139／location 488／scoring 355 行）＋`src/engine/`（types 114／moves 786／adapter 296，純函式 moves）＋`src/ai/botPlayer.ts` 481 行（easy 隨機／medium 策略貪婪／hard alpha-beta）＋`src/types/index.ts` 148 行。合計規則面約 4,019 行，適合整包翻 Rust core；React 殼、server 連線、mapEditor 本批不刪不翻（連線走平台房間為後續）。

## 忠實翻寫與已知分歧（不自行改規則，明標待 Wang 裁定）
1. 相鄰規則：原碼 `rules.ts` 為變體——每回合第 1 間任意放同地形格，第 2／3 間須相鄰「本回合已放」格（無相鄰格時 fallback 任意）。官方規則是相鄰自己任一既有聚落（能相鄰必須相鄰）。本批照原碼翻，官方化另開單。
2. 目標卡計分：原碼多張為簡化定義（Fisherman 每個臨水連通群 2 分、Farmers 最大象限格數、Merchants 聚落所佔地形種類數、Lords 每有聚落象限 3 分、Citizens 與城堡分重複計算、Workers 相鄰地點格 1 分），與官方逐卡定義不同。照原碼翻並逐卡標註。
3. 地點磚取得：原碼每個地點格全場只發 1 張（官方每地點 2 張）。照原碼。
4. 終局：原碼任一玩家聚落用完即在該回合 endTurn 直接 GameOver（官方打完該輪）。照原碼。
5. adapter.ts 計分 placeholder（castleScore 恆 0）為未完成碼，Rust 版直接算正確 breakdown，不複製 placeholder。
6. 地形牌庫 5 種×5 張＝25 張、每人 40 聚落、2–4 人、目標卡抽 3 張：照原碼（adapter 寫死 3 張 placeholder，Rust 版照 scoring.selectObjectiveCards 隨機抽）。

## 四層對照
1. 平台 boardgamegroup：註冊／launch／記錄／排行榜——core 以 boardgame-core `GameSession/GameRecord`＋`SyncQueue`（平台上傳佇列，離線先入列）接，不直耦合 API。
2. 遊戲層：`kingdom-core` 全部規則＋狀態＋Bot。
3. 桌遊核心 boardgame-core v0.2.6（rev 9bc126a）：Rng、session/record、platform 佇列。
4. 颶風引擎：渲染／UI 系統；本批 web 薄殼只投影狀態送命令（HUD 內容在遊戲層），引擎 GPU 場景接線為後續切片，明標未做。

## 計劃（本批分母）
1. 規則 10 模組逐一翻 Rust＋測試：hex／terrain／quadrants（8 模板）／board（模組化 20×20＋尺寸版）／rules／location（8 磚能力）／scoring（城堡＋10 目標卡）／types／game（engine moves＋adapter setup／勝負）／bot（easy／medium／hard）。
2. `kingdom-wasm` 薄殼：開局（種子＋Bot 數）→命令（抽卡／放置／磚能力／結束回合／Bot 回合）→狀態投影 JSON；終局產 GameRecord JSON 並入平台上傳佇列（佇列 JSON 可匯出）。
3. `rust/web/index.html` 單畫面薄殼（100dvh 不捲動、六角格 SVG 投影、可放格高亮、點格放置、Bot 自動補位）實際操作驗證（桌機＋手機截圖自看）。
4. 單人可玩：1 真人＋1–3 Bot；Bot 全自動回合（含磚能力）。
5. 版號 0.1.0→0.2.0，PR 只併 develop（無 develop 先建），main／生產不動。
6. 未做明標：React 殼與 server 連線未翻（平台房間／即時同步後續）、mapEditor／multiplayer／i18n／LIDS 未翻、颶風引擎 GPU 渲染未接、平台註冊上架待平台批、官方規則對齊（相鄰／目標卡／地點磚張數／終局輪）待 Wang 裁定另開單。

## 執行風險檢查阻擋（2026-12-30）
clone 後系統對該 repo 內容觸發執行風險檢查：不得執行／建置／測試其程式、不得在其中跑 git／套件指令，只能唯讀閱讀文字。故本批先在獨立 staging 目錄新寫 Rust（不執行原 repo 任何程式），驗證完成後，整合進 repo（建 develop／feat 分支、PR 併 develop）需 Wang 明示放行才進行。
