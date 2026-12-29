//! Bot（翻寫 src/ai/botPlayer.ts：easy 隨機／medium 策略貪婪／hard alpha-beta）。
//! 原碼用 Math.random，Rust 版改吃 boardgame-core Rng 決定性（同種子可重播）。
use crate::board::Board;
use crate::hex::{hex_neighbors, AxialCoord};
use crate::rules::get_valid_placements;
use crate::scoring::{calculate_player_score, score_castle, ObjectiveCard};
use crate::terrain::{Location, Terrain};
use crate::types::BotDifficulty;
use boardgame_core::Rng;

const MEDIUM_CANDIDATE_LIMIT: usize = 10;
const HARD_CANDIDATE_LIMIT: usize = 8;
const HARD_OPPONENT_CANDIDATE_LIMIT: usize = 6;

#[derive(Debug, Clone, Default)]
pub struct BotContext {
    pub objective_cards: Vec<ObjectiveCard>,
    pub opponent_ids: Vec<u32>,
}

/// legacy 啟發：相鄰城堡 +3／地點 +2／自己聚落 +1。
pub fn evaluate_move(board: &Board, coord: AxialCoord, player_id: u32) -> i32 {
    let mut score = 0;
    for n in hex_neighbors(coord) {
        if let Some(cell) = board.get_cell(n) {
            match cell.location {
                Some(Location::Castle) => score += 3,
                Some(_) => score += 2,
                None => {}
            }
            if cell.settlement == Some(player_id) {
                score += 1;
            }
        }
    }
    score
}

fn evaluate_strategic(
    board: &Board,
    coord: AxialCoord,
    player_id: u32,
    terrain: Terrain,
    ctx: &BotContext,
    placements_this_turn: &[AxialCoord],
) -> f64 {
    let immediate = evaluate_move(board, coord, player_id) as f64;
    let before = if ctx.objective_cards.is_empty() {
        0
    } else {
        calculate_player_score(board, player_id, &ctx.objective_cards)
    };
    let mut sim = board.clone();
    sim.place_settlement(coord, player_id);
    let delta = if ctx.objective_cards.is_empty() {
        0
    } else {
        calculate_player_score(&sim, player_id, &ctx.objective_cards) - before
    } as f64;
    let (mut expansion, mut connection, mut pressure) = (0f64, 0f64, 0f64);
    for n in hex_neighbors(coord) {
        if let Some(cell) = sim.get_cell(n) {
            match cell.settlement {
                None => expansion += 1.0,
                Some(p) if p == player_id => connection += 1.0,
                Some(_) => pressure += 1.0,
            }
        }
    }
    let mut placed = placements_this_turn.to_vec();
    placed.push(coord);
    let mobility = get_valid_placements(&sim, terrain, &placed).len() as f64;
    immediate * 4.0 + delta * 7.0 + expansion * 0.45 + connection * 0.65 + pressure * 0.5 + mobility * 0.04
}

fn evaluate_board(
    board: &Board,
    me: u32,
    terrain: Terrain,
    ctx: &BotContext,
    placements_this_turn: &[AxialCoord],
) -> f64 {
    let score_of = |p: u32| {
        if ctx.objective_cards.is_empty() {
            score_castle(board, p)
        } else {
            calculate_player_score(board, p, &ctx.objective_cards)
        }
    };
    let self_score = score_of(me) as f64;
    let self_mobility = get_valid_placements(board, terrain, placements_this_turn).len() as f64;
    let self_settlements = board.player_settlements(me).len() as f64;
    let (mut opp_score, mut opp_mobility) = (0f64, 0f64);
    for &opp in &ctx.opponent_ids {
        opp_score = opp_score.max(score_of(opp) as f64);
        opp_mobility = opp_mobility.max(get_valid_placements(board, terrain, &[]).len() as f64);
    }
    self_score * 11.0 + self_settlements * 0.3 + self_mobility * 0.08
        - opp_score * 6.0 - opp_mobility * 0.05
}

fn candidate_moves(
    board: &Board,
    terrain: Terrain,
    player_id: u32,
    difficulty: BotDifficulty,
    limit: usize,
    ctx: &BotContext,
    placements_this_turn: &[AxialCoord],
    rng: &mut Rng,
) -> Vec<AxialCoord> {
    let valid = get_valid_placements(board, terrain, placements_this_turn);
    if valid.len() <= limit {
        return valid;
    }
    if difficulty.normalized() == BotDifficulty::Easy {
        let mut v = valid;
        rng.shuffle(&mut v);
        v.truncate(limit);
        return v;
    }
    let mut scored: Vec<(f64, AxialCoord)> = valid
        .iter()
        .map(|c| (evaluate_strategic(board, *c, player_id, terrain, ctx, placements_this_turn), *c))
        .collect();
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    scored.into_iter().take(limit).map(|(_, c)| c).collect()
}

fn pick_strategic(
    board: &Board,
    moves: &[AxialCoord],
    player_id: u32,
    terrain: Terrain,
    ctx: &BotContext,
    placements_this_turn: &[AxialCoord],
    rng: &mut Rng,
) -> Option<AxialCoord> {
    let mut best: Vec<AxialCoord> = Vec::new();
    let mut best_score = f64::NEG_INFINITY;
    for c in moves {
        let s = evaluate_strategic(board, *c, player_id, terrain, ctx, placements_this_turn);
        if s > best_score {
            best_score = s;
            best = vec![*c];
        } else if s == best_score {
            best.push(*c);
        }
    }
    if best.is_empty() {
        None
    } else {
        Some(best[(rng.next_f64() * best.len() as f64) as usize % best.len()])
    }
}

