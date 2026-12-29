//! 模組化象限地圖（翻寫 src/core/quadrants.ts，8 模板 10×10，2D 矩陣旋轉）。
use crate::terrain::Terrain;

pub type QuadrantRotation = u8; // 0..=3

#[derive(Debug, Clone)]
pub struct QuadrantTemplate {
    pub id: &'static str,
    pub name: &'static str,
    /// layout[r] 為 10 字元：G草 F林 D漠 L花 C峽 W水 M山
    pub layout: [&'static str; 10],
    pub castle: (i32, i32),
    pub location_slots: [(i32, i32); 2],
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuadrantInstance {
    pub template_id: String,
    pub rotation: QuadrantRotation,
}

fn terrain_of(c: char) -> Terrain {
    match c {
        'G' => Terrain::Grass,
        'F' => Terrain::Forest,
        'D' => Terrain::Desert,
        'L' => Terrain::Flower,
        'C' => Terrain::Canyon,
        'W' => Terrain::Water,
        _ => Terrain::Mountain,
    }
}

pub fn rotate_local_coord(q: i32, r: i32, rotation: QuadrantRotation) -> (i32, i32) {
    const N: i32 = 9;
    match rotation % 4 {
        0 => (q, r),
        1 => (N - r, q),
        2 => (N - q, N - r),
        _ => (r, N - q),
    }
}

pub const QUADRANT_TEMPLATES: [QuadrantTemplate; 8] = [
    QuadrantTemplate { id: "Q1", name: "翠林草原", castle: (2, 2), location_slots: [(6, 4), (4, 7)], layout: ["MMMMMMMMMM","MFFGGFFGDG","MFFFGGFFDG","MGFFFGGFWG","MGGFFFGWWL","MFGGFFFGWL","MFFGDFGGCL","MGFFGGFFCL","MGGFFGGFCG","MGGGGGGGGG"] },
    QuadrantTemplate { id: "Q2", name: "赤砂荒漠", castle: (7, 2), location_slots: [(3, 5), (6, 7)], layout: ["MMMMMMMMMM","MDDDCDDDDF","MDDDDCDDDF","MCDDDDCDDF","MDCDLDDDCF","MDDDDDCDDG","MDDCDDDDDG","MDDDDCDDGG","MCDLDDDGWL","MGGGGGGGGG"] },
    QuadrantTemplate { id: "Q3", name: "花海平野", castle: (2, 7), location_slots: [(5, 3), (7, 6)], layout: ["MMMMMMMMMM","MLLGLLGGDG","MGLLLGLLDG","MLGLLLGLGG","MLLGGLLGLF","MGLLGLLLGF","MLGGLGLGLF","MGLLLGGLCG","MCGLGLGGWG","MGGGGGGGGG"] },
    QuadrantTemplate { id: "Q4", name: "峽谷迷宮", castle: (7, 7), location_slots: [(3, 4), (5, 6)], layout: ["MMMMMMMMMM","MCCDCCDCCF","MCDCCDCCDF","MDCCDCCDCF","MCDCCCDCLG","MCCDGCCCDL","MDCCCGCDCG","MCCDCCGCCG","MCGCCLCGWG","MGGGGGGGGG"] },
    QuadrantTemplate { id: "Q5", name: "森林湖泊", castle: (2, 7), location_slots: [(6, 2), (3, 5)], layout: ["MMMMMMMMMM","MFFFGFFFDG","MFWFFGFFDG","MFWWFFGFGG","MGWWFFFGFL","MFGWFGFFGL","MFFGGFFFCG","MGFFFFGFCG","MFGFFGFGCL","MGGGGGGGGG"] },
    QuadrantTemplate { id: "Q6", name: "沙漠綠洲", castle: (7, 2), location_slots: [(2, 5), (5, 7)], layout: ["MMMMMMMMMM","MDGDDGDDFG","MDDGDDGDFG","MGDDDGDDFG","MDDGLDDGDG","MDGDDLGDDC","MGDDGDDLGC","MDDGDDGDWG","MGDDDGDDWL","MGGGGGGGGG"] },
    QuadrantTemplate { id: "Q7", name: "花丘高地", castle: (7, 7), location_slots: [(3, 3), (5, 6)], layout: ["MMMMMMMMMM","MLLGLMLLDG","MLGLLLMLDG","MGLLGLLGLG","MLLGLLGLLF","MLGLLGLLGF","MGLLGLLGLF","MLLGLGLLGG","MGLLGLGGCG","MGGGGGGGGG"] },
    QuadrantTemplate { id: "Q8", name: "草原水鄉", castle: (2, 2), location_slots: [(6, 5), (4, 7)], layout: ["MMMMMMMMMM","MGGGFGGGDG","MGGFGGFGDG","MGFGGFGGWG","MGGGLGFWWG","MFGGFGGWGG","MGGGGGGGCG","MGFGGGGFCG","MGGGFGGGCL","MGGGGGGGGG"] },
];

pub struct ExpandedQuadrant {
    pub cells: Vec<(i32, i32, Terrain)>,
    pub castle: (i32, i32),
    pub location_slots: [(i32, i32); 2],
}

pub fn expand_and_rotate(template: &QuadrantTemplate, rotation: QuadrantRotation) -> ExpandedQuadrant {
    let mut cells = Vec::with_capacity(100);
    for (r, row) in template.layout.iter().enumerate() {
        let chars: Vec<char> = row.chars().filter(|c| !c.is_whitespace()).collect();
        assert_eq!(chars.len(), 10, "{} row {} must be 10 cells", template.id, r);
        for (q, c) in chars.iter().enumerate() {
            let (nq, nr) = rotate_local_coord(q as i32, r as i32, rotation);
            cells.push((nq, nr, terrain_of(*c)));
        }
    }
    ExpandedQuadrant {
        cells,
        castle: rotate_local_coord(template.castle.0, template.castle.1, rotation),
        location_slots: [
            rotate_local_coord(template.location_slots[0].0, template.location_slots[0].1, rotation),
            rotate_local_coord(template.location_slots[1].0, template.location_slots[1].1, rotation),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn templates_well_formed() {
        for t in &QUADRANT_TEMPLATES {
            for rot in 0..4 {
                let e = expand_and_rotate(t, rot);
                assert_eq!(e.cells.len(), 100);
                assert!(e.cells.iter().all(|(q, r, _)| (0..10).contains(q) && (0..10).contains(r)));
            }
            // 每象限 5 種可建地形各 >=1（原碼註解宣稱 >=3，實際 Q3 沙漠 2、Q7 峽谷 1）
            let e = expand_and_rotate(t, 0);
            for terrain in Terrain::BUILDABLE {
                assert!(e.cells.iter().filter(|c| c.2 == terrain).count() >= 1, "{} {:?}", t.id, terrain);
            }
        }
    }
    #[test]
    fn rotation_roundtrip() {
        assert_eq!(rotate_local_coord(2, 2, 0), (2, 2));
        assert_eq!(rotate_local_coord(2, 2, 1), (7, 2));
        assert_eq!(rotate_local_coord(2, 2, 2), (7, 7));
        assert_eq!(rotate_local_coord(2, 2, 3), (2, 7));
    }
}
