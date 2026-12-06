//! Repeatable random numbers and cosine-weighted directions.
//! We write our own tiny generator (SplitMix64) so no extra crate is needed.

use glam::Vec3;
use std::f32::consts::TAU;

pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng { state: seed }
    }

    /// One generator per (pixel, sample). The same pixel and sample number always
    /// give the same numbers, so renders are repeatable in any thread order.
    pub fn for_pixel(x: u32, y: u32, sample: u32) -> Rng {
        Rng::new((x as u64) | ((y as u64) << 21) | ((sample as u64) << 42))
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A float in [0, 1). Uses the top 24 bits, which an f32 can hold exactly.
    pub fn next_f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// A random unit direction in the hemisphere around the unit vector `n`,
/// chosen more often near `n` than near the horizon (probability proportional to cos theta).
/// Recipe from the lecture: pick a point on a disc, then lift it onto the hemisphere.
pub fn cosine_direction(n: Vec3, rng: &mut Rng) -> Vec3 {
    let u1 = rng.next_f32();
    let u2 = rng.next_f32();
    let r = u1.sqrt();
    let phi = TAU * u2;
    let (x, y, z) = (r * phi.cos(), r * phi.sin(), (1.0 - u1).sqrt());
    let t = n.any_orthonormal_vector();
    let b = n.cross(t);
    (t * x + b * y + n * z).normalize()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_gives_same_numbers() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..100 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn different_pixels_give_different_numbers() {
        let a = Rng::for_pixel(10, 20, 0).next_u64();
        let b = Rng::for_pixel(11, 20, 0).next_u64();
        let c = Rng::for_pixel(10, 21, 0).next_u64();
        let d = Rng::for_pixel(10, 20, 1).next_u64();
        assert!(a != b && a != c && a != d && b != c);
    }

    #[test]
    fn floats_stay_in_zero_to_one_and_average_a_half() {
        let mut rng = Rng::new(7);
        let mut sum = 0.0f64;
        let n = 200_000;
        for _ in 0..n {
            let f = rng.next_f32();
            assert!((0.0..1.0).contains(&f));
            sum += f as f64;
        }
        let mean = sum / n as f64;
        assert!((mean - 0.5).abs() < 0.005, "mean = {mean}");
    }

    #[test]
    fn cosine_directions_are_unit_and_above_the_surface() {
        let mut rng = Rng::new(1);
        for n in [Vec3::Y, Vec3::new(1.0, 2.0, -3.0).normalize(), -Vec3::Z, Vec3::new(0.0, -1.0, 0.0)] {
            for _ in 0..2000 {
                let d = cosine_direction(n, &mut rng);
                assert!((d.length() - 1.0).abs() < 1e-4);
                assert!(d.dot(n) >= -1e-5, "direction below the surface");
            }
        }
    }

    #[test]
    fn cosine_weighting_has_the_right_average() {
        // For directions chosen in proportion to cos(theta), the average of cos(theta) is 2/3.
        // (Uniform hemisphere directions would average 1/2, so this catches the wrong distribution.)
        let mut rng = Rng::new(99);
        let n = Vec3::new(0.3, 0.8, -0.5).normalize();
        let count = 200_000;
        let mut sum = 0.0f64;
        for _ in 0..count {
            sum += cosine_direction(n, &mut rng).dot(n) as f64;
        }
        let mean = sum / count as f64;
        assert!((mean - 2.0 / 3.0).abs() < 0.005, "mean cos = {mean}");
    }
}
