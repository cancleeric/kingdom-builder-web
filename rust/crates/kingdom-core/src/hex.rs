//! 六角格座標：儲存座標 (q, r) 為 odd-r offset（q=欄、r=列，奇數列右移半格），
//! 版圖因此是接近矩形的 20×20，不再斜切成平行四邊形。
//! 相鄰／距離／直線移動一律先換算 axial 再套六方向，確保邏輯相鄰＝視覺相鄰；
//! 儲存的 q/r、版圖產生與點擊 data-q/data-r 皆不變。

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
/// axial 六方向（換算後使用，不可直接加在 offset 座標上）。
pub const HEX_DIRECTIONS: [AxialCoord; 6] = [
    AxialCoord::new(1, 0),
    AxialCoord::new(1, -1),
    AxialCoord::new(0, -1),
    AxialCoord::new(-1, 0),
    AxialCoord::new(-1, 1),
    AxialCoord::new(0, 1),
];

/// odd-r offset → axial。
pub fn offset_to_axial(hex: AxialCoord) -> AxialCoord {
    AxialCoord::new(hex.q - (hex.r - (hex.r & 1)) / 2, hex.r)
}
/// axial → odd-r offset。
pub fn axial_to_offset(hex: AxialCoord) -> AxialCoord {
    AxialCoord::new(hex.q + (hex.r - (hex.r & 1)) / 2, hex.r)
}

pub fn hex_neighbor(hex: AxialCoord, direction: usize) -> AxialCoord {
    hex_shift(hex, direction, 1)
}
/// 沿 axial 第 direction 方向走 steps 格（牧場磚直線 2 格用），回 offset 座標。
pub fn hex_shift(hex: AxialCoord, direction: usize, steps: i32) -> AxialCoord {
    let a = offset_to_axial(hex);
    let d = HEX_DIRECTIONS[direction % 6];
    axial_to_offset(AxialCoord::new(a.q + d.q * steps, a.r + d.r * steps))
}
pub fn hex_neighbors(hex: AxialCoord) -> [AxialCoord; 6] {
    let mut out = [hex; 6];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = hex_neighbor(hex, i);
    }
    out
}
/// pointy-top 像素中心：x 只隨欄與列奇偶位移半格，版圖外形接近矩形。
pub fn axial_to_pixel(hex: AxialCoord, size: f64) -> (f64, f64) {
    let x = size * 3f64.sqrt() * (hex.q as f64 + 0.5 * (hex.r & 1) as f64);
    let y = size * (1.5 * hex.r as f64);
    (x, y)
}
pub fn pixel_to_axial(x: f64, y: f64, size: f64) -> AxialCoord {
    let q = (3f64.sqrt() / 3.0 * x - y / 3.0) / size;
    let r = (2.0 / 3.0 * y) / size;
    axial_to_offset(hex_round(q, r))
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
    let (a, b) = (offset_to_axial(a), offset_to_axial(b));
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
        assert!(ns.contains(&AxialCoord::new(5, 6))); // 奇數列西南鄰
    }
    #[test]
    fn neighbors_match_visual_adjacency_both_parities() {
        // 每個邏輯相鄰格的像素中心距都必須恰為 √3*size（共邊），偶/奇列皆然；
        // 且互為相鄰（對稱）。
        for r in 0..20 {
            for q in 0..20 {
                let c = AxialCoord::new(q, r);
                let (cx, cy) = axial_to_pixel(c, HEX_SIZE);
                for n in hex_neighbors(c) {
                    let (nx, ny) = axial_to_pixel(n, HEX_SIZE);
                    let dist = ((nx - cx).powi(2) + (ny - cy).powi(2)).sqrt();
                    assert!((dist - 3f64.sqrt() * HEX_SIZE).abs() < 1e-9, "{c:?}->{n:?} dist {dist}");
                    assert!(hex_neighbors(n).contains(&c), "{n:?} 應與 {c:?} 互為相鄰");
                    assert_eq!(hex_distance(c, n), 1);
                }
            }
        }
    }
    #[test]
    fn board_outline_near_rectangle_no_shear() {
        // 20×20 中心點範圍：寬 √3*(19+0.5)、高 1.5*19；舊 axial 斜切寬為 √3*(19+9.5)。
        let (mut min_x, mut max_x, mut min_y, mut max_y) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for r in 0..20 {
            for q in 0..20 {
                let (x, y) = axial_to_pixel(AxialCoord::new(q, r), 1.0);
                min_x = min_x.min(x); max_x = max_x.max(x);
                min_y = min_y.min(y); max_y = max_y.max(y);
            }
        }
        assert!((max_x - min_x - 3f64.sqrt() * 19.5).abs() < 1e-9);
        assert!((max_y - min_y - 28.5).abs() < 1e-9);
        // 每列左右緣只差半格位移，不隨列累積斜切。
        for r in 0..20 {
            let left = axial_to_pixel(AxialCoord::new(0, r), 1.0).0;
            assert!(left.abs() < 3f64.sqrt() / 2.0 + 1e-9, "r={r} left={left}");
        }
    }
    #[test]
    fn distance_and_pixel_roundtrip() {
        // offset (3,0) 與 (0,0) 同列相距 3；(0,2) 兩列下距離 2。
        assert_eq!(hex_distance(AxialCoord::new(0, 0), AxialCoord::new(3, 0)), 3);
        assert_eq!(hex_distance(AxialCoord::new(0, 0), AxialCoord::new(0, 2)), 2);
        assert_eq!(hex_distance(AxialCoord::new(2, 2), AxialCoord::new(2, 2)), 0);
        for c in [AxialCoord::new(0, 0), AxialCoord::new(7, 3), AxialCoord::new(19, 19), AxialCoord::new(0, 19), AxialCoord::new(19, 0)] {
            let (x, y) = axial_to_pixel(c, HEX_SIZE);
            assert_eq!(pixel_to_axial(x, y, HEX_SIZE), c);
            assert_eq!(axial_to_offset(offset_to_axial(c)), c);
        }
    }
    #[test]
    fn shift_two_straight_is_distance_two() {
        for r in 0..20 {
            for q in 0..20 {
                let c = AxialCoord::new(q, r);
                for d in 0..6 {
                    assert_eq!(hex_distance(c, hex_shift(c, d, 2)), 2, "{c:?} dir {d}");
                }
            }
        }
    }
}
