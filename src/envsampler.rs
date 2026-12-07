//! Importance sampling of the environment map.
//!
//! Plain cosine sampling rarely finds a small, very bright sun, so the pixels are noisy
//! (fireflies). Here we pick directions in proportion to how bright the map is there:
//! probability of a texel ~ luminance * sin(theta). The sin(theta) is because texels near
//! the poles of the picture cover a much smaller patch of sky than texels at the equator.
//! `sample` and `pdf` always agree, which is what keeps the estimate unbiased.

use glam::Vec3;
use std::f32::consts::{PI, TAU};
use crate::envmap::{direction_to_uv, uv_to_direction, EnvMap};
use crate::sampling::Rng;

pub struct EnvSampler {
    width: usize,
    height: usize,
    rotation: f32,
    prob: Vec<f32>,    // probability of picking each texel (sums to 1)
    row_cdf: Vec<f32>, // cumulative probability of rows
    col_cdf: Vec<f32>, // per row, cumulative probability of columns (row-major, normalized per row)
}

fn luminance(c: Vec3) -> f32 {
    0.2126 * c.x + 0.7152 * c.y + 0.0722 * c.z
}

impl EnvSampler {
    pub fn new(map: &EnvMap) -> EnvSampler {
        let (w, h) = (map.width(), map.height());
        let mut weight = vec![0.0f64; w * h];
        for y in 0..h {
            let sin_theta = (PI * (y as f32 + 0.5) / h as f32).sin();
            for x in 0..w {
                // Tiny floor so no direction has probability exactly zero.
                weight[y * w + x] = (luminance(map.pixel(x, y)).max(1e-6) * sin_theta) as f64;
            }
        }
        let total: f64 = weight.iter().sum();
        let prob: Vec<f32> = weight.iter().map(|&v| (v / total) as f32).collect();

        let mut row_cdf = Vec::with_capacity(h);
        let mut col_cdf = Vec::with_capacity(w * h);
        let mut running = 0.0f64;
        for y in 0..h {
            let row = &weight[y * w..(y + 1) * w];
            let row_sum: f64 = row.iter().sum();
            running += row_sum;
            row_cdf.push((running / total) as f32);
            let mut acc = 0.0f64;
            for &v in row {
                acc += v;
                col_cdf.push((acc / row_sum) as f32);
            }
        }
        EnvSampler { width: w, height: h, rotation: map.rotation(), prob, row_cdf, col_cdf }
    }

    /// Probability density, per unit of solid angle, of `sample` returning direction `d`.
    pub fn pdf(&self, d: Vec3) -> f32 {
        let d = d.normalize();
        if !d.is_finite() {
            return 0.0;
        }
        let (u, v) = direction_to_uv(d);
        let u = u + self.rotation / TAU;
        let u = u - u.floor(); // wrap into 0..1
        let x = ((u * self.width as f32) as usize).min(self.width - 1);
        let y = ((v * self.height as f32) as usize).min(self.height - 1);
        let sin_theta = (PI * v).sin().max(1e-6);
        self.prob[y * self.width + x] * (self.width * self.height) as f32 / (2.0 * PI * PI * sin_theta)
    }

