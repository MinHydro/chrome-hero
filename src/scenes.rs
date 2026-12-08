//! Ready-made scenes. Each returns the scene and a camera that frames it.

use glam::Vec3;
use glam::Mat4;
use crate::camera::Camera;
use crate::mesh::{uv_ellipsoid, PolyMesh};
use crate::objreader;
use crate::material::Material;
use crate::plane::Plane;
use crate::scene::{PointLight, Scene};
use crate::shape::Shape;
use crate::sphere::Sphere;
use crate::texture::Texture;
use std::sync::Arc;
use crate::transform::Transform;

/// The fallback scene: a matte red ball, a chrome ball and a glass ball on a gray floor.
pub fn sphere_scene(aspect: f32) -> (Scene, Camera) {
    let shapes: Vec<Box<dyn Shape>> = vec![
        Box::new(Plane::new(Transform::identity(), Material::matte(Vec3::splat(0.55)))),
        Box::new(Sphere::new(Vec3::new(-2.5, 1.0, -6.0), 1.0, Material::matte(Vec3::new(0.8, 0.12, 0.1)))),
        Box::new(Sphere::new(Vec3::new(0.0, 1.0, -6.0), 1.0, Material::chrome())),
        Box::new(Sphere::new(Vec3::new(2.5, 1.0, -6.0), 1.0, Material::glass(1.5, Vec3::ONE))),
    ];
    let scene = Scene { shapes, lights: vec![], ambient: Vec3::ZERO, background: Vec3::ZERO };
    let camera = Camera::new(Vec3::new(0.0, 1.8, 2.0), Vec3::new(0.0, 0.9, -6.0), Vec3::Y, 50.0, aspect);
    (scene, camera)
}

/// Lights for the "before" image: a bright key light, a dimmer fill, a little ambient light
/// and a dark background (the same look as the original four renders).
pub fn add_point_lights(scene: &mut Scene) {
    scene.lights = vec![
        PointLight { position: Vec3::new(4.0, 6.0, -3.0), intensity: Vec3::splat(0.85) },
        PointLight { position: Vec3::new(-4.0, 3.0, -2.0), intensity: Vec3::splat(0.35) },
    ];
    scene.ambient = Vec3::splat(0.12);
    scene.background = Vec3::new(0.05, 0.05, 0.08);
}


/// Material for a helmet part, chosen by its name in the OBJ file (case does not matter):
/// visor/glass -> red-tinted glass, dome/black -> matte dark gray, anything else (the shell) -> gold.
/// The gold is a mirror whose reflection is tinted yellow, so the shell still shows the sky.
pub fn helmet_material(part: &str) -> Material {
    let name = part.to_lowercase();
    if name.contains("visor") || name.contains("glass") {
        Material::glass(1.5, Vec3::new(1.0, 0.3, 0.25))
    } else if name.contains("dome") || name.contains("black") {
        Material::matte(Vec3::splat(0.12))
    } else {
        Material { mirror: Vec3::new(0.95, 0.75, 0.35), ..Material::chrome() } // gold
    }
}

/// A stand-in helmet made of three ellipsoids (shell, visor, dome), facing +Z.
/// Used until the real model arrives, and as the fallback if it never does.
pub fn placeholder_helmet_parts() -> Vec<PolyMesh> {
    vec![
        uv_ellipsoid(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 1.15, 1.05), 48, 96, helmet_material("shell")),
        uv_ellipsoid(Vec3::new(0.0, 0.1, 0.8), Vec3::new(0.8, 0.42, 0.6), 32, 64, helmet_material("visor")),
        uv_ellipsoid(Vec3::new(0.0, 1.0, -0.2), Vec3::new(0.5, 0.25, 0.7), 24, 48, helmet_material("dome")),
    ]
}

/// Scale the model to `height`, stand it on the floor (y = 0) at (center_x, center_z),
/// and turn it `yaw_deg` degrees about the vertical axis. Works for any model size or position.
pub fn fit_and_place(parts: Vec<PolyMesh>, height: f32, center_x: f32, center_z: f32, yaw_deg: f32) -> Vec<PolyMesh> {
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = Vec3::splat(f32::NEG_INFINITY);
    for p in &parts {
        let (a, b) = p.bounds();
        lo = lo.min(a);
        hi = hi.max(b);
    }
    let scale = height / (hi.y - lo.y);
    let mid = (lo + hi) * 0.5;
    // Applied right to left: move the model's bottom-center to the origin, scale it,
    // turn it, then move it to its place in the scene.
    let m = Mat4::from_translation(Vec3::new(center_x, 0.0, center_z))
        * Mat4::from_rotation_y(yaw_deg.to_radians())
        * Mat4::from_scale(Vec3::splat(scale))
        * Mat4::from_translation(Vec3::new(-mid.x, -lo.y, -mid.z));
    parts.into_iter().map(|p| p.transformed(&m)).collect()
}

