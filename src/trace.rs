//! Follow one ray through the scene and return the light it carries (linear, can exceed 1).
//!
//!   miss     -> the environment map in that direction (the Image-Based Lighting lecture)
//!   mirror   -> reflect, and tint by the mirror color
//!   glass    -> refract or reflect, chosen at random in proportion to Fresnel (Schlick)
//!   diffuse  -> one random cosine-weighted direction; the pixel average over many samples
//!               converges to the light from the whole hemisphere
//!
//! `depth` counts the bounces still allowed. A ray that has used them all and hits
//! something returns black; a ray that misses always sees the sky.

use glam::Vec3;
use std::f32::consts::PI;
use crate::envmap::EnvMap;
use crate::envsampler::EnvSampler;
use crate::ray::Ray;
use crate::refract::{fresnel_cos, reflect, refract, schlick};
use crate::sampling::{cosine_direction, Rng};
use crate::scene::Scene;
use crate::shape::HitRecord;

pub const MAX_DEPTH: u32 = 8;
const T_MIN: f32 = 1e-4; // ignore hits closer than this, so a ray does not re-hit the surface it left

/// Plain tracing: diffuse surfaces gather light only by a random cosine-weighted bounce.
#[cfg(test)]
pub fn trace(ray: &Ray, scene: &Scene, env: &EnvMap, rng: &mut Rng, depth: u32) -> Vec3 {
    trace_with(ray, scene, env, None, rng, depth, None)
}

/// Tracing with optional importance sampling of the sky.
///
/// With a `sampler`, a diffuse surface also aims one ray straight at a bright part of the sky
/// (the sun). Both ways of finding the sky are combined with multiple importance sampling (MIS)
/// so the sun is never counted twice: each way gets the weight  its_pdf / (sum of both pdfs).
/// `bsdf_pdf` is the pdf of the cosine bounce that produced this ray, when that is the case;
/// after a mirror or glass bounce it is None, because light sampling cannot reach the sky
/// through them and the bounce must keep full weight.
pub fn trace_with(
    ray: &Ray,
    scene: &Scene,
    env: &EnvMap,
    sampler: Option<&EnvSampler>,
    rng: &mut Rng,
    depth: u32,
    bsdf_pdf: Option<f32>,
) -> Vec3 {
    let d = ray.direction().normalize();
    let hit = match scene.hit(ray, T_MIN, f32::INFINITY) {
        Some(h) => h,
        None => {
            let sky = env.environment(d);
            return match (sampler, bsdf_pdf) {
                (Some(s), Some(pb)) => sky * (pb / (pb + s.pdf(d))), // MIS weight of the bounce
                _ => sky,
            };
        }
    };
    if depth == 0 {
        return Vec3::ZERO;
    }
    let m = hit.material;
    let n = hit.normal;

    if m.transparent {
        return trace_glass(&hit, d, scene, env, sampler, rng, depth);
    }
    if m.mirror.max_element() > 0.0 {
        let bounce = Ray::new(hit.point, reflect(d, n));
        return m.mirror * trace_with(&bounce, scene, env, sampler, rng, depth - 1, None);
    }
    // Metal from a texture: with probability = metalness take a mirror bounce tinted by the
    // albedo, otherwise fall through to the diffuse code below. Each choice carries its own
    // probability, so the average of many samples is metalness * mirror + (1 - metalness) * matte.
    if m.metalness > 0.0 && rng.next_f32() < m.metalness {
        let bounce = Ray::new(hit.point, reflect(d, n));
        return m.diffuse * trace_with(&bounce, scene, env, sampler, rng, depth - 1, None);
    }

    // Diffuse. Light found by aiming at the sky (only with a sampler):
    //   albedo / pi * L * cos / pdf_light * weight_light, where weight_light = pl / (pl + pb)
    let mut color = Vec3::ZERO;
    if let Some(s) = sampler {
        let (l, pl) = s.sample(rng);
        let cos = n.dot(l);
        if cos > 0.0 && pl > 0.0 && !scene.occluded(&Ray::new(hit.point, l), f32::INFINITY) {
            let pb = cos / PI;
            color += m.diffuse * env.environment(l) * (cos / PI) / (pl + pb);
        }
    }
    // Light found by a random cosine-weighted bounce.
    let dir = cosine_direction(n, rng);
    let pb = dir.dot(n).max(0.0) / PI;
    let bounce = Ray::new(hit.point, dir);
    let indirect = trace_with(&bounce, scene, env, sampler, rng, depth - 1, sampler.map(|_| pb));
    color + m.diffuse * indirect
}

