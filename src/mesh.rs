use glam::{Mat4, Vec2, Vec3};
use std::sync::Arc;
use crate::bvh::Bvh;
use crate::material::Material;
use crate::ray::Ray;
use crate::shape::{HitRecord, Shape};
use crate::texture::Texture;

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
    /// Hits from behind count too (the shading code flips the normal toward the viewer).
    pub fn hit(&self, mesh: &PolyMesh, ray: &Ray, t_min: f32, t_max: f32) -> Option<(f32, [f32; 3])> {
        let a = mesh.vertices[self.v[0]];
        let b = mesh.vertices[self.v[1]];
        let c = mesh.vertices[self.v[2]];

        // Step 1: intersect the ray with the triangle's plane.
        let e1 = b - a;
        let e2 = c - a;
        let cross = e1.cross(e2);
        // Degenerate triangle (zero area, or all three corners on one line): nothing to hit.
        // |cross|^2 = |e1|^2 |e2|^2 sin^2(angle), so this compares sin(angle) with 1e-6.
        if cross.length_squared() <= 1e-12 * e1.length_squared() * e2.length_squared() {
            return None;
        }
        // A unit normal, so the "parallel" test does not depend on how big the triangle is.
        let n = cross.normalize();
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

    /// The corners of the box that just contains this triangle.
    pub fn bounds(&self, mesh: &PolyMesh) -> (Vec3, Vec3) {
        let a = mesh.vertices[self.v[0]];
        let b = mesh.vertices[self.v[1]];
        let c = mesh.vertices[self.v[2]];
        (a.min(b).min(c), a.max(b).max(c))
    }
}

pub struct PolyMesh {
    pub vertices: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub triangles: Vec<Triangle>,
    pub material: Material,
    pub bvh: Bvh,
    /// true: search with the BVH. false: test every triangle (used for checks and timing).
    pub use_bvh: bool,
    /// Texture coordinates of each triangle's three corners (empty = the mesh has none).
    pub uvs: Vec<[Vec2; 3]>,
    /// Optional texture maps. With uvs and an albedo map, each hit takes its color from the picture.
    pub albedo: Option<Arc<Texture>>,
    pub metalness: Option<Arc<Texture>>,
}

impl PolyMesh {
    /// Builds the mesh and its BVH.
    pub fn new(vertices: Vec<Vec3>, normals: Vec<Vec3>, triangles: Vec<Triangle>, material: Material) -> PolyMesh {
        let mut mesh = PolyMesh { vertices, normals, triangles, material, bvh: Bvh::build(&[]), use_bvh: true,
                                  uvs: Vec::new(), albedo: None, metalness: None };
        let boxes: Vec<(Vec3, Vec3)> = mesh.triangles.iter().map(|t| t.bounds(&mesh)).collect();
        mesh.bvh = Bvh::build(&boxes);
        mesh
    }

