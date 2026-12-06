use glam::Vec3;
use crate::ray::Ray;
use crate::scene::Scene;
use crate::shape::HitRecord;

#[derive(Clone, Copy, Debug)]
pub struct Material {
    pub diffuse: Vec3,   // k_d, also used as the ambient color k_a
    pub specular: Vec3,  // k_s (set to Vec3::ZERO for pure Lambert)
    pub shininess: f32,  // p, the Blinn-Phong exponent
}

const SHADOW_BIAS: f32 = 1e-4;

/// Blinn-Phong with hard shadows from point lights.
///
///   color = k_a * ambient
///         + sum over unshadowed lights of:
///             I * ( k_d * max(0, N·L) + k_s * max(0, N·H)^p )
///
/// where H = normalize(L + V) is the halfway vector.
pub fn shade_pixel(hit: &HitRecord, ray: &Ray, scene: &Scene) -> Vec3 {
    let m = hit.material;
    let n = hit.normal;
    let v = -ray.direction().normalize(); // points from the surface back to the eye

    let mut color = m.diffuse * scene.ambient;

    for light in &scene.lights {
        let to_light = light.position - hit.point;
        let dist = to_light.length();
        let l = to_light / dist;

        let n_dot_l = n.dot(l).max(0.0);
        if n_dot_l <= 0.0 {
            continue; // light is behind the surface
        }

        // Shadow test: nudge the origin off the surface so it doesn't hit itself.
        let shadow_ray = Ray::new(hit.point + n * SHADOW_BIAS, l);
        if scene.occluded(&shadow_ray, dist) {
            continue;
        }

        let h = (l + v).normalize();
        let n_dot_h = n.dot(h).max(0.0);

        let diffuse = m.diffuse * n_dot_l;
        let specular = m.specular * n_dot_h.powf(m.shininess);

        color += (diffuse + specular) * light.intensity;
    }

    color
}