fn trace_glass(hit: &HitRecord, d: Vec3, scene: &Scene, env: &EnvMap, sampler: Option<&EnvSampler>, rng: &mut Rng, depth: u32) -> Vec3 {
    let m = hit.material;
    let n = hit.normal; // already faces the incoming ray
    let entering = hit.front_face;
    let eta = if entering { 1.0 / m.ior } else { m.ior }; // n / n_t

    let reflected = Ray::new(hit.point, reflect(d, n));
    match refract(d, n, eta) {
        // Total internal reflection: all the light bounces back inside.
        None => trace_with(&reflected, scene, env, sampler, rng, depth - 1, None),
        Some(t) => {
            let r = schlick(fresnel_cos(d, t, n, entering), m.ior);
            if rng.next_f32() < r {
                trace_with(&reflected, scene, env, sampler, rng, depth - 1, None)
            } else {
                let tint = if entering { m.diffuse } else { Vec3::ONE };
                let through = Ray::new(hit.point, t.normalize());
                tint * trace_with(&through, scene, env, sampler, rng, depth - 1, None)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::material::Material;
    use crate::shape::Shape;
    use crate::sphere::Sphere;

    fn scene_with(shapes: Vec<Box<dyn Shape>>) -> Scene {
        Scene { shapes, lights: vec![], ambient: Vec3::ZERO, background: Vec3::ZERO }
    }

    fn ball(material: Material) -> Box<dyn Shape> {
        Box::new(Sphere::new(Vec3::new(0.0, 0.0, -5.0), 1.0, material))
    }

    fn white_sky() -> EnvMap {
        EnvMap::from_pixels(2, 2, vec![Vec3::ONE; 4])
    }

    #[test]
    fn a_miss_returns_the_environment() {
        let env = EnvMap::axis_test_map();
        let scene = scene_with(vec![]);
        let mut rng = Rng::new(1);
        let ray = Ray::new(Vec3::ZERO, Vec3::new(0.3, 0.2, -1.0));
        let c = trace(&ray, &scene, &env, &mut rng, MAX_DEPTH);
        assert!((c - env.environment(ray.direction())).length() < 1e-6);
    }

    #[test]
    fn chrome_reflects_the_sky_behind_the_camera() {
        // Straight at the ball: the mirror bounce goes straight back, toward +Z.
        let env = EnvMap::axis_test_map();
        let scene = scene_with(vec![ball(Material::chrome())]);
        let mut rng = Rng::new(1);
        let c = trace(&Ray::new(Vec3::ZERO, -Vec3::Z), &scene, &env, &mut rng, MAX_DEPTH);
        let expected = 0.95 * env.environment(Vec3::Z);
        assert!((c - expected).length() < 1e-5, "{c:?} vs {expected:?}");
    }

    #[test]
    fn out_of_bounces_returns_black_on_a_hit_but_still_sees_the_sky_on_a_miss() {
        let env = white_sky();
        let scene = scene_with(vec![ball(Material::chrome())]);
        let mut rng = Rng::new(1);
        assert_eq!(trace(&Ray::new(Vec3::ZERO, -Vec3::Z), &scene, &env, &mut rng, 0), Vec3::ZERO);
        assert_eq!(trace(&Ray::new(Vec3::ZERO, Vec3::Z), &scene, &env, &mut rng, 0), Vec3::ONE);
    }

    #[test]
    fn matte_ball_in_a_white_room_gets_its_albedo() {
        // "Furnace test": a convex matte ball under a uniform sky of 1.0 must look exactly albedo.
        let env = white_sky();
        let scene = scene_with(vec![ball(Material::matte(Vec3::splat(0.5)))]);
        let mut rng = Rng::new(3);
        for i in 0..500 {
            let x = (i % 25) as f32 * 0.02 - 0.24;
            let y = (i / 25) as f32 * 0.02 - 0.2;
            let c = trace(&Ray::new(Vec3::ZERO, Vec3::new(x, y, -5.0)), &scene, &env, &mut rng, MAX_DEPTH);
            assert!((c - Vec3::splat(0.5)).length() < 1e-4, "{c:?}");
        }
    }

    #[test]
    fn clear_glass_ball_in_a_white_room_does_not_lose_energy() {
        // Furnace test for glass: reflection + refraction must add up to the full 1.0.
        let env = white_sky();
        let scene = scene_with(vec![ball(Material::glass(1.5, Vec3::ONE))]);
        let mut rng = Rng::new(11);
        let n = 4000;
        let mut sum = 0.0f64;
        for i in 0..n {
            let x = ((i % 20) as f32 - 10.0) * 0.015;
            let y = ((i / 20 % 20) as f32 - 10.0) * 0.015;
            let c = trace(&Ray::new(Vec3::ZERO, Vec3::new(x, y, -5.0)), &scene, &env, &mut rng, MAX_DEPTH);
            assert!(c.x <= 1.0001, "glass created light: {c:?}");
            sum += c.x as f64;
        }
        let mean = sum / n as f64;
        assert!(mean > 0.98, "mean = {mean}");
    }

    #[test]
    fn glass_bends_the_view_of_the_sky() {
        // Looking through an off-center part of a glass ball must NOT show the straight-ahead sky.
        let env = EnvMap::axis_test_map();
        let scene = scene_with(vec![ball(Material::glass(1.5, Vec3::ONE))]);
        let dir = Vec3::new(0.12, 0.0, -1.0).normalize();
        let straight = env.environment(dir);
        let mut rng = Rng::new(5);
        let mut found_bent = false;
        for _ in 0..50 {
            let c = trace(&Ray::new(Vec3::ZERO, dir), &scene, &env, &mut rng, MAX_DEPTH);
            if (c - straight).length() > 0.05 {
                found_bent = true;
            }
        }
        assert!(found_bent, "the ray went straight through, so no refraction happened");
    }

    #[test]
    fn same_seed_gives_the_same_light() {
        let env = EnvMap::axis_test_map();
        let scene = scene_with(vec![ball(Material::glass(1.5, Vec3::ONE))]);
        let ray = Ray::new(Vec3::ZERO, Vec3::new(0.1, 0.05, -1.0));
        let a = trace(&ray, &scene, &env, &mut Rng::new(9), MAX_DEPTH);
        let b = trace(&ray, &scene, &env, &mut Rng::new(9), MAX_DEPTH);
        assert_eq!(a, b);
    }

    /// Mean light on a matte floor under a sky with one bright patch, estimated both ways.
    fn mean_floor_light(importance: bool, samples: u32, seed: u64) -> f64 {
        let (w, h) = (32usize, 16usize);
        let mut px = vec![Vec3::splat(0.3); w * h];
        px[4 * w + 9] = Vec3::splat(150.0); // a small, very bright sun
        let env = EnvMap::from_pixels(w, h, px);
        let sampler = EnvSampler::new(&env);
        let floor: Box<dyn Shape> = Box::new(crate::plane::Plane::new(
            crate::transform::Transform::identity(),
            Material::matte(Vec3::splat(0.5)),
        ));
        let scene = scene_with(vec![floor]);
        let mut rng = Rng::new(seed);
        let ray = Ray::new(Vec3::new(0.0, 2.0, 0.0), Vec3::new(0.0, -1.0, -0.2).normalize());
        let mut sum = 0.0f64;
        for _ in 0..samples {
            let c = trace_with(&ray, &scene, &env, if importance { Some(&sampler) } else { None }, &mut rng, MAX_DEPTH, None);
            sum += c.x as f64;
        }
        sum / samples as f64
    }

    #[test]
    fn importance_sampling_gives_the_same_answer_as_plain_sampling() {
        // Both estimators must converge to the same light. If MIS double counted the sun,
        // or weighted it wrong, the two means would differ clearly.
        let plain = mean_floor_light(false, 400_000, 1);
        let smart = mean_floor_light(true, 100_000, 2);
        let rel = (plain - smart).abs() / plain;
        assert!(rel < 0.05, "plain {plain:.4} vs importance {smart:.4} (differ by {:.1}%)", rel * 100.0);
    }

    #[test]
    fn matte_ball_in_a_white_room_still_gets_its_albedo_with_importance_sampling() {
        let env = white_sky();
        let sampler = EnvSampler::new(&env);
        let scene = scene_with(vec![ball(Material::matte(Vec3::splat(0.5)))]);
        let mut rng = Rng::new(3);
        let n = 20_000;
        let mut sum = 0.0f64;
        for i in 0..n {
            let x = (i % 25) as f32 * 0.02 - 0.24;
            let y = (i / 25 % 25) as f32 * 0.02 - 0.24;
            let c = trace_with(&Ray::new(Vec3::ZERO, Vec3::new(x, y, -5.0)), &scene, &env, Some(&sampler), &mut rng, MAX_DEPTH, None);
            sum += c.x as f64;
        }
        let mean = sum / n as f64;
        assert!((mean - 0.5).abs() < 0.01, "mean = {mean}");
    }

    #[test]
    fn textured_metal_ball_in_a_white_room_keeps_its_albedo() {
        // Metal and matte both give albedo * 1 under a uniform sky, so any mix must give albedo.
        let env = white_sky();
        let scene = scene_with(vec![ball(Material::textured(Vec3::splat(0.6), 0.5))]);
        let mut rng = Rng::new(21);
        let n = 4000;
        let mut sum = 0.0f64;
        for i in 0..n {
            let x = (i % 20) as f32 * 0.01 - 0.1;
            let y = (i / 20 % 20) as f32 * 0.01 - 0.1;
            let c = trace(&Ray::new(Vec3::ZERO, Vec3::new(x, y, -5.0)), &scene, &env, &mut rng, MAX_DEPTH);
            sum += c.x as f64;
        }
        let mean = sum / n as f64;
        assert!((mean - 0.6).abs() < 0.01, "mean = {mean}");
    }
}
