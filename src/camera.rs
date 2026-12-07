use glam::Vec3;
use crate::ray::Ray;

pub struct Camera {
    origin: Vec3,
    forward: Vec3,
    right: Vec3,
    up: Vec3,
    half_height: f32,
    half_width: f32,
}

impl Camera {
    pub fn new(eye: Vec3, target: Vec3, world_up: Vec3, fov_deg: f32, aspect: f32) -> Self {
        let forward = (target - eye).normalize();
        let right = forward.cross(world_up).normalize();
        let up = right.cross(forward);

        let half_height = (fov_deg.to_radians() / 2.0).tan();
        let half_width = half_height * aspect;

        Camera { origin: eye, forward, right, up, half_height, half_width }
    }

    #[cfg(test)]
    pub fn origin(&self) -> Vec3 {
        self.origin
    }

    pub fn get_ray(&self, s: f32, t: f32) -> Ray {
        let direction = self.forward
            + self.right * (s * self.half_width)
            + self.up * (t * self.half_height);
        Ray::new(self.origin, direction.normalize())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn center_ray_matches_forward() {
        let cam = Camera::new(Vec3::ZERO, Vec3::new(0.0, 0.0, -1.0), Vec3::new(0.0, 1.0, 0.0), 90.0, 1.0);
        let ray = cam.get_ray(0.0, 0.0);
        assert!((ray.direction() - cam.forward).length() < 1e-5);
    }
}