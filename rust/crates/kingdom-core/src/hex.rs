//! 六角格座標（翻寫 src/core/hex.ts，pointy-top axial）。

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AxialCoord {
    pub q: i32,
    pub r: i32,
}
impl AxialCoord {
    pub const fn new(q: i32, r: i32) -> Self {
        Self { q, r }
    }
    pub fn key(&self) -> String {
        format!("{},{}", self.q, self.r)
    }
}

pub const HEX_SIZE: f64 = 30.0;
pub const HEX_DIRECTIONS: [AxialCoord; 6] = [
    AxialCoord::new(1, 0),
    AxialCoord::new(1, -1),
    AxialCoord::new(0, -1),
    AxialCoord::new(-1, 0),
    AxialCoord::new(-1, 1),
    AxialCoord::new(0, 1),
];

pub fn hex_neighbor(hex: AxialCoord, direction: usize) -> AxialCoord {
    let d = HEX_DIRECTIONS[direction % 6];
    AxialCoord::new(hex.q + d.q, hex.r + d.r)
}
pub fn hex_neighbors(hex: AxialCoord) -> [AxialCoord; 6] {
    let mut out = [hex; 6];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = hex_neighbor(hex, i);
    }
    out
}
pub fn axial_to_pixel(hex: AxialCoord, size: f64) -> (f64, f64) {
    let x = size * (3f64.sqrt() * hex.q as f64 + 3f64.sqrt() / 2.0 * hex.r as f64);
    let y = size * (1.5 * hex.r as f64);
    (x, y)
}
pub fn pixel_to_axial(x: f64, y: f64, size: f64) -> AxialCoord {
    let q = (3f64.sqrt() / 3.0 * x - y / 3.0) / size;
    let r = (2.0 / 3.0 * y) / size;
    hex_round(q, r)
}
pub fn hex_round(q: f64, r: f64) -> AxialCoord {
    let (x, z) = (q, r);
    let y = -x - z;
    let (mut rx, mut ry, mut rz) = (x.round(), y.round(), z.round());
    let (dx, dy, dz) = ((rx - x).abs(), (ry - y).abs(), (rz - z).abs());
    if dx > dy && dx > dz {
        rx = -ry - rz;
    } else if dy > dz {
        ry = -rx - rz;
    } else {
        rz = -rx - ry;
    }
    let _ = ry;
    AxialCoord::new(rx as i32, rz as i32)
}
pub fn hex_distance(a: AxialCoord, b: AxialCoord) -> i32 {
    let (ax, az) = (a.q, a.r);
    let ay = -ax - az;
    let (bx, bz) = (b.q, b.r);
    let by = -bx - bz;
    (ax - bx).abs().max((ay - by).abs()).max((az - bz).abs())
}
pub fn hex_corners(hex: AxialCoord, size: f64) -> [(f64, f64); 6] {
    let (cx, cy) = axial_to_pixel(hex, size);
    let mut out = [(0.0, 0.0); 6];
    for (i, slot) in out.iter_mut().enumerate() {
        let rad = (60.0 * i as f64 - 30.0).to_radians();
        *slot = (cx + size * rad.cos(), cy + size * rad.sin());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn neighbors_six_unique() {
        let ns = hex_neighbors(AxialCoord::new(5, 5));
        let mut v: Vec<_> = ns.iter().collect();
        v.sort();
        v.dedup();
        assert_eq!(v.len(), 6);
        assert!(ns.contains(&AxialCoord::new(6, 5)));
        assert!(ns.contains(&AxialCoord::new(4, 6)));
    }
    #[test]
    fn distance_and_pixel_roundtrip() {
        assert_eq!(hex_distance(AxialCoord::new(0, 0), AxialCoord::new(3, -1)), 3);
        assert_eq!(hex_distance(AxialCoord::new(2, 2), AxialCoord::new(2, 2)), 0);
        for c in [AxialCoord::new(0, 0), AxialCoord::new(7, 3), AxialCoord::new(19, 19)] {
            let (x, y) = axial_to_pixel(c, HEX_SIZE);
            assert_eq!(pixel_to_axial(x, y, HEX_SIZE), c);
        }
    }
}
