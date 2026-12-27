//! Original 16 × 16 emblems for the optional shared and latent skill sheets.
//! Four per row in emblems.txt. The game files always take precedence.
use eframe::egui::{Color32, ColorImage};

const ART: &str = include_str!("emblems.txt");

pub(super) fn image(path: &str, index: u32) -> Option<ColorImage> {
    let cell = match path {
        "Character/Common/SkillIcon.img" => match index {
            0 => 0,    // 后跳
            46 => 1,   // 受身蹲伏
            128 => 2,  // 技能连招
            6 => 3,    // 跃翔
            127 => 4,  // 防具精通
            76 => 5,   // 基础精通
            34 => 6,   // 暴击
            123 => 7,  // 强化后跳
            118 => 8,  // 超卓之心
            116 => 9,  // 顿悟
            120 => 10, // 觉醒之抉择
            _ => return None,
        },
        "Character/LatentAbilityIcon.img" if index == 0 => 11,
        _ => return None,
    };

    let mut icon = ColorImage::filled([36, 36], Color32::BLACK);
    for y in 1..35 {
        for x in 1..35 {
            let value = 13 + ((x ^ y) & 7) as u8;
            icon[(x, y)] = Color32::from_rgb(value, value, value + 2);
        }
    }
    for (y, line) in ART.lines().skip(cell / 4 * 16).take(16).enumerate() {
        let left = cell % 4 * 17;
        for (x, byte) in line.as_bytes()[left..left + 16].iter().enumerate() {
            let [r, g, b]: [u8; 3] = match byte {
                b'.' => continue,
                b'#' => [255, 226, 118],
                b'+' => [255, 177, 49],
                b'o' => [187, 93, 21],
                b'r' => [215, 49, 19],
                b'*' => [255, 252, 225],
                b'x' => [88, 218, 252],
                b'b' => [43, 117, 188],
                b's' => [166, 185, 201],
                b'd' => [69, 80, 109],
                _ => return None,
            };
            let (x, y) = (x * 2 + 2, y * 2 + 2);
            icon[(x, y)] = Color32::from_rgb(r, g.saturating_add(18), b.saturating_add(22));
            let base = Color32::from_rgb(r, g, b);
            icon[(x + 1, y)] = base;
            icon[(x, y + 1)] = base;
            icon[(x + 1, y + 1)] = Color32::from_rgb(r - r / 8, g - g / 8, b - b / 8);
            icon[(x + 2, y + 2)] = Color32::BLACK;
        }
    }
    Some(icon)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_designs_have_full_rows_and_distinguishable_silhouettes() {
        assert_eq!(ART.lines().count(), 48);
        assert!(
            ART.lines()
                .all(|r| r.len() == 67 && r.split(' ').all(|s| s.len() == 16))
        );
        let mut silhouettes = std::collections::HashSet::new();
        for skill in dnf_skills::six_profession_catalog().skills() {
            if let Some(icon) = image(&skill.icon.0, skill.icon.1) {
                let mask: Vec<_> = icon
                    .pixels()
                    .iter()
                    .map(|c| c.r().max(c.g()).max(c.b()) > 96)
                    .collect();
                assert!(mask.iter().filter(|&&bright| bright).count() > 150);
                silhouettes.insert(mask);
            }
        }
        assert_eq!(silhouettes.len(), 12);
    }
}
