use glam::Vec3;
use crate::material::Material;
use crate::ray::Ray;
use crate::shape::{HitRecord, Shape};
use crate::transform::Transform;

/// An infinite plane. In local space it is the y = 0 plane with normal +Y.
/// Move or tilt it with the transform.
pub struct Plane {
    transform: Transform,
    material: Material,
}

impl Plane {
    pub fn new(transform: Transform, material: Material) -> Self {
        Plane { transform, material }
    }
}

impl Shape for Plane {
    fn hit(&self, ray: &Ray, t_min: f32, t_max: f32) -> Option<HitRecord> {
        let local = self.transform.ray_to_local(ray);
        let dy = local.direction().y;
        if dy.abs() < 1e-8 {
            return None; // ray is parallel to the plane
        }
        // Solve origin.y + t * dir.y = 0
        let t = -local.origin().y / dy;
        if t < t_min || t > t_max {
            return None;
        }
        Some(HitRecord::new(
            ray,
            t,
            self.transform.normal_to_world(Vec3::Y),
            self.material,
        ))
    }
}