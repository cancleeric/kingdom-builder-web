//! 對局狀態機（翻寫 src/engine/moves.ts＋adapter.ts setup/勝負）。
//! 終局產 boardgame-core GameRecord 並入 SyncQueue 平台上傳佇列（離線先入列）。
use crate::board::{create_board_for_size, create_modular_board, Board};
use crate::bot::{evaluate_move, select_best_moves, BotContext};
use crate::hex::AxialCoord;
use crate::location::{
    check_tile_acquisition, execute_move_tile, extra_placement_positions, movement_options,
};
use crate::rules::get_valid_placements;
use crate::scoring::{
    calculate_player_score, score_castle, score_objective, select_objective_cards, ObjectiveCard,
};
use crate::terrain::{shuffled_deck, Location, Terrain};
use crate::types::{BoardSize, GameOptions, GamePhase, LocationTile, Player, PlayerConfig, PlayerScore};
use boardgame_core::platform::{OfflinePlatform, SyncQueue};
use boardgame_core::session::{GameResult, GameSession, Outcome, PlayerRef, PlayerScore as RecordScore};
use boardgame_core::Rng;
use std::collections::BTreeSet;

pub const GAME_ID: &str = "kingdom-builder";
pub const GAME_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const SETTLEMENTS_PER_PLAYER: i32 = 40;
const PLAYER_COLORS: [&str; 4] = ["#FF6B6B", "#4ECDC4", "#FFE66D", "#95E1D3"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameError {
    WrongPhase(&'static str),
    InvalidPlacement(AxialCoord),
    NoTile(Location),
    NoActiveTile,
    InvalidTileTarget,
    NothingToUndo,
    GameAlreadyOver,
}
impl std::fmt::Display for GameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for GameError {}

#[derive(Clone)]
struct Snapshot {
    board: Board,
    players: Vec<Player>,
    acquired: BTreeSet<AxialCoord>,
    remaining_placements: i32,
    phase: GamePhase,
    placements_this_turn: Vec<AxialCoord>,
}

pub struct KingdomGame {
    pub board: Board,
    pub players: Vec<Player>,
    pub current_player_index: usize,
    pub phase: GamePhase,
    pub current_terrain: Option<Terrain>,
    pub remaining_placements: i32,
    pub deck: Vec<Terrain>,
    pub acquired_locations: BTreeSet<AxialCoord>,
    pub objective_cards: Vec<ObjectiveCard>,
    pub final_scores: Vec<PlayerScore>,
    pub placements_this_turn: Vec<AxialCoord>,
    pub active_tile: Option<Location>,
    pub tile_move_from: Option<AxialCoord>,
    pub turn_number: u32,
    pub options: GameOptions,
    pub seed: u64,
    rng: Rng,
    undo_stack: Vec<Snapshot>,
    session: GameSession,
    pub upload_queue: SyncQueue,
    pub log: Vec<String>,
}

impl KingdomGame {
    pub fn new(
        seed: u64,
        configs: Vec<PlayerConfig>,
        options: GameOptions,
        started_at_ms: Option<u64>,
    ) -> Self {
        assert!((2..=4).contains(&configs.len()), "2-4 players");
        let mut rng = Rng::new(seed as u32);
        let board = if options.board_size == BoardSize::Large {
            create_modular_board(options.map_seed.unwrap_or(seed))
        } else {
            create_board_for_size(options.board_size)
        };
        let deck = shuffled_deck(&mut rng);
        let objective_cards = select_objective_cards(&mut rng, options.objective_count);
        let players: Vec<Player> = configs
            .iter()
            .enumerate()
            .map(|(i, c)| Player {
                id: (i + 1) as u32,
                name: c.name.clone(),
                color: PLAYER_COLORS[i].into(),
                settlements: Vec::new(),
                remaining_settlements: SETTLEMENTS_PER_PLAYER,
                tiles: Vec::new(),
                is_bot: c.is_bot,
                difficulty: c.difficulty,
            })
            .collect();
        let refs: Vec<PlayerRef> = players
            .iter()
            .enumerate()
            .map(|(i, p)| {
                PlayerRef::new(
                    i as u32,
                    if p.is_bot { format!("bot-{}", p.id) } else { "local".into() },
                    p.name.clone(),
                )
            })
            .collect();
        let variant = format!(
            "{}+objectives{}",
            options.board_size.as_str(),
            options.objective_count
        );
        let session = GameSession::new(
            format!("kingdom-{seed}"),
            GAME_ID,
            GAME_VERSION,
            variant,
            seed,
            refs,
            started_at_ms,
        )
        .expect("valid session");
        Self {
            board,
            players,
            current_player_index: 0,
            phase: GamePhase::DrawCard,
            current_terrain: None,
            remaining_placements: 0,
            deck,
            acquired_locations: BTreeSet::new(),
            objective_cards,
            final_scores: Vec::new(),
            placements_this_turn: Vec::new(),
            active_tile: None,
            tile_move_from: None,
            turn_number: 1,
            options,
            seed,
            rng,
            undo_stack: Vec::new(),
            session,
            upload_queue: SyncQueue::new(),
            log: vec!["開局".into()],
        }
    }

    pub fn current_player(&self) -> &Player {
        &self.players[self.current_player_index]
    }
    fn record(&mut self, kind: &str, payload: String) {
        let seat = self.current_player_index as u32;
        let _ = self.session.record_action(Some(seat), kind, payload);
    }
    fn snapshot(&mut self) {
        if self.options.enable_undo {
            self.undo_stack.push(Snapshot {
                board: self.board.clone(),
                players: self.players.clone(),
                acquired: self.acquired_locations.clone(),
                remaining_placements: self.remaining_placements,
                phase: self.phase,
                placements_this_turn: self.placements_this_turn.clone(),
            });
        }
    }
    pub fn can_undo(&self) -> bool {
        self.options.enable_undo && !self.undo_stack.is_empty()
    }
    pub fn undo(&mut self) -> Result<(), GameError> {
        let snap = self.undo_stack.pop().ok_or(GameError::NothingToUndo)?;
        self.board = snap.board;
        self.players = snap.players;
        self.acquired_locations = snap.acquired;
        self.remaining_placements = snap.remaining_placements;
        self.phase = snap.phase;
        self.placements_this_turn = snap.placements_this_turn;
        self.active_tile = None;
        self.tile_move_from = None;
        self.record("undo", String::new());
        Ok(())
    }

    pub fn valid_placements(&self) -> Vec<AxialCoord> {
        match (self.phase, self.current_terrain) {
            (GamePhase::PlaceSettlements, Some(t)) => {
                get_valid_placements(&self.board, t, &self.placements_this_turn)
            }
            _ => Vec::new(),
        }
    }

    pub fn draw_terrain_card(&mut self) -> Result<Terrain, GameError> {
        if self.phase != GamePhase::DrawCard {
            return Err(GameError::WrongPhase("draw"));
        }
        if self.deck.is_empty() {
            self.deck = shuffled_deck(&mut self.rng);
        }
        let card = self.deck.remove(0);
        self.current_terrain = Some(card);
        self.remaining_placements = 3;
        self.placements_this_turn.clear();
        self.undo_stack.clear();
        self.phase = if get_valid_placements(&self.board, card, &[]).is_empty() {
            GamePhase::EndTurn
        } else {
            GamePhase::PlaceSettlements
        };
        self.record("draw_terrain_card", card.as_str().into());
        self.log.push(format!("{} 抽到 {}", self.current_player().name, card.as_str()));
        Ok(card)
    }

    fn acquire_tiles_at(&mut self, coord: AxialCoord) {
        let gained = check_tile_acquisition(&self.board, coord, &self.acquired_locations);
        for (loc_coord, loc) in gained {
            self.acquired_locations.insert(loc_coord);
            let idx = self.current_player_index;
            self.players[idx].tiles.push(LocationTile { location: loc, used_this_turn: false });
            self.log.push(format!("{} 取得 {} 磚", self.players[idx].name, loc.as_str()));
        }
    }

    fn place_internal(&mut self, coord: AxialCoord) {
        let idx = self.current_player_index;
        let pid = self.players[idx].id;
        self.board.place_settlement(coord, pid);
        self.players[idx].settlements.push(coord);
        self.players[idx].remaining_settlements -= 1;
        self.acquire_tiles_at(coord);
    }

    pub fn place_settlement(&mut self, coord: AxialCoord) -> Result<(), GameError> {
        if self.phase != GamePhase::PlaceSettlements {
            return Err(GameError::WrongPhase("place"));
        }
        if !self.valid_placements().contains(&coord) {
            return Err(GameError::InvalidPlacement(coord));
        }
        self.snapshot();
        self.place_internal(coord);
        self.placements_this_turn.push(coord);
        self.remaining_placements -= 1;
        self.record("place_settlement", coord.key());
        if self.remaining_placements <= 0 || self.valid_placements().is_empty() {
            self.phase = GamePhase::EndTurn;
            self.active_tile = None;
            self.tile_move_from = None;
        }
        Ok(())
    }

    /// 啟用磚：回傳可點目標（放置型＝可放格；移動型＝可選來源聚落）。
    pub fn activate_tile(&mut self, location: Location) -> Result<Vec<AxialCoord>, GameError> {
        let pid = self.current_player().id;
        if !self.current_player().tiles.iter().any(|t| t.location == location && !t.used_this_turn) {
            return Err(GameError::NoTile(location));
        }
        self.active_tile = Some(location);
        self.tile_move_from = None;
        Ok(if location.is_movement() {
            movement_options(location, &self.board, pid, self.current_terrain)
                .into_iter()
                .map(|(from, _)| from)
                .collect()
        } else {
            extra_placement_positions(location, &self.board, pid, self.current_terrain)
        })
    }
    pub fn cancel_tile(&mut self) {
        self.active_tile = None;
        self.tile_move_from = None;
    }
    fn consume_tile(&mut self, location: Location) {
        let idx = self.current_player_index;
        if let Some(tile) = self.players[idx]
            .tiles
            .iter_mut()
            .find(|t| t.location == location && !t.used_this_turn)
        {
            tile.used_this_turn = true;
        }
    }
    pub fn apply_tile_placement(&mut self, coord: AxialCoord) -> Result<(), GameError> {
        let location = self.active_tile.ok_or(GameError::NoActiveTile)?;
        let pid = self.current_player().id;
        let valid = extra_placement_positions(location, &self.board, pid, self.current_terrain);
        if location.is_movement() || !valid.contains(&coord) {
            return Err(GameError::InvalidTileTarget);
        }
        if self.current_player().remaining_settlements <= 0 {
            return Err(GameError::InvalidTileTarget);
        }
        self.snapshot();
        self.consume_tile(location);
        self.place_internal(coord);
        self.record("tile_placement", format!("{}:{}", location.as_str(), coord.key()));
        self.cancel_tile();
        Ok(())
    }
    /// 移動磚選來源，回傳目的地。
    pub fn select_tile_move_source(&mut self, from: AxialCoord) -> Result<Vec<AxialCoord>, GameError> {
        let location = self.active_tile.ok_or(GameError::NoActiveTile)?;
        let pid = self.current_player().id;
        let options = movement_options(location, &self.board, pid, self.current_terrain);
        let dests = options
            .into_iter()
            .find(|(f, _)| *f == from)
            .map(|(_, d)| d)
            .ok_or(GameError::InvalidTileTarget)?;
        self.tile_move_from = Some(from);
        Ok(dests)
    }
    pub fn apply_tile_move(&mut self, to: AxialCoord) -> Result<(), GameError> {
        let location = self.active_tile.ok_or(GameError::NoActiveTile)?;
        let from = self.tile_move_from.ok_or(GameError::NoActiveTile)?;
        let pid = self.current_player().id;
        let dests = crate::location::movement_destinations(
            location, &self.board, from, pid, self.current_terrain,
        );
        if !dests.contains(&to) {
            return Err(GameError::InvalidTileTarget);
        }
        self.snapshot();
        if !execute_move_tile(location, &mut self.board, pid, from, to, self.current_terrain) {
            self.undo_stack.pop();
            return Err(GameError::InvalidTileTarget);
        }
        let idx = self.current_player_index;
        if let Some(slot) = self.players[idx].settlements.iter_mut().find(|s| **s == from) {
            *slot = to;
        }
        self.consume_tile(location);
        self.record("tile_move", format!("{}:{}>{}", location.as_str(), from.key(), to.key()));
        self.cancel_tile();
        // 移動後相鄰地點磚取得（原碼 applyTileMove 未處理，照原碼不取得）
        Ok(())
    }

    pub fn scores(&self) -> Vec<PlayerScore> {
        self.players
            .iter()
            .map(|p| {
                let castle = score_castle(&self.board, p.id);
                let objectives: Vec<_> = self
                    .objective_cards
                    .iter()
                    .map(|c| (*c, score_objective(*c, &self.board, p.id)))
                    .collect();
                PlayerScore {
                    player_id: p.id,
                    castle_score: castle,
                    total_score: castle + objectives.iter().map(|(_, s)| s).sum::<i32>(),
                    objective_scores: objectives,
                }
            })
            .collect()
    }

    pub fn end_turn(&mut self, ended_at_ms: Option<u64>) -> Result<(), GameError> {
        if self.phase != GamePhase::EndTurn {
            return Err(GameError::WrongPhase("end_turn"));
        }
        self.record("end_turn", String::new());
        for p in &mut self.players {
            for t in &mut p.tiles {
                t.used_this_turn = false;
            }
        }
        self.undo_stack.clear();
        self.cancel_tile();
        self.current_terrain = None;
        self.turn_number += 1;
        let board_full = !self
            .board
            .cells
            .iter()
            .any(|c| c.terrain.is_buildable() && c.settlement.is_none());
        let any_empty = self.players.iter().any(|p| p.remaining_settlements <= 0);
        if any_empty || board_full {
            self.phase = GamePhase::GameOver;
            self.final_scores = self.scores();
            self.finish_record(ended_at_ms);
            self.log.push("遊戲結束".into());
        } else {
            self.current_player_index = (self.current_player_index + 1) % self.players.len();
            self.phase = GamePhase::DrawCard;
        }
        Ok(())
    }

    fn finish_record(&mut self, ended_at_ms: Option<u64>) {
        if self.session.is_finished() {
            return;
        }
        let max = self.final_scores.iter().map(|s| s.total_score).max().unwrap_or(0);
        let winners: Vec<u32> = self
            .final_scores
            .iter()
            .enumerate()
            .filter(|(_, s)| s.total_score == max)
            .map(|(i, _)| i as u32)
            .collect();
        let outcome = if winners.len() == 1 { Outcome::Win } else { Outcome::Draw };
        let mut result = GameResult::new(outcome, winners);
        result.scores = self
            .final_scores
            .iter()
            .enumerate()
            .map(|(i, s)| RecordScore { seat: i as u32, score: s.total_score as i64 })
            .collect();
        result.reason = "final_scoring".into();
        if self.session.finish(result, ended_at_ms).is_ok() {
            let record = self.session.record().clone();
            let _ = self.upload_queue.enqueue_record(record, ended_at_ms);
        }
    }

    /// Bot 完整回合：抽卡→放置→用磚（放置型貪婪、移動型只做正收益）→結束。
    pub fn bot_turn(&mut self, ended_at_ms: Option<u64>) -> Result<(), GameError> {
        if self.phase == GamePhase::GameOver {
            return Err(GameError::GameAlreadyOver);
        }
        if self.phase == GamePhase::DrawCard {
            self.draw_terrain_card()?;
        }
        if self.phase == GamePhase::PlaceSettlements {
            let terrain = self.current_terrain.expect("terrain");
            let player = self.current_player().clone();
            let ctx = BotContext {
                objective_cards: self.objective_cards.clone(),
                opponent_ids: self.players.iter().filter(|p| p.id != player.id).map(|p| p.id).collect(),
            };
            let moves = select_best_moves(
                &self.board, terrain, player.id, player.difficulty,
                self.remaining_placements.max(0) as usize, &ctx, &mut self.rng,
            );
            for mv in moves {
                if self.phase != GamePhase::PlaceSettlements {
                    break;
                }
                // Bot 選步以空 placementsThisTurn 起算；逐步套用時若相鄰規則擋下，改選合法格
                if self.valid_placements().contains(&mv) {
                    self.place_settlement(mv)?;
                } else if let Some(&alt) = self.valid_placements().first() {
                    self.place_settlement(alt)?;
                }
            }
            while self.phase == GamePhase::PlaceSettlements {
                match self.valid_placements().first().copied() {
                    Some(c) => self.place_settlement(c)?,
                    None => break,
                }
            }
        }
        self.bot_use_tiles();
        if self.phase == GamePhase::EndTurn {
            self.end_turn(ended_at_ms)?;
        }
        Ok(())
    }

    fn bot_use_tiles(&mut self) {
        loop {
            let player = self.current_player().clone();
            if player.remaining_settlements <= 0 {
                return;
            }
            let mut progressed = false;
            for tile in player.tiles.iter().filter(|t| !t.used_this_turn) {
                let loc = tile.location;
                if loc.is_movement() {
                    let options = movement_options(loc, &self.board, player.id, self.current_terrain);
                    let mut best: Option<(i32, AxialCoord, AxialCoord)> = None;
                    for (from, dests) in &options {
                        for to in dests {
                            let gain = evaluate_move(&self.board, *to, player.id)
                                - evaluate_move(&self.board, *from, player.id);
                            if best.map(|(g, _, _)| gain > g).unwrap_or(true) {
                                best = Some((gain, *from, *to));
                            }
                        }
                    }
                    if let Some((gain, from, to)) = best {
                        if gain > 0
                            && self.activate_tile(loc).is_ok()
                            && self.select_tile_move_source(from).is_ok()
                            && self.apply_tile_move(to).is_ok()
                        {
                            progressed = true;
                            break;
                        }
                        self.cancel_tile();
                    }
                } else if let Ok(targets) = self.activate_tile(loc) {
                    let best = targets.iter().copied().max_by_key(|c| evaluate_move(&self.board, *c, player.id));
                    match best {
                        Some(target) if self.apply_tile_placement(target).is_ok() => {
                            progressed = true;
                            break;
                        }
                        _ => self.cancel_tile(),
                    }
                }
            }
            if !progressed {
                return;
            }
        }
    }

    pub fn record_json(&self) -> String {
        self.session.to_json()
    }
    pub fn queue_json(&self) -> String {
        self.upload_queue.to_json()
    }
    /// 平台未接時 flush 回離線保留（佇列不丟資料）。
    pub fn flush_uploads_offline(&mut self) -> (usize, usize) {
        let report = self.upload_queue.flush(&mut OfflinePlatform, None);
        (report.uploaded, report.remaining)
    }

    pub fn projection_json(&self) -> String {
        let valid: Vec<String> = self.valid_placements().iter().map(|c| format!("[{},{}]", c.q, c.r)).collect();
        let cells: Vec<String> = self.board.cells.iter().map(|c| {
            format!(
                "{{\"q\":{},\"r\":{},\"t\":\"{}\",\"loc\":{},\"s\":{}}}",
                c.coord.q, c.coord.r, c.terrain.as_str(),
                c.location.map(|l| format!("\"{}\"", l.as_str())).unwrap_or_else(|| "null".into()),
                c.settlement.map(|p| p.to_string()).unwrap_or_else(|| "null".into()),
            )
        }).collect();
        let scores = self.scores();
        let players: Vec<String> = self.players.iter().enumerate().map(|(i, p)| {
            let tiles: Vec<String> = p.tiles.iter()
                .map(|t| format!("{{\"loc\":\"{}\",\"used\":{}}}", t.location.as_str(), t.used_this_turn))
                .collect();
            format!(
                "{{\"id\":{},\"name\":\"{}\",\"color\":\"{}\",\"bot\":{},\"difficulty\":\"{}\",\"remaining\":{},\"placed\":{},\"score\":{},\"tiles\":[{}]}}",
                p.id, p.name, p.color, p.is_bot, p.difficulty.as_str(),
                p.remaining_settlements, p.settlements.len(), scores[i].total_score, tiles.join(",")
            )
        }).collect();
        let objectives: Vec<String> = self.objective_cards.iter()
            .map(|c| format!("{{\"id\":\"{}\",\"zh\":\"{}\"}}", c.as_str(), c.zh()))
            .collect();
        let log: Vec<String> = self.log.iter().rev().take(8)
            .map(|l| format!("\"{}\"", l.replace('"', "'")))
            .collect();
        format!(
            "{{\"version\":\"{}\",\"seed\":{},\"width\":{},\"height\":{},\"phase\":\"{}\",\"current\":{},\"terrain\":{},\"remainingPlacements\":{},\"turn\":{},\"deckLeft\":{},\"activeTile\":{},\"canUndo\":{},\"queueLen\":{},\"objectives\":[{}],\"players\":[{}],\"valid\":[{}],\"cells\":[{}],\"log\":[{}]}}",
            GAME_VERSION, self.seed, self.board.width, self.board.height,
            self.phase.as_str(), self.current_player_index,
            self.current_terrain.map(|t| format!("\"{}\"", t.as_str())).unwrap_or_else(|| "null".into()),
            self.remaining_placements, self.turn_number, self.deck.len(),
            self.active_tile.map(|l| format!("\"{}\"", l.as_str())).unwrap_or_else(|| "null".into()),
            self.can_undo(), self.upload_queue.len(),
            objectives.join(","), players.join(","), valid.join(","), cells.join(","), log.join(","),
        )
    }

    pub fn total_score_of(&self, player_id: u32) -> i32 {
        calculate_player_score(&self.board, player_id, &self.objective_cards)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::BotDifficulty;
    fn solo() -> KingdomGame {
        KingdomGame::new(
            42,
            vec![
                PlayerConfig::human("Wang"),
                PlayerConfig::bot("Bot", BotDifficulty::Medium),
            ],
            GameOptions::default(),
            Some(1000),
        )
    }
    #[test]
    fn human_turn_flow_and_undo() {
        let mut g = solo();
        assert_eq!(g.phase, GamePhase::DrawCard);
        g.draw_terrain_card().unwrap();
        assert_eq!(g.phase, GamePhase::PlaceSettlements);
        let first = g.valid_placements()[0];
        g.place_settlement(first).unwrap();
        assert_eq!(g.players[0].remaining_settlements, 39);
        g.undo().unwrap();
        assert_eq!(g.players[0].remaining_settlements, 40);
        while g.phase == GamePhase::PlaceSettlements {
            let c = g.valid_placements()[0];
            g.place_settlement(c).unwrap();
        }
        assert_eq!(g.phase, GamePhase::EndTurn);
        g.end_turn(None).unwrap();
        assert_eq!(g.current_player_index, 1);
        g.bot_turn(None).unwrap();
        assert_eq!(g.current_player_index, 0);
        assert!(g.players[1].settlements.len() >= 3);
    }
    #[test]
    fn illegal_placement_rejected() {
        let mut g = solo();
        g.draw_terrain_card().unwrap();
        let mountain = g.board.cells.iter().find(|c| c.terrain == Terrain::Mountain).unwrap().coord;
        assert!(g.place_settlement(mountain).is_err());
    }
    #[test]
    fn bot_vs_bot_full_game_record_and_queue() {
        let mut g = KingdomGame::new(
            20260101,
            vec![
                PlayerConfig::bot("BotA", BotDifficulty::Medium),
                PlayerConfig::bot("BotB", BotDifficulty::Easy),
            ],
            GameOptions::default(),
            Some(1000),
        );
        let mut guard = 0;
        while g.phase != GamePhase::GameOver && guard < 200 {
            g.bot_turn(Some(2000)).unwrap();
            guard += 1;
        }
        assert_eq!(g.phase, GamePhase::GameOver, "guard {guard}");
        assert_eq!(g.final_scores.len(), 2);
        assert!(g.players.iter().any(|p| p.remaining_settlements <= 0));
        let record = g.record_json();
        assert!(boardgame_core::session::GameRecord::from_json(&record).is_ok());
        assert_eq!(g.upload_queue.len(), 1);
        let (uploaded, remaining) = g.flush_uploads_offline();
        assert_eq!((uploaded, remaining), (0, 1)); // 離線保留不丟
        assert!(g.queue_json().contains("\"kind\":\"record\""));
        assert!(g.projection_json().contains("\"phase\":\"GameOver\""));
    }
}
