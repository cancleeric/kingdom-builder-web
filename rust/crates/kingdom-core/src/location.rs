//! 地點磚系統（翻寫 src/core/location.ts，8 磚能力＋取得）。
use crate::board::Board;
use crate::hex::{hex_neighbors, AxialCoord, HEX_DIRECTIONS};
use crate::terrain::{Location, Terrain};
use std::collections::{BTreeMap, BTreeSet};

/// 放置後相鄰未被取得的地點磚（城堡除外；原碼每地點全場只發 1 張）。
pub fn check_tile_acquisition(
    board: &Board,
    placed_at: AxialCoord,
    acquired: &BTreeSet<AxialCoord>,
) -> Vec<(AxialCoord, Location)> {
    let mut out = Vec::new();
    for n in hex_neighbors(placed_at) {
        if let Some(cell) = board.get_cell(n) {
            if let Some(loc) = cell.location {
                if loc != Location::Castle && !acquired.contains(&n) {
                    out.push((n, loc));
                }
            }
        }
    }
    out
}

/// adjacent-if-possible：有相鄰自己聚落的候選就只給那些，否則全給。
pub fn apply_adjacent_if_possible(
    board: &Board,
    candidates: Vec<AxialCoord>,
    player_id: u32,
    exclude: Option<AxialCoord>,
) -> Vec<AxialCoord> {
    let settlements: Vec<AxialCoord> = board
        .player_settlements(player_id)
        .iter()
        .map(|c| c.coord)
        .filter(|c| Some(*c) != exclude)
        .collect();
    if settlements.is_empty() {
        return candidates;
    }
    let mut neighbour_keys = BTreeSet::new();
    for s in &settlements {
        for n in hex_neighbors(*s) {
            neighbour_keys.insert(n);
        }
    }
    let adjacent: Vec<_> = candidates.iter().copied().filter(|c| neighbour_keys.contains(c)).collect();
    if adjacent.is_empty() { candidates } else { adjacent }
}

fn empty_terrain_cells(board: &Board, t: Terrain) -> Vec<AxialCoord> {
    board.cells.iter().filter(|c| c.terrain == t && c.settlement.is_none()).map(|c| c.coord).collect()
}

pub fn extra_placement_positions(
    location: Location,
    board: &Board,
    player_id: u32,
    current_terrain: Option<Terrain>,
) -> Vec<AxialCoord> {
    match location {
        Location::Farm => apply_adjacent_if_possible(board, empty_terrain_cells(board, Terrain::Grass), player_id, None),
        Location::Oasis => apply_adjacent_if_possible(board, empty_terrain_cells(board, Terrain::Desert), player_id, None),
        Location::Oracle => match current_terrain {
            Some(t) if t.is_buildable() => {
                apply_adjacent_if_possible(board, empty_terrain_cells(board, t), player_id, None)
            }
            _ => Vec::new(),
        },
        Location::Tower => {
            let candidates: Vec<_> = board
                .cells
                .iter()
                .filter(|c| {
                    c.terrain.is_buildable()
                        && c.settlement.is_none()
                        && hex_neighbors(c.coord).iter().any(|n| board.get_cell(*n).is_none())
                })
                .map(|c| c.coord)
                .collect();
            apply_adjacent_if_possible(board, candidates, player_id, None)
        }
        Location::Tavern => tavern_placements(board, player_id),
        _ => Vec::new(), // Harbor/Paddock/Barn 移動磚、Castle 無磚
    }
}

fn tavern_placements(board: &Board, player_id: u32) -> Vec<AxialCoord> {
    let mut by_row: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
    for cell in board.player_settlements(player_id) {
        by_row.entry(cell.coord.r).or_default().push(cell.coord.q);
    }
    let mut result = BTreeSet::new();
    for (r, mut qs) in by_row {
        qs.sort_unstable();
        let mut run_start = 0;
        for i in 0..=qs.len() {
            let is_end = i == qs.len() || (i > 0 && qs[i] != qs[i - 1] + 1);
            if is_end && i > 0 {
                if i - run_start >= 3 {
                    for cand in [AxialCoord::new(qs[run_start] - 1, r), AxialCoord::new(qs[i - 1] + 1, r)] {
                        if let Some(cell) = board.get_cell(cand) {
                            if cell.terrain.is_buildable() && cell.settlement.is_none() {
                                result.insert(cand);
                            }
                        }
                    }
                }
                run_start = i;
            }
        }
    }
    result.into_iter().collect()
}

