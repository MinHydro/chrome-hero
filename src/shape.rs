use glam::Vec3;
use crate::material::Material;
use crate::ray::Ray;

pub struct HitRecord {
    pub t: f32,
    pub point: Vec3,
    pub normal: Vec3,
    pub material: Material,
    /// True when the ray hit the outside of the surface (the original normal faced the ray).
    /// Glass needs this to know if the ray is entering or leaving.
    pub front_face: bool,
}

impl HitRecord {
    /// Builds a record and flips the normal so it faces the viewer.
    pub fn new(ray: &Ray, t: f32, mut normal: Vec3, material: Material) -> Self {
        let front_face = normal.dot(ray.direction()) <= 0.0;
        if !front_face {
            normal = -normal;
        }
        HitRecord { t, point: ray.at(t), normal, material, front_face }
    }
}

pub trait Shape: Send + Sync {
    fn hit(&self, ray: &Ray, t_min: f32, t_max: f32) -> Option<HitRecord>;
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::sphere::Sphere;

    fn sphere() -> Sphere {
        Sphere::new(Vec3::new(0.0, 0.0, -5.0), 1.0, Material::matte(Vec3::ONE))
    }

    #[test]
    fn ray_from_outside_is_a_front_face_and_normal_faces_the_ray() {
        let ray = Ray::new(Vec3::ZERO, -Vec3::Z);
        let hit = sphere().hit(&ray, 1e-4, f32::INFINITY).unwrap();
        assert!(hit.front_face);
        assert!(hit.normal.dot(ray.direction()) < 0.0);
        assert!((hit.t - 4.0).abs() < 1e-4);
    }

    #[test]
    fn ray_from_inside_is_a_back_face_but_normal_still_faces_the_ray() {
        let ray = Ray::new(Vec3::new(0.0, 0.0, -5.0), -Vec3::Z); // starts at the center
        let hit = sphere().hit(&ray, 1e-4, f32::INFINITY).unwrap();
        assert!(!hit.front_face);
        assert!(hit.normal.dot(ray.direction()) < 0.0);
    }
}
