use glam::Vec3;
use crate::camera::Camera;
use crate::film::Film;
use crate::material::shade_pixel;
use crate::scene::Scene;

pub fn render(camera: &Camera, scene: &Scene, width: u32, height: u32) -> Film {
    let mut film = Film::new(width, height);

    for y in 0..height {
        for x in 0..width {
            let s = (2.0 * (x as f32 + 0.5) / width as f32) - 1.0;
            let t = 1.0 - (2.0 * (y as f32 + 0.5) / height as f32);
            let ray = camera.get_ray(s, t);

            let color = match scene.hit(&ray, 1e-4, f32::INFINITY) {
                Some(rec) => shade_pixel(&rec, &ray, scene),
                None => scene.background,
            };
            film.set_pixel(x, y, to_rgb8(color));
        }
    }
    film
}

/// Clamp to [0,1], apply a gamma curve, then convert to bytes.
/// Gamma (about 1/2.2) makes the lighting look natural on screen.
fn to_rgb8(c: Vec3) -> [u8; 3] {
    let c = c.clamp(Vec3::ZERO, Vec3::ONE).powf(1.0 / 2.2);
    [
        (c.x * 255.0).round() as u8,
        (c.y * 255.0).round() as u8,
        (c.z * 255.0).round() as u8,
    ]
}