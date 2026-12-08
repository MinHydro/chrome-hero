use glam::Vec3;
use crate::ray::Ray;
use crate::scene::Scene;
use crate::shape::HitRecord;

#[derive(Clone, Copy, Debug)]
pub struct Material {
    pub diffuse: Vec3,   // k_d, also used as the ambient color k_a
    pub specular: Vec3,  // k_s (set to Vec3::ZERO for pure Lambert)
    pub shininess: f32,  // p, the Blinn-Phong exponent
    pub mirror: Vec3,    // tint of the mirror reflection (ZERO = not a mirror)
    pub transparent: bool, // true = glass: refracts and reflects (diffuse is its tint)
    pub ior: f32,        // index of refraction, only used when transparent
    pub metalness: f32,  // 0 = plain matte; 1 = metal (a mirror tinted by `diffuse`); in between = random mix
}

impl Material {
    /// The original Blinn-Phong material used for the point-light ("before") images.
    pub fn phong(diffuse: Vec3, specular: Vec3, shininess: f32) -> Material {
        Material { diffuse, specular, shininess, mirror: Vec3::ZERO, transparent: false, ior: 1.0, metalness: 0.0 }
    }

    /// A matte surface: lit only by diffuse light.
    pub fn matte(albedo: Vec3) -> Material {
        Material::phong(albedo, Vec3::ZERO, 1.0)
    }

    /// Polished metal: a slightly dim mirror.
    pub fn chrome() -> Material {
        Material { mirror: Vec3::splat(0.95), ..Material::phong(Vec3::ZERO, Vec3::ZERO, 1.0) }
    }

    /// A surface read from texture maps: `albedo` is the color, `metalness` (0..1) says how
    /// much of it is metal instead of matte.
    pub fn textured(albedo: Vec3, metalness: f32) -> Material {
        Material { metalness, ..Material::phong(albedo, Vec3::ZERO, 1.0) }
    }

    /// Clear glass. `tint` multiplies light that passes into the glass (use Vec3::ONE for clear).
    pub fn glass(ior: f32, tint: Vec3) -> Material {
        Material { transparent: true, ior, ..Material::phong(tint, Vec3::ZERO, 1.0) }
    }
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
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructors_set_the_right_kind() {
        assert!(Material::chrome().mirror.max_element() > 0.0);
        assert!(!Material::chrome().transparent);
        let g = Material::glass(1.5, Vec3::ONE);
        assert!(g.transparent && g.ior == 1.5);
        let m = Material::matte(Vec3::splat(0.5));
        assert!(!m.transparent && m.mirror == Vec3::ZERO);
    }

    #[test]
    fn textured_material_is_matte_with_a_metalness() {
        let m = Material::textured(Vec3::new(0.2, 0.4, 0.6), 0.7);
        assert!(!m.transparent && m.mirror == Vec3::ZERO);
        assert_eq!((m.diffuse, m.metalness), (Vec3::new(0.2, 0.4, 0.6), 0.7));
        assert_eq!(Material::chrome().metalness, 0.0);
    }
}