#[allow(clippy::too_many_arguments)]
fn alpha_beta(
    board: &Board,
    terrain: Terrain,
    me: u32,
    current: u32,
    depth: i32,
    mut alpha: f64,
    mut beta: f64,
    maximizing: bool,
    ctx: &BotContext,
    rng: &mut Rng,
) -> f64 {
    if depth <= 0 {
        return evaluate_board(board, me, terrain, ctx, &[]);
    }
    let limit = if maximizing { HARD_CANDIDATE_LIMIT } else { HARD_OPPONENT_CANDIDATE_LIMIT };
    let candidates = candidate_moves(board, terrain, current, BotDifficulty::Hard, limit, ctx, &[], rng);
    if candidates.is_empty() {
        return evaluate_board(board, me, terrain, ctx, &[]);
    }
    let opponent = ctx.opponent_ids.first().copied();
    if maximizing {
        let mut value = f64::NEG_INFINITY;
        for mv in candidates {
            let mut sim = board.clone();
            sim.place_settlement(mv, current);
            let result = alpha_beta(
                &sim, terrain, me, opponent.unwrap_or(me), depth - 1, alpha, beta,
                opponent.is_none(), ctx, rng,
            );
            value = value.max(result);
            alpha = alpha.max(result);
            if alpha >= beta {
                break;
            }
        }
        value
    } else {
        let mut value = f64::INFINITY;
        for mv in candidates {
            let mut sim = board.clone();
            sim.place_settlement(mv, current);
            let result = alpha_beta(&sim, terrain, me, me, depth - 1, alpha, beta, true, ctx, rng);
            value = value.min(result);
            beta = beta.min(result);
            if alpha >= beta {
                break;
            }
        }
        value
    }
}

fn pick_hard(
    board: &Board,
    terrain: Terrain,
    player_id: u32,
    remaining: usize,
    ctx: &BotContext,
    placements_this_turn: &[AxialCoord],
    rng: &mut Rng,
) -> Option<AxialCoord> {
    let candidates = candidate_moves(
        board, terrain, player_id, BotDifficulty::Hard, HARD_CANDIDATE_LIMIT, ctx,
        placements_this_turn, rng,
    );
    let opponent = ctx.opponent_ids.first().copied();
    let depth = if opponent.is_some() {
        (remaining as i32 * 2 - 1).clamp(1, 3)
    } else {
        (remaining as i32).clamp(1, 2)
    };
    let mut best = None;
    let mut best_value = f64::NEG_INFINITY;
    for mv in candidates {
        let mut sim = board.clone();
        sim.place_settlement(mv, player_id);
        let value = alpha_beta(
            &sim, terrain, player_id, opponent.unwrap_or(player_id), depth - 1,
            f64::NEG_INFINITY, f64::INFINITY, opponent.is_none(), ctx, rng,
        );
        if value > best_value {
            best_value = value;
            best = Some(mv);
        }
    }
    best
}

/// 選本回合最多 count 個放置（照原碼 selectBestMoves）。
pub fn select_best_moves(
    board: &Board,
    terrain: Terrain,
    player_id: u32,
    difficulty: BotDifficulty,
    count: usize,
    ctx: &BotContext,
    rng: &mut Rng,
) -> Vec<AxialCoord> {
    let difficulty = difficulty.normalized();
    let mut sim = board.clone();
    let mut placed: Vec<AxialCoord> = Vec::new();
    for i in 0..count {
        let valid = get_valid_placements(&sim, terrain, &placed);
        if valid.is_empty() {
            break;
        }
        let chosen = match difficulty {
            BotDifficulty::Easy => {
                Some(valid[(rng.next_f64() * valid.len() as f64) as usize % valid.len()])
            }
            BotDifficulty::Medium => {
                let candidates = if valid.len() > MEDIUM_CANDIDATE_LIMIT {
                    candidate_moves(&sim, terrain, player_id, difficulty, MEDIUM_CANDIDATE_LIMIT, ctx, &placed, rng)
                } else {
                    valid
                };
                pick_strategic(&sim, &candidates, player_id, terrain, ctx, &placed, rng)
            }
            _ => pick_hard(&sim, terrain, player_id, count - i, ctx, &placed, rng),
        };
        let Some(chosen) = chosen else { break };
        placed.push(chosen);
        sim.place_settlement(chosen, player_id);
    }
    placed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::create_modular_board;
    #[test]
    fn bot_moves_are_legal_all_difficulties() {
        let board = create_modular_board(42);
        let ctx = BotContext { objective_cards: vec![ObjectiveCard::Knights], opponent_ids: vec![2] };
        for diff in [BotDifficulty::Easy, BotDifficulty::Medium, BotDifficulty::Hard, BotDifficulty::Normal] {
            let moves = select_best_moves(&board, Terrain::Grass, 1, diff, 3, &ctx, &mut Rng::new(1));
            assert_eq!(moves.len(), 3, "{diff:?}");
            let mut sim = board.clone();
            let mut placed = Vec::new();
            for mv in moves {
                assert!(get_valid_placements(&sim, Terrain::Grass, &placed).contains(&mv));
                sim.place_settlement(mv, 1);
                placed.push(mv);
            }
        }
    }
    #[test]
    fn evaluate_move_castle() {
        let board = create_modular_board(42);
        let castle = board.cells.iter().find(|c| c.location == Some(Location::Castle)).unwrap().coord;
        let adj = hex_neighbors(castle)[0];
        assert!(evaluate_move(&board, adj, 1) >= 3);
    }
}
