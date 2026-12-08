//! HDR environment map: a photograph of the light, looked up by direction.
//!
//! This follows the Image-Based Lighting lecture:
//!   u = atan2(d.x, -d.z) / 2*pi + 0.5      (around the vertical axis; straight ahead = -z = 0.5)
//!   v = acos(d.y) / pi                     (0 = straight up, 1 = straight down)
//! u wraps around (left and right edges are neighbours); v is clamped.

use glam::Vec3;
use std::f32::consts::{PI, TAU};

/// Returned when a direction is NaN, so a broken lookup shows up as solid magenta.
pub const NAN_COLOR: Vec3 = Vec3::new(1.0, 0.0, 1.0);

pub struct EnvMap {
    width: usize,
    height: usize,
    pixels: Vec<Vec3>, // linear light, row-major, row 0 = straight up
    rotation: f32,     // radians; spins the map around the vertical axis
}

/// Unit direction -> (u, v), both in 0..=1 (before any rotation).
/// The clamp matters: rounding can make d.y = 1.0000001, and acos of that is NaN.
pub fn direction_to_uv(d: Vec3) -> (f32, f32) {
    let phi = d.x.atan2(-d.z); // -PI ..= PI
    let u = phi / TAU + 0.5;
    let theta = d.y.clamp(-1.0, 1.0).acos(); // 0 ..= PI
    let v = theta / PI;
    (u, v)
}

/// The inverse of `direction_to_uv`: where in the picture a direction lives.
pub fn uv_to_direction(u: f32, v: f32) -> Vec3 {
    let phi = (u - 0.5) * TAU;
    let theta = v * PI;
    Vec3::new(theta.sin() * phi.sin(), theta.cos(), -theta.sin() * phi.cos())
}

impl EnvMap {
    pub fn from_pixels(width: usize, height: usize, pixels: Vec<Vec3>) -> EnvMap {
        assert!(width > 0 && height > 0, "environment map must not be empty");
        assert_eq!(pixels.len(), width * height, "pixel count must be width * height");
        EnvMap { width, height, pixels, rotation: 0.0 }
    }

    /// Loads a Radiance `.hdr` file (values are real light levels, often far above 1).
    /// Note: `image::open` would squash an HDR file to 8 bits with gamma applied, throwing the
    /// brightness away, so this uses the dedicated HDR decoder.
    pub fn load(path: &str) -> Result<EnvMap, String> {
        use image::codecs::hdr::HdrDecoder;
        let file = std::fs::File::open(path)
            .map_err(|e| format!("can't load environment map {path}: {e}"))?;
        let decoder = HdrDecoder::new(std::io::BufReader::new(file))
            .map_err(|e| format!("can't load environment map {path}: {e}"))?;
        let meta = decoder.metadata();
        let (w, h) = (meta.width as usize, meta.height as usize);
        let data = decoder
            .read_image_hdr()
            .map_err(|e| format!("can't load environment map {path}: {e}"))?;
        let pixels = data.iter().map(|p| Vec3::new(p[0], p[1], p[2])).collect();
        Ok(EnvMap::from_pixels(w, h, pixels))
    }

    /// Spin the sky around the vertical axis (radians) to choose where the sun sits.
    pub fn with_rotation(mut self, radians: f32) -> EnvMap {
        self.rotation = radians;
        self
    }

    /// A map made of colors that encode direction, for catching a mirrored or rotated world:
    /// r grows toward +x, g toward +y (up), b toward -z (ahead). Not a photograph.
    #[cfg(test)]
    pub fn axis_test_map() -> EnvMap {
        let (w, h) = (128usize, 64usize);
        let mut pixels = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let d = uv_to_direction((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
                pixels.push(Vec3::new(0.5 + 0.5 * d.x, 0.5 + 0.5 * d.y, 0.5 - 0.5 * d.z));
            }
        }
        EnvMap::from_pixels(w, h, pixels)
    }