/// Optional clear glass ball for the helmet scenes (`--glass-ball on`). It sits on the floor to the
/// left of the helmet, where it stays fully inside the frame of the helmet camera, and shows
/// refraction (the sky upside down inside it) next to the gold mirror and the matte floor.
pub const GLASS_BALL_CENTER: Vec3 = Vec3::new(-3.0, 0.45, -5.8);
pub const GLASS_BALL_RADIUS: f32 = 0.45;

pub fn add_glass_ball(scene: &mut Scene) {
    scene.shapes.push(Box::new(Sphere::new(GLASS_BALL_CENTER, GLASS_BALL_RADIUS, Material::glass(1.5, Vec3::ONE))));
}

/// Floor + helmet parts + a camera that frames a 2.4-high helmet standing at z = -6.
/// Returns the scene, the camera and the number of triangles.
pub fn helmet_scene(parts: Vec<PolyMesh>, aspect: f32, use_bvh: bool) -> (Scene, Camera, usize) {
    let mut shapes: Vec<Box<dyn Shape>> =
        vec![Box::new(Plane::new(Transform::identity(), Material::matte(Vec3::splat(0.15))))];
    let mut triangles = 0;
    for mut part in parts {
        part.use_bvh = use_bvh;
        triangles += part.triangles.len();
        shapes.push(Box::new(part));
    }
    let scene = Scene { shapes, lights: vec![], ambient: Vec3::ZERO, background: Vec3::ZERO };
    let camera = Camera::new(Vec3::new(3.0, 2.6, -2.8), Vec3::new(0.0, 1.1, -6.0), Vec3::Y, 40.0, aspect);
    (scene, camera, triangles)
}

/// Take the gray floor out of a helmet scene, so rays that miss the helmet see the HDR map
/// (sky and ground) instead. The floor is always the first shape (see `helmet_scene`).
pub fn remove_floor(scene: &mut Scene) {
    scene.shapes.remove(0);
}

pub fn placeholder_helmet_scene(aspect: f32, use_bvh: bool) -> (Scene, Camera, usize) {
    helmet_scene(fit_and_place(placeholder_helmet_parts(), 2.4, 0.0, -6.0, 0.0), aspect, use_bvh)
}

/// Attach texture maps to every part that has texture coordinates. The albedo (color) map is
/// gamma encoded; the metalness map is plain data. Parts without UVs keep their named material.
pub fn apply_textures(parts: &mut [PolyMesh], albedo: &str, metalness: Option<&str>) -> Result<(), String> {
    let albedo = Arc::new(Texture::load(albedo, true)?);
    let metal = match metalness {
        Some(p) => Some(Arc::new(Texture::load(p, false)?)),
        None => None,
    };
    for part in parts.iter_mut() {
        if !part.uvs.is_empty() {
            part.albedo = Some(albedo.clone());
            part.metalness = metal.clone();
        }
    }
    Ok(())
}