    /// The box around the whole mesh: (min corner, max corner).
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = Vec3::splat(f32::NEG_INFINITY);
        for v in &self.vertices {
            lo = lo.min(*v);
            hi = hi.max(*v);
        }
        (lo, hi)
    }

    /// Move, rotate or scale the mesh. Positions use the matrix; normals use its
    /// inverse-transpose so they stay perpendicular to the surface (same idea as Transform).
    pub fn transformed(self, m: &Mat4) -> PolyMesh {
        let normal_matrix = m.inverse().transpose();
        let vertices = self.vertices.iter().map(|v| m.transform_point3(*v)).collect();
        let normals = self.normals.iter().map(|n| normal_matrix.transform_vector3(*n).normalize()).collect();
        let mut out = PolyMesh::new(vertices, normals, self.triangles, self.material);
        out.use_bvh = self.use_bvh;
        out.uvs = self.uvs;
        out.albedo = self.albedo;
        out.metalness = self.metalness;
        out
    }

    /// Linear search: test every triangle, keep the closest. Returns (t, triangle index, barycentric weights).
    fn closest_brute_force(&self, ray: &Ray, t_min: f32, t_max: f32) -> Option<(f32, usize, [f32; 3])> {
        let mut best = None;
        let mut closest_t = t_max;
        for (i, tri) in self.triangles.iter().enumerate() {
            if let Some((t, bary)) = tri.hit(self, ray, t_min, closest_t) {
                closest_t = t;
                best = Some((t, i, bary));
            }
        }
        best
    }

    /// The same answer as `hit`, found the slow way. Tests compare the two.
    #[cfg(test)]
    pub fn hit_brute_force(&self, ray: &Ray, t_min: f32, t_max: f32) -> Option<HitRecord> {
        let best = self.closest_brute_force(ray, t_min, t_max)?;
        Some(self.record(ray, best))
    }

    fn record(&self, ray: &Ray, best: (f32, usize, [f32; 3])) -> HitRecord {
        let (t, i, [u, v, w]) = best;
        let tri = self.triangles[i];
        // Interpolate the three corner normals using the barycentric weights.
        let n = self.normals[tri.n[0]] * u
              + self.normals[tri.n[1]] * v
              + self.normals[tri.n[2]] * w;
        HitRecord::new(ray, t, n.normalize(), self.surface_material(i, [u, v, w]))
    }

    /// The mesh's own material, or one read from the texture maps at the hit's (u, v).
    fn surface_material(&self, tri_index: usize, bary: [f32; 3]) -> Material {
        let (Some(albedo), Some(uv)) = (&self.albedo, self.uvs.get(tri_index)) else {
            return self.material;
        };
        let p = uv[0] * bary[0] + uv[1] * bary[1] + uv[2] * bary[2]; // interpolate (u, v) like the normals
        let color = albedo.sample(p.x, p.y);
        let metal = match &self.metalness {
            Some(m) => m.sample(p.x, p.y).x,
            None => 0.0,
        };
        Material::textured(color, metal)
    }
}

impl Shape for PolyMesh {
    fn hit(&self, ray: &Ray, t_min: f32, t_max: f32) -> Option<HitRecord> {
        let best = if self.use_bvh {
            self.bvh
                .closest_hit(ray, t_min, t_max, |i, closest| self.triangles[i].hit(self, ray, t_min, closest))
                .map(|(i, t, bary)| (t, i, bary))
        } else {
            self.closest_brute_force(ray, t_min, t_max)
        };
        // `?` returns None early if nothing was hit.
        Some(self.record(ray, best?))
    }
}

/// Flat shading: each triangle gets its own face normal, so edges stay sharp.
#[cfg(test)]
pub fn flat_mesh(vertices: Vec<Vec3>, faces: &[[usize; 3]], material: Material) -> PolyMesh {
    let mut normals = Vec::new();
    let mut triangles = Vec::new();
    for f in faces {
        let (a, b, c) = (vertices[f[0]], vertices[f[1]], vertices[f[2]]);
        normals.push((b - a).cross(c - a).normalize());
        let i = normals.len() - 1;
        triangles.push(Triangle { v: *f, n: [i, i, i] });
    }
    PolyMesh::new(vertices, normals, triangles, material)
}

/// Smooth shading: each vertex gets the average of the face normals touching it,
/// so shading blends across edges. (Kept from the Meshes lecture exercise.)
#[allow(dead_code)]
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
    PolyMesh::new(vertices, normals, triangles, material)
}

