use glam::{Quat, Vec3};
use crate::material::Material;
use crate::ray::Ray;
use crate::shape::{HitRecord, Shape};
use crate::transform::Transform;

pub struct Sphere {
    transform: Transform,
    material: Material,
}

impl Sphere {
    /// A sphere of the given radius at `center`. Radius is implemented as a uniform scale.
    pub fn new(center: Vec3, radius: f32, material: Material) -> Self {
        Sphere {
            transform: Transform::new(center, Quat::IDENTITY, Vec3::splat(radius)),
            material,
        }
    }
}

impl Shape for Sphere {
    fn hit(&self, ray: &Ray, t_min: f32, t_max: f32) -> Option<HitRecord> {
        // In local space this is a unit sphere at the origin.
        let local = self.transform.ray_to_local(ray);
        let oc = local.origin(); // center is (0,0,0)
        let d = local.direction();

        let a = d.dot(d);
        let half_b = oc.dot(d);
        let c = oc.dot(oc) - 1.0; // radius is 1 in local space
        let disc = half_b * half_b - a * c;
        if disc < 0.0 {
            return None; // ray misses
        }

        // Try the nearer root first, then the farther one.
        let sqrt_d = disc.sqrt();
        let mut t = (-half_b - sqrt_d) / a;
        if t < t_min || t > t_max {
            t = (-half_b + sqrt_d) / a;
            if t < t_min || t > t_max {
                return None;
            }
        }

        // For a unit sphere at the origin, the normal is just the hit point.
        let normal_local = local.at(t);
        Some(HitRecord::new(
            ray,
            t,
            self.transform.normal_to_world(normal_local),
            self.material,
        ))
    }
}