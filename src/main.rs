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
mod bvh;
mod compare;
mod envmap;
mod envsampler;
mod objreader;
mod refract;
mod sampling;
mod texture;
mod tonemap;
mod trace;
mod scenes;
mod options;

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
        Material::phong(Vec3::splat(0.7), Vec3::ZERO, 1.0),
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
            Material::phong(colors[i], specular, shininess[i]),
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
        Some("ibl") => run_ibl(&args[2..]),
        Some("compare") => match compare::run_compare(&args[2..]) {
            Ok(lines) => lines.iter().for_each(|l| println!("{l}")),
            Err(e) => eprintln!("{e}"),
        },
        _ => render_point_light_images(),
    }
}

/// `cargo run --release -- ibl [hdr file] [--spp 16] [--width 640] ...`
fn run_ibl(args: &[String]) {
    let opts = match options::IblOptions::parse(args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{e}");
            return;
        }
    };
        // Make the output folder first, so a long render is not lost to a missing folder.
    if let Some(dir) = std::path::Path::new(&opts.out).parent() {
        if !dir.as_os_str().is_empty() {
            std::fs::create_dir_all(dir).ok();
        }
    }
    let env = match envmap::EnvMap::load(&opts.hdr_path) {
        Ok(m) => m.with_rotation(opts.yaw_deg.to_radians()),
        Err(e) => {
            eprintln!("{e}");
            return;
        }
    };
    let aspect = opts.width as f32 / opts.height as f32;
    let built = match opts.scene {
        options::SceneName::Spheres => {
            let (scene, camera) = scenes::sphere_scene(aspect);
            Ok((scene, camera, 0))
        }
        options::SceneName::Placeholder => Ok(scenes::placeholder_helmet_scene(aspect, opts.bvh)),
        options::SceneName::Helmet => scenes::obj_helmet_scene(
            opts.model.as_deref().unwrap(),
            opts.albedo.as_deref(),
            opts.metalness.as_deref(),
            opts.model_yaw_deg,
            aspect,
            opts.bvh,
        ),
    };
    let (mut scene, camera, triangles) = match built {
        Ok(b) => b,
        Err(e) => {
            eprintln!("{e}");
            return;
        }
    };
    if !opts.floor && triangles > 0 && !opts.points {
        scenes::remove_floor(&mut scene);
    }
    if opts.glass_ball && triangles > 0 {
        scenes::add_glass_ball(&mut scene);
    }
    if triangles > 0 {
        println!("{triangles} triangles, bvh {}", if opts.bvh { "on" } else { "off" });
    }
    if opts.points {
        scenes::add_point_lights(&mut scene);
        let start = std::time::Instant::now();
        let film = render::render(&camera, &scene, opts.width, opts.height);
        film.save(&opts.out).unwrap();
        println!(
            "wrote {} ({}x{}, point lights, Blinn-Phong) in {:.1} s",
            opts.out, opts.width, opts.height, start.elapsed().as_secs_f32()
        );
        return;
    }
    let settings = render::IblSettings {
        width: opts.width,
        height: opts.height,
        samples: opts.samples,
        exposure: opts.exposure,
        clamp: opts.clamp,
        importance: opts.importance,
        progress: true,
    };
    if opts.threads > 0 {
        // Ignore the error if a pool already exists; the default (all cores) is fine then.
        rayon::ThreadPoolBuilder::new().num_threads(opts.threads).build_global().ok();
    }
    let start = std::time::Instant::now();
    let film = render::render_ibl(&camera, &scene, &env, &settings);
    film.save(&opts.out).unwrap();
    println!(
        "wrote {} ({}x{}, {} samples per pixel, exposure {}, clamp {:?}, {} sampling, {} threads) in {:.1} s",
        opts.out, opts.width, opts.height, opts.samples, opts.exposure, opts.clamp,
        if opts.importance { "importance" } else { "cosine" }, rayon::current_num_threads(), start.elapsed().as_secs_f32()
    );
}
