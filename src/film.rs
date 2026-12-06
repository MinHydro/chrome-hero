use image::{RgbImage, Rgb};

pub struct Film {
    width: u32,
    height: u32,
    image: RgbImage,
}

impl Film {
    pub fn new(width: u32, height: u32) -> Self {
        Film { width, height, image: RgbImage::new(width, height) }
    }

    pub fn set_pixel(&mut self, x: u32, y: u32, color: [u8; 3]) {
        self.image.put_pixel(x, y, Rgb(color));
    }

    pub fn get_pixel(&self, x: u32, y: u32) -> [u8; 3] {
        self.image.get_pixel(x, y).0
    }

    pub fn save(&self, path: &str) -> Result<(), image::ImageError> {
        self.image.save(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_then_get_matches() {
        let mut film = Film::new(4, 4);
        film.set_pixel(1, 2, [255, 0, 0]);
        assert_eq!(film.get_pixel(1, 2), [255, 0, 0]);
    }
}