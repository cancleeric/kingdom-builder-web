//! 玩家／階段／選項型別（翻寫 src/types/index.ts 規則相關部分）。
use crate::hex::AxialCoord;
use crate::scoring::ObjectiveCard;
use crate::terrain::Location;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BotDifficulty {
    Easy,
    Medium,
    Hard,
    Normal, // legacy alias → Medium
}
impl BotDifficulty {
    pub fn normalized(&self) -> Self {
        if *self == BotDifficulty::Normal { BotDifficulty::Medium } else { *self }
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            BotDifficulty::Easy => "easy",
            BotDifficulty::Medium => "medium",
            BotDifficulty::Hard => "hard",
            BotDifficulty::Normal => "normal",
        }
    }
}

#[derive(Debug, Clone)]
pub struct PlayerConfig {
    pub name: String,
    pub is_bot: bool,
    pub difficulty: BotDifficulty,
}
impl PlayerConfig {
    pub fn human(name: &str) -> Self {
        Self { name: name.into(), is_bot: false, difficulty: BotDifficulty::Medium }
    }
    pub fn bot(name: &str, difficulty: BotDifficulty) -> Self {
        Self { name: name.into(), is_bot: true, difficulty }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocationTile {
    pub location: Location,
    pub used_this_turn: bool,
}

#[derive(Debug, Clone)]
pub struct Player {
    pub id: u32,
    pub name: String,
    pub color: String,
    pub settlements: Vec<AxialCoord>,
    pub remaining_settlements: i32,
    pub tiles: Vec<LocationTile>,
    pub is_bot: bool,
    pub difficulty: BotDifficulty,
}

#[derive(Debug, Clone)]
pub struct PlayerScore {
    pub player_id: u32,
    pub castle_score: i32,
    pub objective_scores: Vec<(ObjectiveCard, i32)>,
    pub total_score: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GamePhase {
    Setup,
    DrawCard,
    PlaceSettlements,
    EndTurn,
    GameOver,
}
impl GamePhase {
    pub fn as_str(&self) -> &'static str {
        match self {
            GamePhase::Setup => "Setup",
            GamePhase::DrawCard => "DrawCard",
            GamePhase::PlaceSettlements => "PlaceSettlements",
            GamePhase::EndTurn => "EndTurn",
            GamePhase::GameOver => "GameOver",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoardSize {
    Small,
    Medium,
    Large,
}
impl BoardSize {
    pub fn dimension(&self) -> i32 {
        match self {
            BoardSize::Small => 12,
            BoardSize::Medium => 16,
            BoardSize::Large => 20,
        }
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            BoardSize::Small => "small",
            BoardSize::Medium => "medium",
            BoardSize::Large => "large",
        }
    }
}

#[derive(Debug, Clone)]
pub struct GameOptions {
    pub board_size: BoardSize,
    pub objective_count: usize,
    pub enable_undo: bool,
    pub map_seed: Option<u64>,
}
impl Default for GameOptions {
    fn default() -> Self {
        Self { board_size: BoardSize::Large, objective_count: 3, enable_undo: true, map_seed: None }
    }
}
