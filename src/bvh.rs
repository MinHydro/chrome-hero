//! Bounding volume hierarchy: a tree of boxes around groups of triangles.
//! A ray tests the big box first; if it misses, everything inside is skipped.
//! Built by a median split: sort the triangles along the longest axis and cut in half.

use glam::Vec3;
use crate::ray::Ray;

const LEAF_SIZE: usize = 4; // stop splitting when a box holds this many triangles or fewer
const PAD: f32 = 1e-5;      // flat triangles get a box with a little thickness

#[derive(Clone, Copy)]
struct Aabb {
    min: Vec3,
    max: Vec3,
}

impl Aabb {
    const EMPTY: Aabb = Aabb { min: Vec3::splat(f32::INFINITY), max: Vec3::splat(f32::NEG_INFINITY) };

    fn grow(&mut self, other: &Aabb) {
        self.min = self.min.min(other.min);
        self.max = self.max.max(other.max);
    }

    /// Slab test: does the ray pass through the box between t_min and t_max?
    fn hit(&self, origin: Vec3, inv_dir: Vec3, t_min: f32, t_max: f32) -> bool {
        let t1 = (self.min - origin) * inv_dir;
        let t2 = (self.max - origin) * inv_dir;
        let near = t1.min(t2).max_element().max(t_min);
        let far = t1.max(t2).min_element().min(t_max);
        near <= far
    }
}

struct Node {
    bounds: Aabb,
    left: u32,  // child indices (interior nodes)
    right: u32,
    start: u32, // first entry in `order` (leaf nodes)
    count: u32, // number of triangles; 0 means interior node
}

pub struct Bvh {
    nodes: Vec<Node>,
    order: Vec<u32>, // triangle indices, rearranged so each leaf owns a contiguous run
}

impl Bvh {
    /// `tri_bounds[i]` is the (min, max) corner of triangle i's box.
    pub fn build(tri_bounds: &[(Vec3, Vec3)]) -> Bvh {
        let mut order: Vec<u32> = (0..tri_bounds.len() as u32).collect();
        let mut nodes = Vec::new();
        if !tri_bounds.is_empty() {
            build_node(&mut nodes, &mut order, tri_bounds, 0, tri_bounds.len());
        }
        Bvh { nodes, order }
    }

    /// Visit only the triangles whose boxes the ray touches. `test(index, closest_t)` runs the
    /// real triangle test and returns the hit distance (plus any extra data) if it is closer.
    /// Returns the closest hit as (triangle index, t, extra data).
    pub fn closest_hit<B: Copy>(
        &self,
        ray: &Ray,
        t_min: f32,
        t_max: f32,
        mut test: impl FnMut(usize, f32) -> Option<(f32, B)>,
    ) -> Option<(usize, f32, B)> {
        if self.nodes.is_empty() {
            return None;
        }
        let origin = ray.origin();
        let d = ray.direction();
        let inv_dir = Vec3::new(1.0 / d.x, 1.0 / d.y, 1.0 / d.z);

        let mut best: Option<(usize, f32, B)> = None;
        let mut closest = t_max;
        let mut stack = [0u32; 64];
        let mut sp = 1; // stack[0] = root
        while sp > 0 {
            sp -= 1;
            let node = &self.nodes[stack[sp] as usize];
            if !node.bounds.hit(origin, inv_dir, t_min, closest) {
                continue;
            }
            if node.count > 0 {
                for k in node.start..node.start + node.count {
                    let tri = self.order[k as usize] as usize;
                    if let Some((t, extra)) = test(tri, closest) {
                        closest = t;
                        best = Some((tri, t, extra));
                    }
                }
            } else {
                stack[sp] = node.right;
                stack[sp + 1] = node.left;
                sp += 2;
            }
        }
        best
    }

    /// Triangle indices stored in leaves (used by tests: each triangle must appear exactly once).
    #[cfg(test)]
    fn leaf_triangles(&self) -> Vec<usize> {
        let mut out = Vec::new();
        for n in &self.nodes {
            for k in n.start..n.start + n.count {
                out.push(self.order[k as usize] as usize);
            }
        }
        out
    }
}

