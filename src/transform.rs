use glam::{Mat4, Quat, Vec3};
use crate::ray::Ray;

pub struct Transform {
    pub translate: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
    to_world: Mat4,
    to_local: Mat4,
}

impl Transform {
    pub fn new(translate: Vec3, rotation: Quat, scale: Vec3) -> Self {
        // Mat4::from_scale_rotation_translation builds T * R * S,
        // so a point is scaled first, then rotated, then translated.
        let to_world = Mat4::from_scale_rotation_translation(scale, rotation, translate);
        Transform {
            translate,
            rotation,
            scale,
            to_world,
            to_local: to_world.inverse(),
        }
    }

    pub fn identity() -> Self {
        Self::new(Vec3::ZERO, Quat::IDENTITY, Vec3::ONE)
    }

    /// Move a world-space ray into this shape's local space.
    /// The direction is NOT normalized, so the t value stays the same
    /// in local and world space. That's why we can return t directly.
    pub fn ray_to_local(&self, ray: &Ray) -> Ray {
        Ray::new(
            self.to_local.transform_point3(ray.origin()),     // points get translated
            self.to_local.transform_vector3(ray.direction()), // vectors don't
        )
    }

    /// Normals need the inverse-transpose so they stay perpendicular
    /// to the surface after non-uniform scaling.
    pub fn normal_to_world(&self, n: Vec3) -> Vec3 {
        self.to_local.transpose().transform_vector3(n).normalize()
    }
}