/// A closed, smooth ellipsoid made of triangles (a UV sphere stretched by `radii`).
/// Normals point outward, so glass can tell entering from leaving.
pub fn uv_ellipsoid(center: Vec3, radii: Vec3, rings: usize, segments: usize, material: Material) -> PolyMesh {
    assert!(rings >= 2 && segments >= 3);
    let mut vertices = Vec::new();
    let mut normals = Vec::new();
    for i in 0..=rings {
        let theta = std::f32::consts::PI * i as f32 / rings as f32; // 0 at the top pole
        for j in 0..segments {
            let phi = std::f32::consts::TAU * j as f32 / segments as f32;
            let unit = Vec3::new(theta.sin() * phi.sin(), theta.cos(), theta.sin() * phi.cos());
            vertices.push(center + unit * radii);
            normals.push((unit / radii).normalize()); // ellipsoid normal = gradient of x^2/a^2 + ...
        }
    }
    let at = |i: usize, j: usize| i * segments + (j % segments);
    let mut triangles = Vec::new();
    let mut add = |a: usize, b: usize, c: usize| triangles.push(Triangle { v: [a, b, c], n: [a, b, c] });
    for i in 0..rings {
        for j in 0..segments {
            if i == 0 {
                add(at(0, j), at(1, j), at(1, j + 1)); // top row: one triangle per segment
            } else if i == rings - 1 {
                add(at(i, j), at(i + 1, j), at(i, j + 1)); // bottom row
            } else {
                add(at(i, j), at(i + 1, j), at(i + 1, j + 1));
                add(at(i, j), at(i + 1, j + 1), at(i, j + 1));
            }
        }
    }
    PolyMesh::new(vertices, normals, triangles, material)
}

