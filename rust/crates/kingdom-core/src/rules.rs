//! 放置規則（翻寫 src/core/rules.ts）。
//! 注意：原碼相鄰規則為變體（第 1 間任意、第 2/3 間相鄰本回合已放），
//! 與官方「相鄰自己任一聚落」不同；忠實翻寫，官方化待裁定（見 ANALYSIS-PLAN）。
use crate::board::Board;
use crate::hex::{hex_neighbors, AxialCoord};
use crate::terrain::{Location, Terrain};
use std::collections::BTreeSet;

pub fn get_valid_placements(
    board: &Board,
    terrain_card: Terrain,
    placements_this_turn: &[AxialCoord],
) -> Vec<AxialCoord> {
    let matching: Vec<AxialCoord> = board
        .cells
        .iter()
        .filter(|c| c.terrain == terrain_card && c.terrain.is_buildable() && c.settlement.is_none())
        .map(|c| c.coord)
        .collect();
    if matching.is_empty() || placements_this_turn.is_empty() {
        return matching;
    }
    let mut adjacent = BTreeSet::new();
    for p in placements_this_turn {
        for n in hex_neighbors(*p) {
            if let Some(cell) = board.get_cell(n) {
                if cell.terrain == terrain_card && cell.settlement.is_none() {
                    adjacent.insert(n);
                }
            }
        }
    }
    if !adjacent.is_empty() {
        return adjacent.into_iter().collect();
    }
    matching
}

pub fn settlement_neighbors(board: &Board, player_id: u32) -> Vec<AxialCoord> {
    let mut set = BTreeSet::new();
    for cell in board.player_settlements(player_id) {
        for n in hex_neighbors(cell.coord) {
            if let Some(c) = board.get_cell(n) {
                if c.settlement.is_none() {
                    set.insert(n);
                }
            }
        }
    }
    set.into_iter().collect()
}

pub fn is_adjacent_to_location(board: &Board, player_id: u32, location: Location) -> bool {
    board.player_settlements(player_id).iter().any(|cell| {
        hex_neighbors(cell.coord)
            .iter()
            .any(|n| board.get_cell(*n).and_then(|c| c.location) == Some(location))
    })
}

pub fn count_adjacent_to_castles(board: &Board, player_id: u32) -> usize {
    board
        .player_settlements(player_id)
        .iter()
        .filter(|cell| {
            hex_neighbors(cell.coord)
                .iter()
                .any(|n| board.get_cell(*n).and_then(|c| c.location) == Some(Location::Castle))
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::create_board_for_size;
    use crate::types::BoardSize;
    #[test]
    fn first_anywhere_then_adjacent_this_turn() {
        let mut b = create_board_for_size(BoardSize::Large);
        let first = get_valid_placements(&b, Terrain::Grass, &[]);
        assert!(first.len() > 10);
        let placed = first[0];
        b.place_settlement(placed, 1);
        let second = get_valid_placements(&b, Terrain::Grass, &[placed]);
        // 第二間必須相鄰本回合已放（若有相鄰草地）
        let neighbors: Vec<_> = hex_neighbors(placed).to_vec();
        if second.iter().any(|c| neighbors.contains(c)) {
            assert!(second.iter().all(|c| neighbors.contains(c)));
        }
        assert!(!second.contains(&placed));
    }
    #[test]
    fn unbuildable_never_valid() {
        let b = create_board_for_size(BoardSize::Large);
        assert!(get_valid_placements(&b, Terrain::Mountain, &[]).is_empty());
        assert!(get_valid_placements(&b, Terrain::Water, &[]).is_empty());
    }
}
