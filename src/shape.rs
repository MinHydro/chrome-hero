use glam::Vec3;
use crate::material::Material;
use crate::ray::Ray;

pub struct HitRecord {
    pub t: f32,
    pub point: Vec3,
    pub normal: Vec3,
    pub material: Material,
}

impl HitRecord {
    /// Builds a record and flips the normal so it faces the viewer.
    pub fn new(ray: &Ray, t: f32, mut normal: Vec3, material: Material) -> Self {
        if normal.dot(ray.direction()) > 0.0 {
            normal = -normal;
        }
        HitRecord { t, point: ray.at(t), normal, material }
    }
}

pub trait Shape {
    fn hit(&self, ray: &Ray, t_min: f32, t_max: f32) -> Option<HitRecord>;
}