pub fn movement_destinations(
    location: Location,
    board: &Board,
    from: AxialCoord,
    player_id: u32,
    current_terrain: Option<Terrain>,
) -> Vec<AxialCoord> {
    match location {
        Location::Harbor => {
            let candidates = empty_terrain_cells(board, Terrain::Water);
            apply_adjacent_if_possible(board, candidates, player_id, Some(from))
        }
        Location::Paddock => HEX_DIRECTIONS
            .iter()
            .map(|d| AxialCoord::new(from.q + d.q * 2, from.r + d.r * 2))
            .filter(|dest| {
                board.get_cell(*dest).map(|c| c.terrain.is_buildable() && c.settlement.is_none()).unwrap_or(false)
            })
            .collect(),
        Location::Barn => match current_terrain {
            Some(t) => {
                let candidates: Vec<_> = empty_terrain_cells(board, t).into_iter().filter(|c| *c != from).collect();
                apply_adjacent_if_possible(board, candidates, player_id, Some(from))
            }
            None => Vec::new(),
        },
        _ => Vec::new(),
    }
}

pub fn movement_options(
    location: Location,
    board: &Board,
    player_id: u32,
    current_terrain: Option<Terrain>,
) -> Vec<(AxialCoord, Vec<AxialCoord>)> {
    board
        .player_settlements(player_id)
        .iter()
        .map(|c| c.coord)
        .filter_map(|from| {
            let dests = movement_destinations(location, board, from, player_id, current_terrain);
            if dests.is_empty() { None } else { Some((from, dests)) }
        })
        .collect()
}

/// 驗證並執行移動磚（照原碼 executeMoveTile 的合法性檢查）。
pub fn execute_move_tile(
    location: Location,
    board: &mut Board,
    player_id: u32,
    from: AxialCoord,
    to: AxialCoord,
    current_terrain: Option<Terrain>,
) -> bool {
    if board.get_cell(from).and_then(|c| c.settlement) != Some(player_id) {
        return false;
    }
    let Some(to_cell) = board.get_cell(to).copied() else { return false };
    if to_cell.settlement.is_some() {
        return false;
    }
    let valid = match location {
        Location::Harbor => to_cell.terrain == Terrain::Water,
        Location::Paddock => {
            to_cell.terrain.is_buildable()
                && HEX_DIRECTIONS.iter().any(|d| to.q == from.q + d.q * 2 && to.r == from.r + d.r * 2)
        }
        Location::Barn => {
            to_cell.terrain.is_buildable() && current_terrain == Some(to_cell.terrain)
        }
        _ => false,
    };
    if !valid {
        return false;
    }
    if let Some(c) = board.get_cell_mut(from) {
        c.settlement = None;
    }
    if let Some(c) = board.get_cell_mut(to) {
        c.settlement = Some(player_id);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::create_board_for_size;
    use crate::types::BoardSize;
    #[test]
    fn farm_adjacent_if_possible() {
        let mut b = create_board_for_size(BoardSize::Large);
        // 找一格草地放聚落，Farm 候選應只剩相鄰草地（若有）
        let grass = b.cells.iter().find(|c| c.terrain == Terrain::Grass).unwrap().coord;
        b.place_settlement(grass, 1);
        let opts = extra_placement_positions(Location::Farm, &b, 1, None);
        assert!(!opts.is_empty());
        assert!(opts.iter().all(|c| b.get_cell(*c).unwrap().terrain == Terrain::Grass));
    }
    #[test]
    fn paddock_exactly_two_straight() {
        let mut b = create_board_for_size(BoardSize::Large);
        b.place_settlement(AxialCoord::new(10, 10), 1);
        let dests = movement_destinations(Location::Paddock, &b, AxialCoord::new(10, 10), 1, None);
        assert!(dests.iter().all(|d| crate::hex::hex_distance(AxialCoord::new(10, 10), *d) == 2));
        assert!(!execute_move_tile(Location::Paddock, &mut b, 1, AxialCoord::new(10, 10), AxialCoord::new(11, 10), None));
    }
    #[test]
    fn tavern_needs_run_of_three() {
        let mut b = create_board_for_size(BoardSize::Large);
        b.place_settlement(AxialCoord::new(5, 5), 1);
        b.place_settlement(AxialCoord::new(6, 5), 1);
        assert!(extra_placement_positions(Location::Tavern, &b, 1, None).is_empty());
        b.place_settlement(AxialCoord::new(7, 5), 1);
        let opts = extra_placement_positions(Location::Tavern, &b, 1, None);
        assert!(opts.iter().all(|c| c.r == 5 && (c.q == 4 || c.q == 8)));
    }
    #[test]
    fn harbor_moves_onto_water_only() {
        let mut b = create_board_for_size(BoardSize::Large);
        let water = b.cells.iter().find(|c| c.terrain == Terrain::Water).unwrap().coord;
        b.place_settlement(AxialCoord::new(10, 10), 1);
        assert!(execute_move_tile(Location::Harbor, &mut b, 1, AxialCoord::new(10, 10), water, None));
        assert_eq!(b.get_cell(water).unwrap().settlement, Some(1));
    }
}