fn build_node(nodes: &mut Vec<Node>, order: &mut Vec<u32>, tris: &[(Vec3, Vec3)], start: usize, end: usize) -> u32 {
    let mut bounds = Aabb::EMPTY;
    for &i in &order[start..end] {
        let (lo, hi) = tris[i as usize];
        bounds.grow(&Aabb { min: lo - Vec3::splat(PAD), max: hi + Vec3::splat(PAD) });
    }
    let idx = nodes.len();
    nodes.push(Node { bounds, left: 0, right: 0, start: start as u32, count: (end - start) as u32 });
    if end - start <= LEAF_SIZE {
        return idx as u32;
    }

    // Split along the axis where the triangle centers are most spread out.
    let centroid = |i: u32| (tris[i as usize].0 + tris[i as usize].1) * 0.5;
    let mut cmin = Vec3::splat(f32::INFINITY);
    let mut cmax = Vec3::splat(f32::NEG_INFINITY);
    for &i in &order[start..end] {
        cmin = cmin.min(centroid(i));
        cmax = cmax.max(centroid(i));
    }
    let extent = cmax - cmin;
    let axis = if extent.x >= extent.y && extent.x >= extent.z { 0 } else if extent.y >= extent.z { 1 } else { 2 };

    let mid = (start + end) / 2; // median: half the triangles on each side
    order[start..end].select_nth_unstable_by(mid - start, |&a, &b| {
        centroid(a)[axis].partial_cmp(&centroid(b)[axis]).unwrap_or(std::cmp::Ordering::Equal)
    });

    let left = build_node(nodes, order, tris, start, mid);
    let right = build_node(nodes, order, tris, mid, end);
    nodes[idx].left = left;
    nodes[idx].right = right;
    nodes[idx].count = 0;
    idx as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit_box_at(x: f32) -> (Vec3, Vec3) {
        (Vec3::new(x, 0.0, 0.0), Vec3::new(x + 1.0, 1.0, 1.0))
    }

    #[test]
    fn empty_bvh_hits_nothing() {
        let bvh = Bvh::build(&[]);
        let ray = Ray::new(Vec3::ZERO, Vec3::Z);
        assert!(bvh.closest_hit(&ray, 0.0, 100.0, |_, _| Some((1.0, ()))).is_none());
    }

    #[test]
    fn every_triangle_is_stored_exactly_once() {
        let boxes: Vec<_> = (0..137).map(|i| unit_box_at(i as f32 * 1.5)).collect();
        let bvh = Bvh::build(&boxes);
        let mut seen = bvh.leaf_triangles();
        seen.sort();
        assert_eq!(seen, (0..137).collect::<Vec<_>>());
    }

    #[test]
    fn only_triangles_whose_box_is_touched_get_tested() {
        // 100 boxes in a row along x. A ray shot along +z through box 40 should test few of them.
        let boxes: Vec<_> = (0..100).map(|i| unit_box_at(i as f32 * 2.0)).collect();
        let bvh = Bvh::build(&boxes);
        let ray = Ray::new(Vec3::new(40.0 * 2.0 + 0.5, 0.5, -5.0), Vec3::Z);
        let mut tested = Vec::new();
        bvh.closest_hit(&ray, 0.0, 100.0, |i, _| {
            tested.push(i);
            None::<(f32, ())>
        });
        assert!(tested.contains(&40));
        assert!(tested.len() <= 8, "tested {} of 100", tested.len());
    }

    #[test]
    fn ray_parallel_to_an_axis_does_not_break_the_box_test() {
        // Direction has zero x and y: inverse direction is infinite on those axes.
        let boxes = vec![unit_box_at(0.0)];
        let bvh = Bvh::build(&boxes);
        let inside = Ray::new(Vec3::new(0.5, 0.5, -3.0), Vec3::Z);
        let outside = Ray::new(Vec3::new(5.5, 0.5, -3.0), Vec3::Z);
        assert!(bvh.closest_hit(&inside, 0.0, 100.0, |_, _| Some((3.0, ()))).is_some());
        assert!(bvh.closest_hit(&outside, 0.0, 100.0, |_, _| Some((3.0, ()))).is_none());
    }
}
