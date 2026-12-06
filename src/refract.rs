//! The glass math from the Refraction lecture: reflect, refract, Schlick, and the Fresnel angle.

use glam::Vec3;

/// Mirror direction: r = d - 2 (d . n) n. `d` and `n` are unit vectors.
pub fn reflect(d: Vec3, n: Vec3) -> Vec3 {
    d - 2.0 * d.dot(n) * n
}

/// Refract unit direction `d` through unit normal `n` (which faces the side `d` comes from).
/// `eta` = n / n_t. Returns None when no refracted direction exists (total internal reflection).
pub fn refract(d: Vec3, n: Vec3, eta: f32) -> Option<Vec3> {
    let cos_theta = -d.dot(n); // > 0 for a ray coming in
    let k = 1.0 - eta * eta * (1.0 - cos_theta * cos_theta);
    if k < 0.0 {
        return None; // sin(phi) > 1
    }
    let tangent = eta * (d + cos_theta * n); // scaled tangent part
    Some(tangent - k.sqrt() * n) // minus cos(phi) n
}

/// Schlick's approximation of the Fresnel reflectance R(theta).
/// `cos_theta`: cosine of the angle on the AIR side (0..1). `n_t`: index of refraction of the glass.
pub fn schlick(cos_theta: f32, n_t: f32) -> f32 {
    let r0 = ((n_t - 1.0) / (n_t + 1.0)).powi(2); // head-on reflectance: 0.04 for glass
    r0 + (1.0 - r0) * (1.0 - cos_theta).powi(5)
}

/// Which cosine to feed Schlick: going IN, the incident angle; going OUT, the angle of the
/// REFRACTED ray `t` (that is the air side). `n_f` faces the incoming ray.
pub fn fresnel_cos(d: Vec3, t: Vec3, n_f: Vec3, entering: bool) -> f32 {
    if entering { -d.dot(n_f) } else { -t.dot(n_f) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GLASS: f32 = 1.5;

    fn ray_at_angle(theta_deg: f32) -> Vec3 {
        // Unit direction arriving at a floor (normal +Y) at angle theta from the normal.
        let t = theta_deg.to_radians();
        Vec3::new(t.sin(), -t.cos(), 0.0)
    }

    fn sin_angle_to_normal(v: Vec3, n: Vec3) -> f32 {
        v.cross(n).length()
    }

    #[test]
    fn reflect_off_a_floor_flips_y() {
        let d = Vec3::new(1.0, -1.0, 0.0).normalize();
        let r = reflect(d, Vec3::Y);
        assert!((r - Vec3::new(1.0, 1.0, 0.0).normalize()).length() < 1e-6);
    }

    #[test]
    fn no_boundary_means_no_bend() {
        let d = ray_at_angle(30.0);
        let t = refract(d, Vec3::Y, 1.0).unwrap();
        assert!((t - d).length() < 1e-6);
    }

    #[test]
    fn head_on_does_not_bend() {
        let t = refract(-Vec3::Y, Vec3::Y, 1.0 / GLASS).unwrap();
        assert!((t - (-Vec3::Y)).length() < 1e-6);
    }

    #[test]
    fn snells_law_air_into_glass() {
        // n sin(theta) = n_t sin(phi), with n = 1 and n_t = 1.5.
        for deg in [10.0, 30.0, 45.0, 60.0, 80.0] {
            let d = ray_at_angle(deg);
            let t = refract(d, Vec3::Y, 1.0 / GLASS).unwrap();
            let lhs = 1.0 * sin_angle_to_normal(d, Vec3::Y);
            let rhs = GLASS * sin_angle_to_normal(t, Vec3::Y);
            assert!((lhs - rhs).abs() < 1e-5, "{deg} degrees: {lhs} vs {rhs}");
            assert!((t.length() - 1.0).abs() < 1e-5, "refracted ray must be unit length");
            assert!(t.y < 0.0, "refracted ray keeps going through the surface");
        }
    }

    #[test]
    fn bends_toward_the_normal_going_in_and_away_going_out() {
        let d = ray_at_angle(40.0);
        let into = refract(d, Vec3::Y, 1.0 / GLASS).unwrap();
        assert!(sin_angle_to_normal(into, Vec3::Y) < sin_angle_to_normal(d, Vec3::Y));
        let out = refract(d, Vec3::Y, GLASS).unwrap_or(Vec3::ZERO);
        // 40 degrees from inside glass still escapes (critical angle is 41.8 degrees) and bends away.
        assert!(sin_angle_to_normal(out, Vec3::Y) > sin_angle_to_normal(d, Vec3::Y));
    }

    #[test]
    fn total_internal_reflection_past_the_critical_angle() {
        // Leaving glass: eta = 1.5. Critical angle = asin(1 / 1.5) = 41.8 degrees.
        assert!(refract(ray_at_angle(41.0), Vec3::Y, GLASS).is_some());
        assert!(refract(ray_at_angle(42.5), Vec3::Y, GLASS).is_none());
        assert!(refract(ray_at_angle(45.0), Vec3::Y, GLASS).is_none());
        // Entering glass never has total internal reflection, even at a grazing angle.
        assert!(refract(ray_at_angle(89.0), Vec3::Y, 1.0 / GLASS).is_some());
    }

    #[test]
    fn schlick_matches_the_lecture_values() {
        let cases = [(0.0f32, 0.04), (60.0, 0.07), (80.0, 0.41), (90.0, 1.0)];
        for (deg, expected) in cases {
            let r = schlick(deg.to_radians().cos(), GLASS);
            assert!((r - expected).abs() < 0.005, "{deg} degrees: {r} vs {expected}");
        }
    }

    #[test]
    fn schlick_head_on_values_for_other_materials() {
        assert!((schlick(1.0, 1.33) - 0.02).abs() < 0.002); // water
        assert!((schlick(1.0, 2.42) - 0.17).abs() < 0.005); // diamond
    }

    #[test]
    fn fresnel_cos_uses_the_air_side_angle() {
        let n = Vec3::Y;
        let d = ray_at_angle(30.0);
        let t = refract(d, n, 1.0 / GLASS).unwrap();
        // Entering: the incident angle. Leaving: the angle of the refracted (air-side) ray.
        assert!((fresnel_cos(d, t, n, true) - 30f32.to_radians().cos()).abs() < 1e-5);
        assert!((fresnel_cos(d, t, n, false) - (-t.dot(n))).abs() < 1e-6);
    }
}
