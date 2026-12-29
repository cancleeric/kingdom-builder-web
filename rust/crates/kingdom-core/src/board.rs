//! 棋盤（翻寫 src/core/board.ts：模組化 20×20、尺寸版、序列化）。
use crate::hex::AxialCoord;
use crate::quadrants::{expand_and_rotate, QuadrantInstance, QUADRANT_TEMPLATES};
use crate::terrain::{Location, Terrain};
use crate::types::BoardSize;
use boardgame_core::Rng;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HexCell {
    pub coord: AxialCoord,
    pub terrain: Terrain,
    pub location: Option<Location>,
    pub settlement: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct BoardMeta {
    pub map_seed: u64,
    pub quadrant_instances: Vec<QuadrantInstance>,
}

#[derive(Debug, Clone)]
pub struct Board {
    pub width: i32,
    pub height: i32,
    pub cells: Vec<HexCell>, // index = r*width+q
    pub meta: Option<BoardMeta>,
}
impl Board {
    pub fn new(width: i32, height: i32) -> Self {
        let mut cells = Vec::with_capacity((width * height) as usize);
        for r in 0..height {
            for q in 0..width {
                cells.push(HexCell { coord: AxialCoord::new(q, r), terrain: Terrain::Grass, location: None, settlement: None });
            }
        }
        Self { width, height, cells, meta: None }
    }
    fn idx(&self, c: AxialCoord) -> Option<usize> {
        if c.q < 0 || c.r < 0 || c.q >= self.width || c.r >= self.height {
            None
        } else {
            Some((c.r * self.width + c.q) as usize)
        }
    }
    pub fn get_cell(&self, c: AxialCoord) -> Option<&HexCell> {
        self.idx(c).map(|i| &self.cells[i])
    }
    pub fn get_cell_mut(&mut self, c: AxialCoord) -> Option<&mut HexCell> {
        let i = self.idx(c)?;
        Some(&mut self.cells[i])
    }
    pub fn set_cell(&mut self, cell: HexCell) {
        if let Some(slot) = self.get_cell_mut(cell.coord) {
            *slot = cell;
        }
    }
    pub fn place_settlement(&mut self, c: AxialCoord, player_id: u32) -> bool {
        match self.get_cell_mut(c) {
            Some(cell) if cell.settlement.is_none() => {
                cell.settlement = Some(player_id);
                true
            }
            _ => false,
        }
    }
    pub fn cells_by_terrain(&self, t: Terrain) -> Vec<&HexCell> {
        self.cells.iter().filter(|c| c.terrain == t).collect()
    }
    pub fn player_settlements(&self, player_id: u32) -> Vec<&HexCell> {
        self.cells.iter().filter(|c| c.settlement == Some(player_id)).collect()
    }
    /// 緊湊序列化：每格 terrain 字元＋location/settlement 附表（存檔／重播用）。
    pub fn to_compact(&self) -> String {
        let mut s = format!("{}x{}:", self.width, self.height);
        for c in &self.cells {
            s.push(match c.terrain {
                Terrain::Grass => 'G', Terrain::Forest => 'F', Terrain::Desert => 'D',
                Terrain::Flower => 'L', Terrain::Canyon => 'C', Terrain::Water => 'W',
                Terrain::Mountain => 'M',
            });
        }
        for c in &self.cells {
            if let Some(loc) = c.location {
                s.push_str(&format!("|L{},{},{}", c.coord.q, c.coord.r, loc.as_str()));
            }
            if let Some(p) = c.settlement {
                s.push_str(&format!("|S{},{},{}", c.coord.q, c.coord.r, p));
            }
        }
        s
    }
}

fn validate_playability(board: &Board) -> bool {
    if board.cells.iter().filter(|c| c.terrain.is_buildable()).count() < 200 {
        return false;
    }
    for t in Terrain::BUILDABLE {
        if board.cells.iter().filter(|c| c.terrain == t).count() < 5 {
            return false;
        }
    }
    let castles: Vec<_> = board.cells.iter().filter(|c| c.location == Some(Location::Castle)).collect();
    if castles.len() != 4 {
        return false;
    }
    let mut quads = std::collections::BTreeSet::new();
    for c in &castles {
        quads.insert((c.coord.q < 10, c.coord.r < 10));
    }
    if quads.len() != 4 {
        return false;
    }
    let mut types = std::collections::BTreeSet::new();
    for c in &board.cells {
        if let Some(l) = c.location {
            if l != Location::Castle {
                types.insert(l.as_str());
            }
        }
    }
    types.len() == 8
}

/// 模組化 20×20：8 模板抽 4、隨機旋轉、8 地點磚洗牌分配 8 槽（照原碼，種子決定性）。
pub fn create_modular_board(seed: u64) -> Board {
    for attempt in 0..5u64 {
        let s = seed.wrapping_add(attempt);
        let mut rng = Rng::new(s as u32);
        let mut order: Vec<usize> = (0..8).collect();
        rng.shuffle(&mut order);
        let chosen = &order[..4];
        let rotations: Vec<u8> = (0..4).map(|_| (rng.next_f64() * 4.0) as u8).collect();
        let mut locations = Location::TILES.to_vec();
        rng.shuffle(&mut locations);
        let mut board = Board::new(20, 20);
        let offsets = [(0, 0), (10, 0), (0, 10), (10, 10)];
        let mut instances = Vec::new();
        for qi in 0..4 {
            let template = &QUADRANT_TEMPLATES[chosen[qi]];
            instances.push(QuadrantInstance { template_id: template.id.into(), rotation: rotations[qi] });
            let expanded = expand_and_rotate(template, rotations[qi]);
            let (oq, orr) = offsets[qi];
            for (q, r, terrain) in expanded.cells {
                board.set_cell(HexCell { coord: AxialCoord::new(q + oq, r + orr), terrain, location: None, settlement: None });
            }
            let castle = AxialCoord::new(expanded.castle.0 + oq, expanded.castle.1 + orr);
            if let Some(cell) = board.get_cell_mut(castle) {
                cell.location = Some(Location::Castle);
                if !cell.terrain.is_buildable() {
                    cell.terrain = Terrain::Grass;
                }
            }
            for si in 0..2 {
                let slot = expanded.location_slots[si];
                let coord = AxialCoord::new(slot.0 + oq, slot.1 + orr);
                if let Some(cell) = board.get_cell_mut(coord) {
                    if cell.location != Some(Location::Castle) {
                        cell.location = Some(locations[qi * 2 + si]);
                        if !cell.terrain.is_buildable() {
                            cell.terrain = Terrain::Grass;
                        }
                    }
                }
            }
        }
        if validate_playability(&board) {
            board.meta = Some(BoardMeta { map_seed: s, quadrant_instances: instances });
            return board;
        }
    }
    create_board_for_size(BoardSize::Large)
}

/// 尺寸版靜態棋盤（翻寫 createBoardForSize；large 與 createDefaultBoard 同佈局）。
pub fn create_board_for_size(size_preset: BoardSize) -> Board {
    let size = size_preset.dimension();
    let mut board = Board::new(size, size);
    let last = size - 1;
    let mid = size / 2;
    for q in 0..size {
        for r in 0..size {
            let terrain = if q == 0 || r == 0 || q == last || r == last {
                Terrain::Mountain
            } else if (q == size / 4 && r >= size / 4 && r <= size / 2)
                || (q == (size as f64 * 0.7) as i32 && r >= (size as f64 * 0.45) as i32 && r <= (size as f64 * 0.7) as i32)
            {
                Terrain::Water
            } else if q < mid && r < mid {
                if (q + r) % 3 == 0 { Terrain::Forest } else { Terrain::Grass }
            } else if q >= mid && r < mid {
                if (q + r) % 3 == 0 { Terrain::Canyon } else { Terrain::Desert }
            } else if q < mid && r >= mid {
                if (q + r) % 3 == 0 { Terrain::Flower } else { Terrain::Grass }
            } else {
                Terrain::BUILDABLE[((q + r) % 5) as usize]
            };
            let f = |x: f64| (size as f64 * x) as i32;
            let location = if (q == f(0.15) && r == f(0.15)) || (q == f(0.8) && r == f(0.15))
                || (q == f(0.15) && r == f(0.8)) || (q == f(0.8) && r == f(0.8)) {
                Some(Location::Castle)
            } else if q == f(0.35) && r == f(0.35) { Some(Location::Farm) }
            else if q == f(0.3) && r == f(0.3) { Some(Location::Harbor) }
            else if q == f(0.7) && r == f(0.25) { Some(Location::Oasis) }
            else if q == f(0.45) && r == f(0.2) { Some(Location::Tower) }
            else if q == f(0.4) && r == f(0.6) { Some(Location::Paddock) }
            else if q == f(0.65) && r == f(0.65) { Some(Location::Barn) }
            else if q == f(0.2) && r == f(0.65) { Some(Location::Oracle) }
            else if q == f(0.75) && r == f(0.4) { Some(Location::Tavern) }
            else { None };
            board.set_cell(HexCell { coord: AxialCoord::new(q, r), terrain, location, settlement: None });
        }
    }
    board
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn modular_board_playable_and_deterministic() {
        for seed in [1u64, 42, 20260101, 999] {
            let b = create_modular_board(seed);
            assert_eq!(b.cells.len(), 400);
            assert!(validate_playability(&b), "seed {seed}");
            assert_eq!(b.cells.iter().filter(|c| c.location == Some(Location::Castle)).count(), 4);
            let b2 = create_modular_board(seed);
            assert_eq!(b.to_compact(), b2.to_compact());
        }
    }
    #[test]
    fn sized_boards() {
        assert_eq!(create_board_for_size(BoardSize::Small).cells.len(), 144);
        assert_eq!(create_board_for_size(BoardSize::Medium).cells.len(), 256);
        let large = create_board_for_size(BoardSize::Large);
        assert_eq!(large.cells.len(), 400);
        assert_eq!(large.cells.iter().filter(|c| c.location == Some(Location::Castle)).count(), 4);
    }
    #[test]
    fn place_settlement_once() {
        let mut b = create_board_for_size(BoardSize::Small);
        assert!(b.place_settlement(AxialCoord::new(5, 5), 1));
        assert!(!b.place_settlement(AxialCoord::new(5, 5), 2));
        assert!(!b.place_settlement(AxialCoord::new(99, 99), 1));
    }
}
