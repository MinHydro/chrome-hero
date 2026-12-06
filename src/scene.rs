use glam::Vec3;
use crate::ray::Ray;
use crate::shape::{HitRecord, Shape};

pub struct PointLight {
    pub position: Vec3,
    pub intensity: Vec3, // RGB, 0..1 range roughly
}

pub struct Scene {
    pub shapes: Vec<Box<dyn Shape>>,
    pub lights: Vec<PointLight>,
    pub ambient: Vec3,      // constant ambient light color
    pub background: Vec3,   // color when a ray hits nothing
}

impl Scene {
    /// Closest hit among all shapes.
    pub fn hit(&self, ray: &Ray, t_min: f32, t_max: f32) -> Option<HitRecord> {
        let mut closest: Option<HitRecord> = None;
        let mut closest_t = t_max;
        for shape in &self.shapes {
            // Each new hit shrinks the search range, so later shapes
            // only win if they're closer.
            if let Some(rec) = shape.hit(ray, t_min, closest_t) {
                closest_t = rec.t;
                closest = Some(rec);
            }
        }
        closest
    }

    /// True if anything blocks the ray before max_t. Used for shadows.
    pub fn occluded(&self, ray: &Ray, max_t: f32) -> bool {
        self.shapes.iter().any(|s| s.hit(ray, 1e-4, max_t).is_some())
    }
}