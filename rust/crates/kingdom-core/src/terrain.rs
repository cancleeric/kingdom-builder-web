//! 地形／地點／地形牌庫（翻寫 src/core/terrain.ts）。
use boardgame_core::Rng;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Terrain {
    Grass,
    Forest,
    Desert,
    Flower,
    Canyon,
    Water,
    Mountain,
}
impl Terrain {
    pub fn as_str(&self) -> &'static str {
        match self {
            Terrain::Grass => "Grass",
            Terrain::Forest => "Forest",
            Terrain::Desert => "Desert",
            Terrain::Flower => "Flower",
            Terrain::Canyon => "Canyon",
            Terrain::Water => "Water",
            Terrain::Mountain => "Mountain",
        }
    }
    pub fn from_str(s: &str) -> Option<Self> {
        Some(match s {
            "Grass" => Terrain::Grass,
            "Forest" => Terrain::Forest,
            "Desert" => Terrain::Desert,
            "Flower" => Terrain::Flower,
            "Canyon" => Terrain::Canyon,
            "Water" => Terrain::Water,
            "Mountain" => Terrain::Mountain,
            _ => return None,
        })
    }
    pub fn is_buildable(&self) -> bool {
        !matches!(self, Terrain::Mountain | Terrain::Water)
    }
    pub fn color(&self) -> &'static str {
        match self {
            Terrain::Grass => "#90EE90",
            Terrain::Forest => "#228B22",
            Terrain::Desert => "#F4A460",
            Terrain::Flower => "#FFB6C1",
            Terrain::Canyon => "#D2691E",
            Terrain::Water => "#4682B4",
            Terrain::Mountain => "#808080",
        }
    }
    pub const BUILDABLE: [Terrain; 5] = [
        Terrain::Grass,
        Terrain::Forest,
        Terrain::Desert,
        Terrain::Flower,
        Terrain::Canyon,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Location {
    Castle,
    Farm,
    Oasis,
    Tower,
    Harbor,
    Paddock,
    Barn,
    Oracle,
    Tavern,
}
impl Location {
    pub fn as_str(&self) -> &'static str {
        match self {
            Location::Castle => "Castle",
            Location::Farm => "Farm",
            Location::Oasis => "Oasis",
            Location::Tower => "Tower",
            Location::Harbor => "Harbor",
            Location::Paddock => "Paddock",
            Location::Barn => "Barn",
            Location::Oracle => "Oracle",
            Location::Tavern => "Tavern",
        }
    }
    pub fn from_str(s: &str) -> Option<Self> {
        Some(match s {
            "Castle" => Location::Castle,
            "Farm" => Location::Farm,
            "Oasis" => Location::Oasis,
            "Tower" => Location::Tower,
            "Harbor" => Location::Harbor,
            "Paddock" => Location::Paddock,
            "Barn" => Location::Barn,
            "Oracle" => Location::Oracle,
            "Tavern" => Location::Tavern,
            _ => return None,
        })
    }
    pub fn is_movement(&self) -> bool {
        matches!(self, Location::Harbor | Location::Paddock | Location::Barn)
    }
    /// 8 種地點磚（不含城堡），順序照 board.ts ALL_LOCATION_TYPES。
    pub const TILES: [Location; 8] = [
        Location::Farm,
        Location::Harbor,
        Location::Oasis,
        Location::Tower,
        Location::Paddock,
        Location::Barn,
        Location::Oracle,
        Location::Tavern,
    ];
}

/// 地形牌庫：5 種可建地形各 5 張＝25 張（照原碼）。
pub fn create_terrain_deck() -> Vec<Terrain> {
    let mut deck = Vec::with_capacity(25);
    for t in Terrain::BUILDABLE {
        for _ in 0..5 {
            deck.push(t);
        }
    }
    deck
}
pub fn shuffled_deck(rng: &mut Rng) -> Vec<Terrain> {
    let mut deck = create_terrain_deck();
    rng.shuffle(&mut deck);
    deck
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deck_25_five_each() {
        let deck = create_terrain_deck();
        assert_eq!(deck.len(), 25);
        for t in Terrain::BUILDABLE {
            assert_eq!(deck.iter().filter(|&&x| x == t).count(), 5);
        }
        assert!(!Terrain::Water.is_buildable() && !Terrain::Mountain.is_buildable());
        assert!(Terrain::Grass.is_buildable());
    }
    #[test]
    fn shuffle_deterministic() {
        let a = shuffled_deck(&mut Rng::new(42));
        let b = shuffled_deck(&mut Rng::new(42));
        assert_eq!(a, b);
    }
}
