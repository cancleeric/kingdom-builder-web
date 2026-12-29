//! 計分（翻寫 src/core/scoring.ts：城堡 3 分／相鄰聚落＋10 目標卡原碼定義）。
//! 多張目標卡為原碼簡化定義，與官方逐卡不同，忠實翻寫（見 ANALYSIS-PLAN）。
use crate::board::Board;
use crate::hex::{hex_neighbors, AxialCoord};
use crate::terrain::{Location, Terrain};
use boardgame_core::Rng;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectiveCard {
    Fisherman,
    Miners,
    Knights,
    Farmers,
    Merchants,
    Discoverers,
    Hermits,
    Citizens,
    Lords,
    Workers,
}
impl ObjectiveCard {
    pub const ALL: [ObjectiveCard; 10] = [
        ObjectiveCard::Fisherman, ObjectiveCard::Miners, ObjectiveCard::Knights,
        ObjectiveCard::Farmers, ObjectiveCard::Merchants, ObjectiveCard::Discoverers,
        ObjectiveCard::Hermits, ObjectiveCard::Citizens, ObjectiveCard::Lords,
        ObjectiveCard::Workers,
    ];
    pub fn as_str(&self) -> &'static str {
        match self {
            ObjectiveCard::Fisherman => "Fisherman",
            ObjectiveCard::Miners => "Miners",
            ObjectiveCard::Knights => "Knights",
            ObjectiveCard::Farmers => "Farmers",
            ObjectiveCard::Merchants => "Merchants",
            ObjectiveCard::Discoverers => "Discoverers",
            ObjectiveCard::Hermits => "Hermits",
            ObjectiveCard::Citizens => "Citizens",
            ObjectiveCard::Lords => "Lords",
            ObjectiveCard::Workers => "Workers",
        }
    }
    pub fn zh(&self) -> &'static str {
        match self {
            ObjectiveCard::Fisherman => "漁夫",
            ObjectiveCard::Miners => "礦工",
            ObjectiveCard::Knights => "騎士",
            ObjectiveCard::Farmers => "農夫",
            ObjectiveCard::Merchants => "商人",
            ObjectiveCard::Discoverers => "探險家",
            ObjectiveCard::Hermits => "隱士",
            ObjectiveCard::Citizens => "市民",
            ObjectiveCard::Lords => "領主",
            ObjectiveCard::Workers => "工人",
        }
    }
}

pub fn connected_groups(board: &Board, player_id: u32) -> Vec<Vec<AxialCoord>> {
    let mut visited = BTreeSet::new();
    let mut groups = Vec::new();
    for cell in board.player_settlements(player_id) {
        if visited.contains(&cell.coord) {
            continue;
        }
        let mut group = Vec::new();
        let mut queue = VecDeque::from([cell.coord]);
        visited.insert(cell.coord);
        while let Some(cur) = queue.pop_front() {
            group.push(cur);
            for n in hex_neighbors(cur) {
                if !visited.contains(&n)
                    && board.get_cell(n).and_then(|c| c.settlement) == Some(player_id)
                {
                    visited.insert(n);
                    queue.push_back(n);
                }
            }
        }
        groups.push(group);
    }
    groups
}

pub fn quadrant_of(coord: AxialCoord, width: i32, height: i32) -> usize {
    let q = if (coord.q as f64) < width as f64 / 2.0 { 0 } else { 1 };
    let r = if (coord.r as f64) < height as f64 / 2.0 { 0 } else { 1 };
    r * 2 + q
}

fn adjacent_any(board: &Board, coord: AxialCoord, pred: impl Fn(&crate::board::HexCell) -> bool) -> bool {
    hex_neighbors(coord).iter().any(|n| board.get_cell(*n).map(&pred).unwrap_or(false))
}

pub fn score_castle(board: &Board, player_id: u32) -> i32 {
    board.player_settlements(player_id).iter()
        .filter(|c| adjacent_any(board, c.coord, |n| n.location == Some(Location::Castle)))
        .count() as i32 * 3
}

