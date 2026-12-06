use glam::Vec3;
use crate::material::Material;
use crate::ray::Ray;
use crate::shape::{HitRecord, Shape};

const EPS: f32 = 1e-6;

/// One triangle, stored as indices into the mesh's arrays.
#[derive(Clone, Copy, Debug)]
pub struct Triangle {
    pub v: [usize; 3], // indices into mesh.vertices (positions)
    pub n: [usize; 3], // indices into mesh.normals (one normal per corner)
}

impl Triangle {
    /// Returns (t, [u, v, w]) if the ray hits this triangle within [t_min, t_max].
    /// u, v, w are the barycentric weights of the three corners.
    pub fn hit(&self, mesh: &PolyMesh, ray: &Ray, t_min: f32, t_max: f32) -> Option<(f32, [f32; 3])> {
        let a = mesh.vertices[self.v[0]];
        let b = mesh.vertices[self.v[1]];
        let c = mesh.vertices[self.v[2]];

        // Step 1: intersect the ray with the triangle's plane.
        let e1 = b - a;
        let e2 = c - a;
        let n = e1.cross(e2);
        let denom = n.dot(ray.direction());
        if denom.abs() < EPS {
            return None; // ray is parallel to the plane
        }
        let t = n.dot(a - ray.origin()) / denom;
        if t < t_min || t > t_max {
            return None;
        }

        // Step 2: barycentric coordinates of the hit point.
        // p = u*a + v*b + w*c, with u + v + w = 1.
        let p = ray.at(t);
        let vp = p - a;
        let d00 = e1.dot(e1);
        let d01 = e1.dot(e2);
        let d11 = e2.dot(e2);
        let d20 = vp.dot(e1);
        let d21 = vp.dot(e2);
        let inv = 1.0 / (d00 * d11 - d01 * d01);
        let v = (d11 * d20 - d01 * d21) * inv;
        let w = (d00 * d21 - d01 * d20) * inv;
        let u = 1.0 - v - w;

        // Step 3: the point is inside the triangle only if all weights are >= 0.
        if u < -EPS || v < -EPS || w < -EPS {
            return None;
        }
        Some((t, [u, v, w]))
    }
}

pub struct PolyMesh {
    pub vertices: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub triangles: Vec<Triangle>,
    pub material: Material,
}

impl Shape for PolyMesh {
    fn hit(&self, ray: &Ray, t_min: f32, t_max: f32) -> Option<HitRecord> {
        // Linear search: test every triangle, keep the closest.
        let mut best: Option<(f32, Triangle, [f32; 3])> = None;
        let mut closest_t = t_max;
        for tri in &self.triangles {
            if let Some((t, bary)) = tri.hit(self, ray, t_min, closest_t) {
                closest_t = t;
                best = Some((t, *tri, bary));
            }
        }

        // `?` returns None early if nothing was hit.
        let (t, tri, [u, v, w]) = best?;

        // Interpolate the three corner normals using the barycentric weights.
        let n = self.normals[tri.n[0]] * u
              + self.normals[tri.n[1]] * v
              + self.normals[tri.n[2]] * w;

        Some(HitRecord::new(ray, t, n.normalize(), self.material))
    }
}

/// Flat shading: each triangle gets its own face normal, so edges stay sharp.
pub fn flat_mesh(vertices: Vec<Vec3>, faces: &[[usize; 3]], material: Material) -> PolyMesh {
    let mut normals = Vec::new();
    let mut triangles = Vec::new();
    for f in faces {
        let (a, b, c) = (vertices[f[0]], vertices[f[1]], vertices[f[2]]);
        normals.push((b - a).cross(c - a).normalize());
        let i = normals.len() - 1;
        triangles.push(Triangle { v: *f, n: [i, i, i] });
    }
    PolyMesh { vertices, normals, triangles, material }
}

/// Smooth shading: each vertex gets the average of the face normals touching it,
/// so shading blends across edges.
pub fn smooth_mesh(vertices: Vec<Vec3>, faces: &[[usize; 3]], material: Material) -> PolyMesh {
    let mut normals = vec![Vec3::ZERO; vertices.len()];
    for f in faces {
        let (a, b, c) = (vertices[f[0]], vertices[f[1]], vertices[f[2]]);
        // Unnormalized cross product: bigger triangles contribute more.
        let face_n = (b - a).cross(c - a);
        for &i in f {
            normals[i] += face_n;
        }
    }
    for n in &mut normals {
        *n = n.normalize();
    }
    let triangles = faces
        .iter()
        .map(|f| Triangle { v: *f, n: *f }) // corner normals index the same vertices
        .collect();
    PolyMesh { vertices, normals, triangles, material }
}

/// Step 3a: hardcoded pyramid with hard edges.
pub fn test_pyramid(material: Material) -> PolyMesh {
    let vertices = vec![
        Vec3::new(0.0, 2.5, -6.0),  // 0: apex
        Vec3::new(-1.5, 0.0, -7.5), // 1
        Vec3::new(1.5, 0.0, -7.5),  // 2
        Vec3::new(1.5, 0.0, -4.5),  // 3
        Vec3::new(-1.5, 0.0, -4.5), // 4
    ];
    let faces = [
        [0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 1], // four sides
        [1, 3, 2], [1, 4, 3],                       // base
    ];
    flat_mesh(vertices, &faces, material)
}

/// Step 3b: a bent sheet of triangles with smooth shading across the ridge.
pub fn test_smooth_strip(material: Material) -> PolyMesh {
    let vertices = vec![
        Vec3::new(-2.0, 0.5, -6.0), // 0
        Vec3::new(0.0, 1.5, -6.0),  // 1
        Vec3::new(2.0, 0.5, -6.0),  // 2
        Vec3::new(-2.0, 0.5, -8.0), // 3
        Vec3::new(0.0, 1.5, -8.0),  // 4
        Vec3::new(2.0, 0.5, -8.0),  // 5
    ];
    let faces = [
        [0, 1, 4], [0, 4, 3],
        [1, 2, 5], [1, 5, 4],
    ];
    smooth_mesh(vertices, &faces, material)
}