    pub fn rotation(&self) -> f32 { self.rotation }
    pub fn width(&self) -> usize { self.width }
    pub fn height(&self) -> usize { self.height }
    pub fn pixel(&self, x: usize, y: usize) -> Vec3 { self.pixels[y * self.width + x] }

    /// The brightest channel value anywhere in the map (the sun, for a sky).
    pub fn max_value(&self) -> f32 {
        self.pixels.iter().fold(0.0f32, |m, p| m.max(p.max_element()))
    }

    /// Bilinear lookup, like any texture. u wraps around; v is clamped.
    pub fn sample(&self, u: f32, v: f32) -> Vec3 {
        // Texel centers sit at (i + 0.5) / size, so shift by half a texel.
        let x = u * self.width as f32 - 0.5;
        let y = v * self.height as f32 - 0.5;
        let (fx0, fy0) = (x.floor(), y.floor());
        let (fx, fy) = (x - fx0, y - fy0);
        let (x0, y0) = (fx0 as i64, fy0 as i64);
        let (w, h) = (self.width as i64, self.height as i64);
        let col = |i: i64| i.rem_euclid(w) as usize; // wraps
        let row = |j: i64| j.clamp(0, h - 1) as usize; // does not wrap
        let at = |i: i64, j: i64| self.pixels[row(j) * self.width + col(i)];
        let top = at(x0, y0).lerp(at(x0 + 1, y0), fx);
        let bottom = at(x0, y0 + 1).lerp(at(x0 + 1, y0 + 1), fx);
        top.lerp(bottom, fy)
    }