/// The real model, optionally with texture maps (color and metalness) placed by its UV
/// coordinates. `yaw_deg` turns it to face the camera (try 0, then 180 if you see its back).
pub fn obj_helmet_scene(
    path: &str,
    albedo: Option<&str>,
    metalness: Option<&str>,
    yaw_deg: f32,
    aspect: f32,
    use_bvh: bool,
) -> Result<(Scene, Camera, usize), String> {
    let data = objreader::read_obj_file(path)?;
    if data.parts.is_empty() {
        return Err(format!("{path} has no triangles"));
    }
    let mut parts = data.into_meshes(helmet_material);
    if let Some(a) = albedo {
        apply_textures(&mut parts, a, metalness)?;
    }
    Ok(helmet_scene(fit_and_place(parts, 2.4, 0.0, -6.0, yaw_deg), aspect, use_bvh))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sphere_scene_has_a_floor_and_three_balls() {
        let (scene, _) = sphere_scene(1.5);
        assert_eq!(scene.shapes.len(), 4);
    }

    #[test]
    fn parts_get_materials_from_their_names() {
        assert!(helmet_material("Visor_glass").transparent);
        assert!(helmet_material("GLASS").transparent);
        let dome = helmet_material("dome");
        assert!(!dome.transparent && dome.mirror == Vec3::ZERO && dome.diffuse.max_element() < 0.2);
        for name in ["shell", "body", "Helmet.001"] {
            let m = helmet_material(name);
            assert!(m.mirror.max_element() > 0.0, "{name} should be a mirror");
            assert!(m.mirror.x > m.mirror.z, "{name} should be tinted gold (more red than blue)");
        }
    }

    #[test]
    fn the_glass_ball_is_visible_and_not_hidden_behind_the_helmet() {
        let (mut scene, camera, _) = placeholder_helmet_scene(4.0 / 3.0, true);
        let before = scene.shapes.len();
        add_glass_ball(&mut scene);
        assert_eq!(scene.shapes.len(), before + 1);
        // Aim a ray from the camera at the ball's center: the first thing it meets must be the ball.
        let to_ball = (GLASS_BALL_CENTER - camera.origin()).normalize();
        let hit = scene.hit(&crate::ray::Ray::new(camera.origin(), to_ball), 1e-4, f32::INFINITY).unwrap();
        assert!(hit.material.transparent, "something is in front of the glass ball");
        assert!((hit.point - GLASS_BALL_CENTER).length() < GLASS_BALL_RADIUS + 1e-3);
    }

    #[test]
    fn placeholder_has_three_parts_with_real_triangle_counts() {
        let parts = placeholder_helmet_parts();
        assert_eq!(parts.len(), 3);
        assert!(parts.iter().map(|p| p.triangles.len()).sum::<usize>() > 5000);
    }

    #[test]
    fn fit_and_place_stands_the_model_on_the_floor_at_the_right_height() {
        // A model that starts in a strange place and size.
        let weird = uv_ellipsoid(Vec3::new(40.0, -12.0, 7.0), Vec3::new(3.0, 5.0, 2.0), 16, 24, Material::chrome());
        let placed = fit_and_place(vec![weird], 2.4, 1.0, -6.0, 0.0);
        let (lo, hi) = placed[0].bounds();
        assert!(lo.y.abs() < 1e-3, "bottom at {}", lo.y);
        assert!((hi.y - 2.4).abs() < 1e-3, "top at {}", hi.y);
        assert!(((lo.x + hi.x) * 0.5 - 1.0).abs() < 1e-3 && ((lo.z + hi.z) * 0.5 + 6.0).abs() < 1e-3);
    }

    #[test]
    fn yaw_turns_the_model_about_the_vertical_axis() {
        let long_x = uv_ellipsoid(Vec3::ZERO, Vec3::new(3.0, 1.0, 1.0), 16, 24, Material::chrome());
        let turned = fit_and_place(vec![long_x], 2.4, 0.0, -6.0, 90.0);
        let (lo, hi) = turned[0].bounds();
        assert!((hi.z - lo.z) > 2.0 * (hi.x - lo.x), "x extent {} z extent {}", hi.x - lo.x, hi.z - lo.z);
    }

    #[test]
    fn the_camera_looks_straight_at_the_helmet() {
        let (scene, camera, tris) = placeholder_helmet_scene(4.0 / 3.0, true);
        assert!(tris > 5000);
        let hit = scene.hit(&camera.get_ray(0.0, 0.0), 1e-4, f32::INFINITY).expect("center ray should hit the helmet");
        assert!(hit.point.y > 0.5, "hit the floor instead of the helmet: {:?}", hit.point);
    }

    #[test]
    fn missing_model_file_gives_a_clear_error() {
        let err = obj_helmet_scene("assets/helmet/nope.obj", None, None, 0.0, 1.0, true).err().unwrap();
        assert!(err.contains("nope.obj"), "{err}");
    }

    #[test]
    fn point_light_mode_adds_two_lights() {
        let (mut scene, _) = sphere_scene(1.5);
        add_point_lights(&mut scene);
        assert_eq!(scene.lights.len(), 2);
    }

    #[test]
    fn missing_texture_file_gives_a_clear_error() {
        let mut parts = placeholder_helmet_parts();
        let err = apply_textures(&mut parts, "assets/helmet/nope.png", None).err().unwrap();
        assert!(err.contains("nope.png"), "{err}");
    }

    #[test]
    fn textures_attach_only_to_parts_with_texture_coordinates() {
        // The placeholder ellipsoids have no UVs, so they keep their named materials.
        let dir = std::env::temp_dir();
        let path = dir.join(format!("chrome_hero_tex_{}.png", std::process::id()));
        image::RgbImage::from_pixel(2, 2, image::Rgb([200, 100, 50])).save(&path).unwrap();
        let mut parts = placeholder_helmet_parts();
        apply_textures(&mut parts, path.to_str().unwrap(), None).unwrap();
        std::fs::remove_file(&path).ok();
        assert!(parts.iter().all(|p| p.albedo.is_none()));
    }

    #[test]
    fn floor_can_be_removed_from_a_helmet_scene() {
        let (mut scene, camera, _) = placeholder_helmet_scene(4.0 / 3.0, true);
        let before = scene.shapes.len();
        remove_floor(&mut scene);
        assert_eq!(scene.shapes.len(), before - 1);
        // The helmet is still there: the center ray hits it.
        assert!(scene.hit(&camera.get_ray(0.0, 0.0), 1e-4, f32::INFINITY).is_some());
    }
}