pub fn score_objective(card: ObjectiveCard, board: &Board, player_id: u32) -> i32 {
    let settlements = board.player_settlements(player_id);
    match card {
        ObjectiveCard::Fisherman => connected_groups(board, player_id).iter()
            .filter(|g| g.iter().any(|c| adjacent_any(board, *c, |n| n.terrain == Terrain::Water)))
            .count() as i32 * 2,
        ObjectiveCard::Miners => settlements.iter()
            .filter(|c| adjacent_any(board, c.coord, |n| n.terrain == Terrain::Mountain))
            .count() as i32 * 2,
        ObjectiveCard::Knights => {
            let mut by_row: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
            for c in &settlements {
                by_row.entry(c.coord.r).or_default().push(c.coord.q);
            }
            let mut max_chain = 0;
            for qs in by_row.values_mut() {
                qs.sort_unstable();
                let (mut chain, mut best) = (1, 1);
                for i in 1..qs.len() {
                    if qs[i] == qs[i - 1] + 1 { chain += 1; best = best.max(chain); } else { chain = 1; }
                }
                if !qs.is_empty() { max_chain = max_chain.max(best); }
            }
            max_chain
        }
        ObjectiveCard::Farmers => {
            let mut counts = [0i32; 4];
            for c in &settlements {
                counts[quadrant_of(c.coord, board.width, board.height)] += 1;
            }
            *counts.iter().max().unwrap_or(&0)
        }
        ObjectiveCard::Merchants => {
            let mut set = BTreeSet::new();
            for c in &settlements {
                set.insert(c.terrain.as_str());
            }
            set.len() as i32
        }
        ObjectiveCard::Discoverers => {
            let rows: BTreeSet<i32> = settlements.iter().map(|c| c.coord.r).collect();
            rows.len() as i32
        }
        ObjectiveCard::Hermits => settlements.iter()
            .filter(|c| !adjacent_any(board, c.coord, |n| n.settlement == Some(player_id)))
            .count() as i32 * 3,
        ObjectiveCard::Citizens => score_castle(board, player_id),
        ObjectiveCard::Lords => {
            let quads: BTreeSet<usize> = settlements.iter()
                .map(|c| quadrant_of(c.coord, board.width, board.height)).collect();
            quads.len() as i32 * 3
        }
        ObjectiveCard::Workers => settlements.iter()
            .filter(|c| adjacent_any(board, c.coord, |n| n.location.is_some()))
            .count() as i32,
    }
}

pub fn calculate_player_score(board: &Board, player_id: u32, cards: &[ObjectiveCard]) -> i32 {
    score_castle(board, player_id)
        + cards.iter().map(|c| score_objective(*c, board, player_id)).sum::<i32>()
}

pub fn select_objective_cards(rng: &mut Rng, count: usize) -> Vec<ObjectiveCard> {
    let mut all = ObjectiveCard::ALL.to_vec();
    rng.shuffle(&mut all);
    all.into_iter().take(count.min(10)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::create_board_for_size;
    use crate::types::BoardSize;
    #[test]
    fn castle_and_hermits() {
        let mut b = create_board_for_size(BoardSize::Large);
        let castle = b.cells.iter().find(|c| c.location == Some(Location::Castle)).unwrap().coord;
        let adj = hex_neighbors(castle).into_iter()
            .find(|n| b.get_cell(*n).map(|c| c.terrain.is_buildable()).unwrap_or(false)).unwrap();
        b.place_settlement(adj, 1);
        assert_eq!(score_castle(&b, 1), 3);
        assert_eq!(score_objective(ObjectiveCard::Citizens, &b, 1), 3);
        assert_eq!(score_objective(ObjectiveCard::Hermits, &b, 1), 3);
        assert_eq!(score_objective(ObjectiveCard::Workers, &b, 1), 1);
    }
    #[test]
    fn knights_chain_and_groups() {
        let mut b = create_board_for_size(BoardSize::Large);
        for q in 5..9 {
            b.place_settlement(AxialCoord::new(q, 5), 1);
        }
        b.place_settlement(AxialCoord::new(15, 15), 1);
        assert_eq!(score_objective(ObjectiveCard::Knights, &b, 1), 4);
        assert_eq!(connected_groups(&b, 1).len(), 2);
        assert_eq!(score_objective(ObjectiveCard::Discoverers, &b, 1), 2);
    }
    #[test]
    fn select_three_distinct() {
        let cards = select_objective_cards(&mut Rng::new(7), 3);
        assert_eq!(cards.len(), 3);
        assert_ne!(cards[0], cards[1]);
    }
}