    /// What light arrives from direction `d`? (`d` need not be normalized.)
    pub fn environment(&self, d: Vec3) -> Vec3 {
        let d = d.normalize();
        if !d.is_finite() {
            return NAN_COLOR;
        }
        let (u, v) = direction_to_uv(d);
        self.sample(u + self.rotation / TAU, v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32, tol: f32) -> bool { (a - b).abs() <= tol }

    #[test]
    fn lecture_example_direction() {
        // Lecture: d = (0.5, 0.707, -0.5) gives u = 0.625, v = 0.25.
        let d = Vec3::new(0.5, std::f32::consts::FRAC_1_SQRT_2, -0.5);
        let (u, v) = direction_to_uv(d);
        assert!(close(u, 0.625, 1e-4), "u = {u}");
        assert!(close(v, 0.25, 1e-4), "v = {v}");
    }

    #[test]
    fn lecture_quick_checks() {
        let (u, v) = direction_to_uv(Vec3::new(0.0, 0.0, -1.0)); // straight ahead
        assert!(close(u, 0.5, 1e-5) && close(v, 0.5, 1e-5));
        let (u, v) = direction_to_uv(Vec3::new(1.0, 0.0, 0.0)); // directly right
        assert!(close(u, 0.75, 1e-5) && close(v, 0.5, 1e-5));
        let (_, v) = direction_to_uv(Vec3::Y); // straight up
        assert!(close(v, 0.0, 1e-5));
        let (_, v) = direction_to_uv(-Vec3::Y); // straight down
        assert!(close(v, 1.0, 1e-5));
    }

    #[test]
    fn uv_direction_round_trip() {
        for i in 1..20 {
            for j in 1..10 {
                let (u, v) = (i as f32 / 20.0, j as f32 / 10.0);
                let (u2, v2) = direction_to_uv(uv_to_direction(u, v));
                assert!(close(u, u2, 1e-4) && close(v, v2, 1e-4), "({u},{v}) -> ({u2},{v2})");
            }
        }
    }

    #[test]
    fn acos_rounding_does_not_produce_nan() {
        let (u, v) = direction_to_uv(Vec3::new(0.0, 1.0000001, 0.0));
        assert!(u.is_finite() && v.is_finite());
        let (_, v) = direction_to_uv(Vec3::new(0.0, -1.0000001, 0.0));
        assert!(v.is_finite());
    }

    #[test]
    fn u_wraps_across_the_seam() {
        // 4 columns: column 0 is 1.0, the others 0. Looking up u = 0 sits between column 3 and column 0.
        let mut px = vec![Vec3::ZERO; 4];
        px[0] = Vec3::ONE;
        let map = EnvMap::from_pixels(4, 1, px);
        let s = map.sample(0.0, 0.5);
        assert!(close(s.x, 0.5, 1e-5), "seam sample = {}", s.x);
        assert!(close(map.sample(0.0, 0.5).x, map.sample(1.0, 0.5).x, 1e-5));
    }

    #[test]
    fn v_clamps_at_the_poles() {
        // Two rows: top is 1.0, bottom is 0. Above the top row must not wrap to the bottom.
        let map = EnvMap::from_pixels(1, 2, vec![Vec3::ONE, Vec3::ZERO]);
        assert!(close(map.sample(0.5, 0.0).x, 1.0, 1e-5));
        assert!(close(map.sample(0.5, 1.0).x, 0.0, 1e-5));
    }

    #[test]
    fn hdr_values_above_one_are_kept() {
        let map = EnvMap::from_pixels(2, 2, vec![Vec3::splat(2061.0); 4]);
        assert!(close(map.environment(Vec3::new(0.3, 0.2, -1.0)).x, 2061.0, 1e-2));
        assert!(close(map.max_value(), 2061.0, 1e-2));
    }

    #[test]
    fn nan_direction_is_magenta() {
        let map = EnvMap::axis_test_map();
        assert_eq!(map.environment(Vec3::NAN), NAN_COLOR);
        assert_eq!(map.environment(Vec3::ZERO), NAN_COLOR);
    }

    #[test]
    fn test_map_is_not_mirrored() {
        // This is the "mirrored world" bug check: +x must be red-ish, -x not; ahead (-z) is blue-ish.
        let map = EnvMap::axis_test_map();
        let right = map.environment(Vec3::X);
        let left = map.environment(-Vec3::X);
        let ahead = map.environment(-Vec3::Z);
        let behind = map.environment(Vec3::Z);
        let up = map.environment(Vec3::Y);
        assert!(right.x > 0.95 && left.x < 0.05, "right.x = {}, left.x = {}", right.x, left.x);
        assert!(ahead.z > 0.95 && behind.z < 0.05, "ahead.z = {}, behind.z = {}", ahead.z, behind.z);
        assert!(up.y > 0.95);
    }

    #[test]
    fn rotation_by_pi_swaps_ahead_and_behind() {
        let plain = EnvMap::axis_test_map();
        let spun = EnvMap::axis_test_map().with_rotation(PI);
        let a = spun.environment(-Vec3::Z);
        let b = plain.environment(Vec3::Z);
        assert!((a - b).length() < 1e-3, "{a:?} vs {b:?}");
    }

    #[test]
    fn hdr_file_round_trip() {
        use image::codecs::hdr::HdrEncoder;
        use image::Rgb;
        let (w, h) = (8usize, 4usize);
        let mut data = vec![Rgb([2.0f32, 0.5, 0.25]); w * h];
        data[5] = Rgb([100.0, 80.0, 60.0]);
        let path = std::env::temp_dir().join(format!("chrome_hero_test_{}.hdr", std::process::id()));
        let file = std::io::BufWriter::new(std::fs::File::create(&path).unwrap());
        HdrEncoder::new(file).encode(&data, w, h).unwrap();

        let map = EnvMap::load(path.to_str().unwrap()).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!((map.width(), map.height()), (w, h));
        assert!(close(map.pixel(0, 0).x, 2.0, 0.05), "pixel(0,0) = {:?}", map.pixel(0, 0));
        assert!(close(map.pixel(5, 0).x, 100.0, 2.0), "bright pixel = {}", map.pixel(5, 0).x);
        assert!(map.max_value() > 90.0);
    }

    #[test]
    fn missing_file_gives_a_clear_error() {
        let err = EnvMap::load("assets/does_not_exist.hdr").err().unwrap();
        assert!(err.contains("does_not_exist.hdr"), "{err}");
    }
}
