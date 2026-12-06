//! Turn computed light (0 to thousands) into display bytes.
//! Order, from the Image-Based Lighting lecture: exposure, then Reinhard, then gamma.
//! Average the samples of a pixel FIRST (in linear light) and tone map LAST.

use glam::Vec3;

pub const GAMMA: f32 = 2.2;

/// exposure -> Reinhard c / (1 + c) -> gamma 1 / 2.2. Output is in 0..1.
/// Negative or NaN input becomes 0 (a NaN pixel shows black, never garbage).
pub fn tone_map(color: Vec3, exposure: f32) -> Vec3 {
    let c = (color * exposure).max(Vec3::ZERO); // f32::max turns NaN into 0
    let c = c / (Vec3::ONE + c);
    c.powf(1.0 / GAMMA)
}

/// 0..1 to bytes, rounded.
pub fn to_bytes(c: Vec3) -> [u8; 3] {
    let c = c.clamp(Vec3::ZERO, Vec3::ONE);
    [
        (c.x * 255.0).round() as u8,
        (c.y * 255.0).round() as u8,
        (c.z * 255.0).round() as u8,
    ]
}

/// Linear light -> display bytes.
pub fn display_color(color: Vec3, exposure: f32) -> [u8; 3] {
    to_bytes(tone_map(color, exposure))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lecture_worked_example() {
        // color 8.0, exposure 0.5: 4.0 -> 0.8 -> 0.90 -> byte 230
        let c = tone_map(Vec3::splat(8.0), 0.5);
        assert!((c.x - 0.90).abs() < 0.005, "{}", c.x);
        assert_eq!(display_color(Vec3::splat(8.0), 0.5), [230, 230, 230]);
    }

    #[test]
    fn black_stays_black() {
        assert_eq!(display_color(Vec3::ZERO, 1.0), [0, 0, 0]);
    }

    #[test]
    fn huge_values_do_not_clip_to_the_same_white() {
        // The point of tone mapping: a sky of 3 and a sun of 2000 stay different.
        let sky = tone_map(Vec3::splat(3.0), 1.0).x;
        let sun = tone_map(Vec3::splat(2000.0), 1.0).x;
        assert!(sun > sky);
        assert!(sun <= 1.0);
    }

    #[test]
    fn brighter_input_never_gives_darker_output() {
        let mut last = -1.0;
        for i in 0..200 {
            let v = tone_map(Vec3::splat(i as f32 * 0.5), 1.0).x;
            assert!(v >= last);
            last = v;
        }
    }

    #[test]
    fn exposure_in_stops_doubles_the_light() {
        // Same result for (c, exposure 2) and (2c, exposure 1).
        let a = tone_map(Vec3::splat(0.3), 2.0);
        let b = tone_map(Vec3::splat(0.6), 1.0);
        assert!((a - b).length() < 1e-6);
    }

    #[test]
    fn nan_and_negative_become_black() {
        assert_eq!(display_color(Vec3::NAN, 1.0), [0, 0, 0]);
        assert_eq!(display_color(Vec3::splat(-5.0), 1.0), [0, 0, 0]);
    }
}