    /// A random direction toward bright parts of the sky, and its pdf (per solid angle).
    pub fn sample(&self, rng: &mut Rng) -> (Vec3, f32) {
        let (w, h) = (self.width, self.height);
        // Draw each random number ONCE, then search for it. (Drawing inside the search closure
        // would pull a new number at every step and skew the probabilities.)
        let (pick_row, pick_col) = (rng.next_f32(), rng.next_f32());
        let y = self.row_cdf.partition_point(|&c| c <= pick_row).min(h - 1);
        let row = &self.col_cdf[y * w..(y + 1) * w];
        let x = row.partition_point(|&c| c <= pick_col).min(w - 1);
        // A random spot inside the chosen texel, so directions are not stuck on texel centers.
        let u = (x as f32 + rng.next_f32()) / w as f32;
        let v = (y as f32 + rng.next_f32()) / h as f32;
        let d = uv_to_direction(u - self.rotation / TAU, v); // undo the map rotation used by lookups
        (d, self.pdf(d))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Dim sky with one very bright patch (a "sun") at texel (x, y).
    fn sun_map(w: usize, h: usize, x: usize, y: usize, sun: f32) -> EnvMap {
        let mut px = vec![Vec3::splat(0.2); w * h];
        px[y * w + x] = Vec3::splat(sun);
        EnvMap::from_pixels(w, h, px)
    }

    #[test]
    fn pdf_integrates_to_one_over_the_sphere() {
        let map = sun_map(32, 16, 20, 5, 500.0);
        let sampler = EnvSampler::new(&map);
        // Sum pdf * (solid angle of a small cell) over a fine grid of directions.
        let (nu, nv) = (400, 200);
        let mut total = 0.0f64;
        for j in 0..nv {
            for i in 0..nu {
                let (u, v) = ((i as f32 + 0.5) / nu as f32, (j as f32 + 0.5) / nv as f32);
                let d = uv_to_direction(u, v);
                let cell = (2.0 * PI * PI * (PI * v).sin()) / (nu * nv) as f32;
                total += (sampler.pdf(d) * cell) as f64;
            }
        }
        assert!((total - 1.0).abs() < 0.02, "pdf integrates to {total}");
    }

    #[test]
    fn uniform_sky_gives_uniform_pdf() {
        // Away from the poles, a uniform sky must be sampled uniformly: pdf = 1 / (4 pi).
        let map = EnvMap::from_pixels(64, 32, vec![Vec3::ONE; 64 * 32]);
        let sampler = EnvSampler::new(&map);
        for d in [Vec3::X, -Vec3::Z, Vec3::new(1.0, 1.0, 1.0), Vec3::new(-1.0, -0.5, 2.0)] {
            let p = sampler.pdf(d);
            assert!((p * 4.0 * PI - 1.0).abs() < 0.03, "pdf {p}");
        }
    }

    #[test]
    fn sample_and_pdf_always_agree() {
        // This is what keeps the estimate unbiased (and the MIS weights right).
        let map = sun_map(32, 16, 7, 3, 300.0).with_rotation(0.9);
        let sampler = EnvSampler::new(&map);
        let mut rng = Rng::new(5);
        for _ in 0..5000 {
            let (d, p) = sampler.sample(&mut rng);
            assert!((d.length() - 1.0).abs() < 1e-4);
            assert!(p > 0.0 && (p - sampler.pdf(d)).abs() / p < 1e-3, "p = {p}, pdf = {}", sampler.pdf(d));
        }
    }

    #[test]
    fn most_samples_land_on_the_sun_in_the_right_place() {
        let map = sun_map(32, 16, 20, 5, 2000.0);
        let sampler = EnvSampler::new(&map);
        let sun_dir = uv_to_direction(20.5 / 32.0, 5.5 / 16.0);
        let mut rng = Rng::new(8);
        let n = 4000;
        let near = (0..n).filter(|_| sampler.sample(&mut rng).0.dot(sun_dir) > 0.97).count();
        assert!(near as f32 / n as f32 > 0.8, "only {near} of {n} samples found the sun");
    }

    #[test]
    fn sampling_follows_a_rotated_map() {
        // Spin the map: the sun moves, and the samples must follow it.
        let map = sun_map(32, 16, 20, 5, 2000.0).with_rotation(1.2);
        let sampler = EnvSampler::new(&map);
        let sun_dir = (0..1).map(|_| uv_to_direction(20.5 / 32.0 - 1.2 / TAU, 5.5 / 16.0)).next().unwrap();
        // Same direction the map's lookup treats as the sun:
        assert!(map.environment(sun_dir).x > 100.0, "the lookup disagrees about where the sun is");
        let mut rng = Rng::new(2);
        let near = (0..2000).filter(|_| sampler.sample(&mut rng).0.dot(sun_dir) > 0.97).count();
        assert!(near > 1500, "{near}");
    }

    #[test]
    fn samples_land_in_each_texel_as_often_as_the_probabilities_say() {
        // The strict check: count where samples really fall and compare with `prob`.
        let (w, h) = (16usize, 8usize);
        let mut px: Vec<Vec3> = (0..w * h).map(|i| Vec3::splat(0.2 + (i % 7) as f32)).collect();
        px[3 * w + 5] = Vec3::splat(80.0);
        let map = EnvMap::from_pixels(w, h, px);
        let sampler = EnvSampler::new(&map);
        let mut counts = vec![0usize; w * h];
        let mut rng = Rng::new(123);
        let n = 400_000;
        for _ in 0..n {
            let (d, _) = sampler.sample(&mut rng);
            let (u, v) = direction_to_uv(d);
            let x = ((u * w as f32) as usize).min(w - 1);
            let y = ((v * h as f32) as usize).min(h - 1);
            counts[y * w + x] += 1;
        }
        for i in 0..w * h {
            let expected = sampler.prob[i] as f64 * n as f64;
            if expected > 400.0 {
                // Counts are random: allow 4 standard deviations (sqrt of the expected count).
                let got = counts[i] as f64;
                assert!((got - expected).abs() < 4.0 * expected.sqrt(), "texel {i}: got {got}, expected {expected:.0}");
            }
        }
    }
}

