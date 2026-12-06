// Temporary: some new modules are not used by main yet. Remove this line once trace.rs uses them.
#![allow(dead_code)]

mod camera;
mod film;
mod material;
mod plane;
mod ray;
mod render;
mod scene;
mod shape;
mod sphere;
mod transform;
mod mesh;
mod envmap;
mod objreader;
mod refract;
mod sampling;
mod tonemap;

use glam::Vec3;
use camera::Camera;
use material::Material;
use plane::Plane;
use scene::{PointLight, Scene};
use shape::Shape;
use sphere::Sphere;
use transform::Transform;

fn ground() -> Box<dyn Shape> {
    Box::new(Plane::new(
        Transform::identity(),
        Material { diffuse: Vec3::splat(0.7), specular: Vec3::ZERO, shininess: 1.0 },
    ))
}

/// Ground plus four spheres sitting on it (center y = radius = 1).
fn objects(colors: [Vec3; 4], specular: Vec3, shininess: [f32; 4]) -> Vec<Box<dyn Shape>> {
    let xs = [-3.0, -1.0, 1.0, 3.0];
    let zs = [-6.5, -5.5, -6.5, -5.5];
    let mut shapes = vec![ground()];
    for i in 0..4 {
        shapes.push(Box::new(Sphere::new(
            Vec3::new(xs[i], 1.0, zs[i]),
            1.0,
            Material { diffuse: colors[i], specular, shininess: shininess[i] },
        )));
    }
    shapes
}

/// The original four point-light renders (Blinn-Phong): these become the "before" images.
fn render_point_light_images() {
    let (width, height) = (1024u32, 768u32);
    let aspect = width as f32 / height as f32;
    let fov = 50.0;
    let ambient = Vec3::splat(0.12);
    let background = Vec3::new(0.05, 0.05, 0.08);
    let colors = [
        Vec3::new(0.9, 0.1, 0.1),
        Vec3::new(0.1, 0.7, 0.2),
        Vec3::new(0.1, 0.3, 0.9),
        Vec3::new(0.95, 0.8, 0.1),
    ];

    // Image 1: Blinn-Phong, two white lights, front-high camera
    let scene1 = Scene {
        shapes: objects(colors, Vec3::splat(0.6), [40.0; 4]),
        lights: vec![
            PointLight { position: Vec3::new(-4.0, 6.0, 1.0), intensity: Vec3::splat(0.8) },
            PointLight { position: Vec3::new(5.0, 4.0, -1.0), intensity: Vec3::splat(0.5) },
        ],
        ambient,
        background,
    };
    let cam1 = Camera::new(Vec3::new(0.0, 3.0, 2.0), Vec3::new(0.0, 0.5, -6.0), Vec3::Y, fov, aspect);
    render::render(&cam1, &scene1, width, height).save("render1_blinn_phong.png").unwrap();

    // Image 2: Lambert (specular = 0), same lights, camera from the left
    let scene2 = Scene {
        shapes: objects(colors, Vec3::ZERO, [40.0; 4]),
        lights: vec![
            PointLight { position: Vec3::new(-4.0, 6.0, 1.0), intensity: Vec3::splat(0.8) },
            PointLight { position: Vec3::new(5.0, 4.0, -1.0), intensity: Vec3::splat(0.5) },
        ],
        ambient,
        background,
    };
    let cam2 = Camera::new(Vec3::new(-4.0, 2.0, 2.0), Vec3::new(0.0, 0.5, -6.0), Vec3::Y, fov, aspect);
    render::render(&cam2, &scene2, width, height).save("render2_lambert.png").unwrap();

    // Image 3: Blinn-Phong, colored lights, varied shininess, camera from the right
    let scene3 = Scene {
        shapes: objects(colors, Vec3::splat(0.8), [8.0, 24.0, 64.0, 128.0]),
        lights: vec![
            PointLight { position: Vec3::new(3.0, 5.0, 3.0), intensity: Vec3::new(1.0, 0.6, 0.4) },
            PointLight { position: Vec3::new(-5.0, 3.0, -3.0), intensity: Vec3::new(0.3, 0.5, 1.0) },
        ],
        ambient,
        background,
    };
    let cam3 = Camera::new(Vec3::new(3.0, 2.5, 3.0), Vec3::new(0.0, 0.5, -6.0), Vec3::Y, fov, aspect);
    render::render(&cam3, &scene3, width, height).save("render3_colored_lights.png").unwrap();

    // Image 4: four identical red spheres, shininess 4 / 16 / 64 / 256
    let red = Vec3::new(0.8, 0.1, 0.1);
    let scene4 = Scene {
        shapes: objects([red; 4], Vec3::ONE, [4.0, 16.0, 64.0, 256.0]),
        lights: vec![
            PointLight { position: Vec3::new(-4.0, 6.0, 2.0), intensity: Vec3::splat(0.9) },
            PointLight { position: Vec3::new(4.0, 5.0, 1.0), intensity: Vec3::splat(0.4) },
        ],
        ambient,
        background,
    };
    let cam4 = Camera::new(Vec3::new(0.0, 3.0, 2.0), Vec3::new(0.0, 0.5, -6.0), Vec3::Y, fov, aspect);
    render::render(&cam4, &scene4, width, height).save("render4_shininess.png").unwrap();

    println!("Rendered 4 images.");
}
/// Loads an HDR map, saves a tone-mapped picture of it, and prints what is inside.
/// Proves the file loads and that it really holds values above 1 (HDR).
fn preview(path: &str) {
    let map = match envmap::EnvMap::load(path) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("{e}");
            return;
        }
    };
    let (w, h) = (map.width(), map.height());
    let mut film = film::Film::new(w as u32, h as u32);
    let mut sum = Vec3::ZERO;
    for y in 0..h {
        for x in 0..w {
            let c = map.pixel(x, y);
            sum += c;
            film.set_pixel(x as u32, y as u32, tonemap::display_color(c, 1.0));
        }
    }
    let mean = sum / (w * h) as f32;
    film.save("map_preview.png").unwrap();
    println!("{path}: {w} x {h} pixels");
    println!("brightest value: {:.1}   average value: {:.3}", map.max_value(), mean.dot(Vec3::splat(1.0 / 3.0)));
    println!("(an ordinary 8-bit picture could not store anything above 1.0)");
    println!("wrote map_preview.png");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("preview") => {
            let path = args.get(2).map(String::as_str).unwrap_or("assets/venice_dawn_1_1k.hdr");
            preview(path);
        }
        _ => render_point_light_images(),
    }
}
