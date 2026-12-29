//! 王國建造者遊戲核心（四層：平台 boardgamegroup > 本遊戲 > boardgame-core > 颶風引擎）。
//! 規則翻寫自 kingdom-builder-web src/core + src/engine + src/ai；
//! 記錄走 boardgame-core GameRecord，平台收集經 SyncQueue 上傳佇列，不直耦合。

pub mod board;
pub mod bot;
pub mod game;
pub mod hex;
pub mod location;
pub mod quadrants;
pub mod rules;
pub mod scoring;
pub mod terrain;
pub mod types;

pub use game::{KingdomGame, GAME_ID, GAME_VERSION};
