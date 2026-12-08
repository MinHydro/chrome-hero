//! Image textures: bilinear lookup by (u, v), from the Texture Mapping lecture.
//! Pixels stay as bytes (a 4096 x 4096 map as floats would take about 200 MB).

use glam::Vec3;

pub struct Texture {
    width: usize,
    height: usize,
    pixels: Vec<[u8; 3]>, // row 0 = top of the picture
    lut: Vec<f32>,        // byte -> linear light (gamma decoded for color maps)
}

/// sRGB byte -> linear light.
fn srgb_to_linear(b: u8) -> f32 {
    let c = b as f32 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

impl Texture {
    /// `srgb` = true for color maps (gamma encoded); false for data maps like metalness.
    pub fn from_pixels(width: usize, height: usize, pixels: Vec<[u8; 3]>, srgb: bool) -> Texture {
        assert!(width > 0 && height > 0 && pixels.len() == width * height);
        let lut = (0..=255u8)
            .map(|b| if srgb { srgb_to_linear(b) } else { b as f32 / 255.0 })
            .collect();
        Texture { width, height, pixels, lut }
    }

    pub fn load(path: &str, srgb: bool) -> Result<Texture, String> {
        let img = image::open(path)
            .map_err(|e| format!("can't load texture {path}: {e}"))?
            .to_rgb8();
        let (w, h) = (img.width() as usize, img.height() as usize);
        let pixels = img.pixels().map(|p| p.0).collect();
        Ok(Texture::from_pixels(w, h, pixels, srgb))
    }

    fn texel(&self, x: i64, y: i64) -> Vec3 {
        let xi = x.rem_euclid(self.width as i64) as usize;
        let yi = y.rem_euclid(self.height as i64) as usize;
        let p = self.pixels[yi * self.width + xi];
        Vec3::new(self.lut[p[0] as usize], self.lut[p[1] as usize], self.lut[p[2] as usize])
    }

    /// Bilinear lookup. (u, v) = (0, 0) is the bottom-left of the picture (OBJ convention).
    /// Both coordinates wrap around.
    pub fn sample(&self, u: f32, v: f32) -> Vec3 {
        let x = u * self.width as f32 - 0.5; // texel centers sit at (i + 0.5) / size
        let y = (1.0 - v) * self.height as f32 - 0.5; // v goes up, picture rows go down
        let (fx0, fy0) = (x.floor(), y.floor());
        let (fx, fy) = (x - fx0, y - fy0);
        let (x0, y0) = (fx0 as i64, fy0 as i64);
        let top = self.texel(x0, y0).lerp(self.texel(x0 + 1, y0), fx);
        let bottom = self.texel(x0, y0 + 1).lerp(self.texel(x0 + 1, y0 + 1), fx);
        top.lerp(bottom, fy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two_by_two() -> Texture {
        // top row: red, green; bottom row: blue, white (linear, no gamma)
        Texture::from_pixels(2, 2, vec![[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 255]], false)
    }

    #[test]
    fn texel_centers_return_exact_colors_and_v_points_up() {
        let t = two_by_two();
        assert!((t.sample(0.25, 0.75) - Vec3::new(1.0, 0.0, 0.0)).length() < 1e-5);
        assert!((t.sample(0.75, 0.75) - Vec3::new(0.0, 1.0, 0.0)).length() < 1e-5);
        assert!((t.sample(0.25, 0.25) - Vec3::new(0.0, 0.0, 1.0)).length() < 1e-5);
        assert!((t.sample(0.75, 0.25) - Vec3::ONE).length() < 1e-5);
    }

    #[test]
    fn halfway_blends_neighbours_and_wrapping_works() {
        let t = two_by_two();
        let mid = t.sample(0.5, 0.75); // between red and green on the top row
        assert!((mid - Vec3::new(0.5, 0.5, 0.0)).length() < 1e-5, "{mid:?}");
        assert!((t.sample(1.25, 0.75) - t.sample(0.25, 0.75)).length() < 1e-5);
        assert!((t.sample(0.25, 1.75) - t.sample(0.25, 0.75)).length() < 1e-5);
    }

    #[test]
    fn srgb_bytes_become_linear_light() {
        let t = Texture::from_pixels(1, 1, vec![[0, 128, 255]], true);
        let c = t.sample(0.5, 0.5);
        assert!(c.x == 0.0 && (c.z - 1.0).abs() < 1e-5);
        assert!((c.y - 0.2158).abs() < 0.002, "{}", c.y); // sRGB 128 is about 0.216 in linear light
    }

    #[test]
    fn missing_file_names_the_path() {
        let err = Texture::load("assets/helmet/nope.png", true).err().unwrap();
        assert!(err.contains("nope.png"), "{err}");
    }
}
