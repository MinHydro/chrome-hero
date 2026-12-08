use glam::Vec3;
use crate::camera::Camera;
use crate::film::Film;
use crate::material::{shade_pixel, Material};
use crate::scene::Scene;
use crate::envmap::EnvMap;
use crate::sampling::Rng;
use crate::tonemap::display_color;
use crate::envsampler::EnvSampler;
use crate::trace::{trace_with, MAX_DEPTH};
use rayon::prelude::*;
use std::sync::atomic::{AtomicU32, Ordering};

pub fn render(camera: &Camera, scene: &Scene, width: u32, height: u32) -> Film {
    let mut film = Film::new(width, height);

    for y in 0..height {
        for x in 0..width {
            let s = (2.0 * (x as f32 + 0.5) / width as f32) - 1.0;
            let t = 1.0 - (2.0 * (y as f32 + 0.5) / height as f32);
            let ray = camera.get_ray(s, t);

            let color = match scene.hit(&ray, 1e-4, f32::INFINITY) {
                Some(mut rec) => {
                    rec.material = phong_equivalent(rec.material);
                    shade_pixel(&rec, &ray, scene)
                }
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

/// Point lights and Blinn-Phong know nothing about mirror or glass rays, so for the
/// "before" image a mirror becomes a shiny colored surface and glass a shiny tinted one.
/// Ordinary materials are returned unchanged.
pub fn phong_equivalent(m: Material) -> Material {
    if m.transparent {
        Material::phong(m.diffuse * 0.4, Vec3::splat(0.8), 100.0)
    } else if m.mirror.max_element() > 0.0 {
        Material::phong(m.mirror * 0.6, Vec3::splat(0.8), 64.0)
    } else if m.metalness > 0.0 {
        Material::phong(m.diffuse, Vec3::splat(0.2 + 0.6 * m.metalness), 60.0)
    } else {
        m
    }
}
pub struct IblSettings {
    pub width: u32,
    pub height: u32,
    pub samples: u32,        // paths per pixel
    pub exposure: f32,
    pub clamp: Option<f32>,  // per-sample brightness limit (fireflies); None = off
    pub importance: bool,    // aim extra rays at the bright parts of the sky
    pub progress: bool,
}

/// Limit one sample's brightness without changing its color: scale it down so its
/// largest channel is at most `max`.
pub fn clamp_sample(c: Vec3, max: f32) -> Vec3 {
    let m = c.max_element();
    if m > max { c * (max / m) } else { c }
}

/// Image-based-lighting render. Per pixel: average many random paths in LINEAR light,
/// and only then tone map (exposure, Reinhard, gamma). Rows are rendered on all CPU cores;
/// every pixel has its own seed, so the image is identical on any number of threads.
pub fn render_ibl(camera: &Camera, scene: &Scene, env: &EnvMap, settings: &IblSettings) -> Film {
    let (w, h) = (settings.width, settings.height);
    let spp = settings.samples.max(1);
    let sampler = if settings.importance { Some(EnvSampler::new(env)) } else { None };
    let rows_done = AtomicU32::new(0);

    let rows: Vec<Vec<[u8; 3]>> = (0..h)
        .into_par_iter()
        .map(|y| {
            let row = (0..w)
                .map(|x| {
                    let mut sum = Vec3::ZERO;
                    for s in 0..spp {
                        // One generator per (pixel, sample): repeatable, and independent of thread order.
                        let mut rng = Rng::for_pixel(x, y, s);
                        let (jx, jy) = (rng.next_f32(), rng.next_f32()); // jitter inside the pixel
                        let sx = 2.0 * (x as f32 + jx) / w as f32 - 1.0;
                        let ty = 1.0 - 2.0 * (y as f32 + jy) / h as f32;
                        let ray = camera.get_ray(sx, ty);

                        let mut c = trace_with(&ray, scene, env, sampler.as_ref(), &mut rng, MAX_DEPTH, None);
                        if !c.is_finite() {
                            c = Vec3::ZERO; // never let one NaN poison a pixel
                        }
                        if let Some(max) = settings.clamp {
                            c = clamp_sample(c, max);
                        }
                        sum += c;
                    }
                    display_color(sum / spp as f32, settings.exposure)
                })
                .collect();
            let done = rows_done.fetch_add(1, Ordering::Relaxed) + 1;
            if settings.progress && done % 40 == 0 {
                eprintln!("{done} of {h} rows done");
            }
            row
        })
        .collect();

    let mut film = Film::new(w, h);
    for (y, row) in rows.iter().enumerate() {
        for (x, color) in row.iter().enumerate() {
            film.set_pixel(x as u32, y as u32, *color);
        }
    }
    film
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(clamp: Option<f32>) -> IblSettings {
        IblSettings { width: 4, height: 3, samples: 3, exposure: 2.0, clamp, importance: false, progress: false }
    }

    fn empty_scene() -> Scene {
        Scene { shapes: vec![], lights: vec![], ambient: Vec3::ZERO, background: Vec3::ZERO }
    }

    #[test]
    fn empty_scene_shows_the_sky_tone_mapped() {
        let env = EnvMap::from_pixels(2, 2, vec![Vec3::splat(0.5); 4]);
        let cam = Camera::new(Vec3::ZERO, -Vec3::Z, Vec3::Y, 50.0, 4.0 / 3.0);
        let film = render_ibl(&cam, &empty_scene(), &env, &settings(None));
        let expected = display_color(Vec3::splat(0.5), 2.0);
        for y in 0..3 {
            for x in 0..4 {
                assert_eq!(film.get_pixel(x, y), expected);
            }
        }
    }

    #[test]
    fn clamp_keeps_the_color_and_limits_the_brightness() {
        let c = clamp_sample(Vec3::new(100.0, 50.0, 10.0), 20.0);
        assert!((c.max_element() - 20.0).abs() < 1e-4);
        assert!((c.y / c.x - 0.5).abs() < 1e-5);
        assert_eq!(clamp_sample(Vec3::new(1.0, 2.0, 3.0), 20.0), Vec3::new(1.0, 2.0, 3.0));
    }

    #[test]
    fn a_very_bright_sun_is_tamed_by_the_clamp_but_not_without_it() {
        let env = EnvMap::from_pixels(2, 2, vec![Vec3::splat(2000.0); 4]);
        let cam = Camera::new(Vec3::ZERO, -Vec3::Z, Vec3::Y, 50.0, 4.0 / 3.0);
        let mut s = settings(Some(20.0));
        s.samples = 1;
        let tamed = render_ibl(&cam, &empty_scene(), &env, &s);
        let raw = render_ibl(&cam, &empty_scene(), &env, &IblSettings { clamp: None, ..s });
        // Both are near white, but the clamped pixel is a touch darker after tone mapping.
        assert!(tamed.get_pixel(0, 0)[0] < raw.get_pixel(0, 0)[0]);
    }

    #[test]
    fn rendering_twice_gives_the_same_image() {
        let env = EnvMap::axis_test_map();
        let cam = Camera::new(Vec3::ZERO, -Vec3::Z, Vec3::Y, 50.0, 4.0 / 3.0);
        let a = render_ibl(&cam, &empty_scene(), &env, &settings(None));
        let b = render_ibl(&cam, &empty_scene(), &env, &settings(None));
        for y in 0..3 {
            for x in 0..4 {
                assert_eq!(a.get_pixel(x, y), b.get_pixel(x, y));
            }
        }
    }

    #[test]
    fn one_thread_and_many_threads_give_the_same_image() {
        let env = EnvMap::axis_test_map();
        let (scene, camera) = crate::scenes::sphere_scene(4.0 / 3.0);
        let st = IblSettings { width: 24, height: 18, samples: 4, exposure: 1.0, clamp: Some(20.0), importance: true, progress: false };
        let one = rayon::ThreadPoolBuilder::new().num_threads(1).build().unwrap().install(|| render_ibl(&camera, &scene, &env, &st));
        let many = rayon::ThreadPoolBuilder::new().num_threads(4).build().unwrap().install(|| render_ibl(&camera, &scene, &env, &st));
        for y in 0..18 {
            for x in 0..24 {
                assert_eq!(one.get_pixel(x, y), many.get_pixel(x, y), "pixel ({x}, {y})");
            }
        }
    }
        #[test]
    fn ordinary_materials_pass_through_unchanged() {
        let m = Material::phong(Vec3::new(0.2, 0.4, 0.6), Vec3::splat(0.5), 30.0);
        let p = phong_equivalent(m);
        assert_eq!((p.diffuse, p.specular, p.shininess), (m.diffuse, m.specular, m.shininess));
    }

    #[test]
    fn mirror_and_glass_become_ordinary_shiny_materials() {
        for m in [Material::chrome(), Material::glass(1.5, Vec3::ONE)] {
            let p = phong_equivalent(m);
            assert!(!p.transparent && p.mirror == Vec3::ZERO);
            assert!(p.diffuse.max_element() > 0.0 && p.specular.max_element() > 0.0);
        }
    }

    #[test]
    fn a_chrome_ball_under_a_point_light_is_not_black() {
        let ball: Box<dyn crate::shape::Shape> =
            Box::new(crate::sphere::Sphere::new(Vec3::new(0.0, 0.0, -5.0), 1.0, Material::chrome()));
        let scene = Scene {
            shapes: vec![ball],
            lights: vec![crate::scene::PointLight { position: Vec3::new(0.0, 2.0, 2.0), intensity: Vec3::ONE }],
            ambient: Vec3::ZERO,
            background: Vec3::ZERO,
        };
        let cam = Camera::new(Vec3::ZERO, -Vec3::Z, Vec3::Y, 50.0, 4.0 / 3.0);
        let film = render(&cam, &scene, 8, 6);
        assert!(film.get_pixel(4, 3)[0] > 0);
    }
}