/// Step 3a: hardcoded pyramid with hard edges.
#[cfg(test)]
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
#[allow(dead_code)]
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sampling::Rng;

    fn mat() -> Material {
        Material::matte(Vec3::splat(0.5))
    }

    fn single_triangle(a: Vec3, b: Vec3, c: Vec3) -> PolyMesh {
        flat_mesh_unchecked(vec![a, b, c])
    }

    // flat_mesh normalizes a cross product, which is NaN for a degenerate triangle,
    // so build the degenerate cases by hand with a dummy normal.
    fn flat_mesh_unchecked(vertices: Vec<Vec3>) -> PolyMesh {
        PolyMesh::new(vertices, vec![Vec3::Z], vec![Triangle { v: [0, 1, 2], n: [0, 0, 0] }], mat())
    }

    #[test]
    fn head_on_ray_hits_the_triangle() {
        let m = single_triangle(Vec3::new(-1.0, -1.0, -5.0), Vec3::new(1.0, -1.0, -5.0), Vec3::new(0.0, 1.0, -5.0));
        let hit = m.hit(&Ray::new(Vec3::ZERO, -Vec3::Z), 1e-4, f32::INFINITY).unwrap();
        assert!((hit.t - 5.0).abs() < 1e-4);
    }

    #[test]
    fn ray_that_misses_the_triangle_gets_none() {
        let m = single_triangle(Vec3::new(-1.0, -1.0, -5.0), Vec3::new(1.0, -1.0, -5.0), Vec3::new(0.0, 1.0, -5.0));
        assert!(m.hit(&Ray::new(Vec3::new(3.0, 0.0, 0.0), -Vec3::Z), 1e-4, f32::INFINITY).is_none());
    }

    #[test]
    fn back_face_is_hit_and_normal_is_flipped_toward_the_ray() {
        let m = single_triangle(Vec3::new(-1.0, -1.0, -5.0), Vec3::new(1.0, -1.0, -5.0), Vec3::new(0.0, 1.0, -5.0));
        // Seen from the other side (camera behind the triangle, looking toward +Z).
        let ray = Ray::new(Vec3::new(0.0, 0.0, -10.0), Vec3::Z);
        let hit = m.hit(&ray, 1e-4, f32::INFINITY).unwrap();
        assert!(hit.normal.dot(ray.direction()) < 0.0);
    }

    #[test]
    fn degenerate_triangles_are_skipped_not_nan() {
        // Three corners on one line, and two corners identical.
        let line = flat_mesh_unchecked(vec![Vec3::new(0.0, 0.0, -5.0), Vec3::new(1.0, 0.0, -5.0), Vec3::new(2.0, 0.0, -5.0)]);
        let same = flat_mesh_unchecked(vec![Vec3::new(0.0, 0.0, -5.0), Vec3::new(0.0, 0.0, -5.0), Vec3::new(1.0, 1.0, -5.0)]);
        let ray = Ray::new(Vec3::new(1.0, 0.0, 0.0), -Vec3::Z);
        assert!(line.hit(&ray, 1e-4, f32::INFINITY).is_none());
        assert!(same.hit(&ray, 1e-4, f32::INFINITY).is_none());
    }

    #[test]
    fn tiny_triangles_are_still_hit() {
        // Triangle edges of 1 millimeter: an unnormalized parallel test would wrongly reject this.
        let s = 1e-3;
        let m = single_triangle(Vec3::new(-s, -s, -5.0), Vec3::new(s, -s, -5.0), Vec3::new(0.0, s, -5.0));
        assert!(m.hit(&Ray::new(Vec3::ZERO, -Vec3::Z), 1e-4, f32::INFINITY).is_some());
    }

    #[test]
    fn ray_parallel_to_the_triangle_misses() {
        let m = single_triangle(Vec3::new(-1.0, 0.0, -1.0), Vec3::new(1.0, 0.0, -1.0), Vec3::new(0.0, 0.0, -3.0));
        assert!(m.hit(&Ray::new(Vec3::new(0.0, 1.0, 0.0), -Vec3::Z), 1e-4, f32::INFINITY).is_none());
    }

    #[test]
    fn ellipsoid_is_closed_and_normals_point_outward() {
        let center = Vec3::new(1.0, 2.0, -3.0);
        let e = uv_ellipsoid(center, Vec3::new(1.0, 2.0, 0.5), 16, 24, mat());
        for t in &e.triangles {
            for k in 0..3 {
                let outward = (e.vertices[t.v[k]] - center).normalize();
                assert!(e.normals[t.n[k]].dot(outward) > 0.0);
            }
        }
        // From the inside, every direction leaves through the surface (no holes).
        let mut rng = Rng::new(4);
        for _ in 0..500 {
            let d = crate::sampling::cosine_direction(Vec3::Y, &mut rng) * if rng.next_f32() < 0.5 { 1.0 } else { -1.0 };
            let hit = e.hit(&Ray::new(center, d), 1e-4, f32::INFINITY);
            assert!(hit.is_some(), "hole in the surface toward {d:?}");
            assert!(!hit.unwrap().front_face, "a ray leaving the inside must be a back face");
        }
    }

    fn random_triangle_soup(count: usize, seed: u64) -> PolyMesh {
        let mut rng = Rng::new(seed);
        let mut vertices = Vec::new();
        let mut triangles = Vec::new();
        let mut normals = Vec::new();
        for i in 0..count {
            let base = Vec3::new(rng.next_f32() * 10.0 - 5.0, rng.next_f32() * 10.0 - 5.0, -rng.next_f32() * 10.0 - 2.0);
            let mut corner = || base + Vec3::new(rng.next_f32(), rng.next_f32(), rng.next_f32()) - Vec3::splat(0.5);
            vertices.extend([corner(), corner(), corner()]);
            let a = vertices[3 * i];
            let n = (vertices[3 * i + 1] - a).cross(vertices[3 * i + 2] - a);
            normals.push(if n.length_squared() > 1e-12 { n.normalize() } else { Vec3::Z });
            triangles.push(Triangle { v: [3 * i, 3 * i + 1, 3 * i + 2], n: [i, i, i] });
        }
        PolyMesh::new(vertices, normals, triangles, mat())
    }

    #[test]
    fn bvh_gives_the_same_answer_as_testing_every_triangle() {
        let mut meshes = vec![random_triangle_soup(600, 21), uv_ellipsoid(Vec3::new(0.0, 0.0, -6.0), Vec3::new(1.5, 2.0, 1.0), 24, 40, mat())];
        meshes.push(test_pyramid(mat()));
        let mut rng = Rng::new(77);
        for mesh in &meshes {
            let mut hits = 0;
            for _ in 0..3000 {
                let origin = Vec3::new(rng.next_f32() * 6.0 - 3.0, rng.next_f32() * 6.0 - 3.0, 2.0);
                let target = Vec3::new(rng.next_f32() * 8.0 - 4.0, rng.next_f32() * 8.0 - 4.0, -6.0);
                let ray = Ray::new(origin, (target - origin).normalize());
                let fast = mesh.hit(&ray, 1e-4, f32::INFINITY);
                let slow = mesh.hit_brute_force(&ray, 1e-4, f32::INFINITY);
                assert_eq!(fast.is_some(), slow.is_some(), "BVH and brute force disagree on a hit");
                if let (Some(f), Some(s)) = (fast, slow) {
                    hits += 1;
                    assert!((f.t - s.t).abs() < 1e-4, "t differs: {} vs {}", f.t, s.t);
                }
            }
            assert!(hits > 100, "test rays barely hit anything ({hits}), the test would prove nothing");
        }
    }

    #[test]
    fn transformed_mesh_moves_and_scales() {
        let e = uv_ellipsoid(Vec3::ZERO, Vec3::ONE, 12, 16, mat());
        let m = Mat4::from_scale_rotation_translation(Vec3::splat(2.0), glam::Quat::IDENTITY, Vec3::new(0.0, 5.0, 0.0));
        let moved = e.transformed(&m);
        let (lo, hi) = moved.bounds();
        assert!((hi.y - 7.0).abs() < 1e-3 && (lo.y - 3.0).abs() < 1e-3, "{lo:?} {hi:?}");
        // The BVH was rebuilt for the new position: a ray from above hits the new top.
        let hit = moved.hit(&Ray::new(Vec3::new(0.0, 10.0, 0.0), -Vec3::Y), 1e-4, f32::INFINITY).unwrap();
        assert!((hit.t - 3.0).abs() < 0.05, "t = {}", hit.t);
    }

    #[test]
    fn textured_mesh_reads_color_from_its_uvs() {
        // All three corners have uv (0.25, 0.75), the top-left texel of the 2x2 picture (red).
        let mut m = single_triangle(Vec3::new(-1.0, -1.0, -5.0), Vec3::new(1.0, -1.0, -5.0), Vec3::new(0.0, 1.0, -5.0));
        let uv = Vec2::new(0.25, 0.75);
        m.uvs = vec![[uv, uv, uv]];
        m.albedo = Some(Arc::new(Texture::from_pixels(2, 2, vec![[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 255]], false)));
        m.metalness = Some(Arc::new(Texture::from_pixels(1, 1, vec![[255, 255, 255]], false)));
        let hit = m.hit(&Ray::new(Vec3::ZERO, -Vec3::Z), 1e-4, f32::INFINITY).unwrap();
        assert!((hit.material.diffuse - Vec3::new(1.0, 0.0, 0.0)).length() < 1e-4);
        assert!((hit.material.metalness - 1.0).abs() < 1e-5);
    }

    #[test]
    fn transform_keeps_the_texture_data() {
        let mut m = single_triangle(Vec3::new(-1.0, -1.0, -5.0), Vec3::new(1.0, -1.0, -5.0), Vec3::new(0.0, 1.0, -5.0));
        m.uvs = vec![[Vec2::ZERO, Vec2::X, Vec2::Y]];
        m.albedo = Some(Arc::new(Texture::from_pixels(1, 1, vec![[255, 255, 255]], false)));
        let moved = m.transformed(&Mat4::from_translation(Vec3::new(0.0, 1.0, 0.0)));
        assert_eq!(moved.uvs.len(), 1);
        assert!(moved.albedo.is_some() && moved.metalness.is_none());
    }
}
