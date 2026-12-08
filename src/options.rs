//! Command-line options for `cargo run --release -- ibl ...`.

use std::str::FromStr;

#[derive(Debug, PartialEq)]
pub enum SceneName {
    Spheres,
    Placeholder, // stand-in helmet made of ellipsoids
    Helmet,      // the real model, needs --model
}

#[derive(Debug)]
pub struct IblOptions {
    pub hdr_path: String,
    pub scene: SceneName,
    pub width: u32,
    pub height: u32,
    pub samples: u32,
    pub exposure: f32,
    pub yaw_deg: f32,
    pub clamp: Option<f32>, // per-sample brightness limit that tames fireflies; None = off
    pub out: String,
    pub model: Option<String>, // path to the helmet .obj (for --scene helmet)
    pub model_yaw_deg: f32,    // turn the model to face the camera
    pub bvh: bool,             // false = test every triangle (for timing comparisons)
    pub importance: bool,      // true = aim extra rays at the bright parts of the sky
    pub threads: usize,        // 0 = use every core
    pub glass_ball: bool,      // true = add a clear glass ball next to the helmet
    pub points: bool,          // true = point lights + Blinn-Phong (the "before" image)
    pub floor: bool,           // false = no gray floor, so the HDR sky and ground stay visible
    pub albedo: Option<String>,    // color texture for the helmet (needs texture coordinates in the OBJ)
    pub metalness: Option<String>, // metalness texture (white = metal), optional
}

impl Default for IblOptions {
    fn default() -> Self {
        IblOptions {
            hdr_path: "assets/venice_dawn_1_1k.hdr".to_string(),
            scene: SceneName::Spheres,
            width: 640,
            height: 480,
            samples: 16,
            exposure: 1.0,
            yaw_deg: 0.0,
            clamp: Some(20.0),
            out: "ibl_spheres.png".to_string(),
            model: None,
            model_yaw_deg: 0.0,
            bvh: true,
            importance: true,
            threads: 0,
            glass_ball: false,
            points: false,
            floor: true,
            albedo: None,
            metalness: None,
        }
    }
}

fn num<T: FromStr>(key: &str, val: &str) -> Result<T, String> {
    val.parse().map_err(|_| format!("--{key}: '{val}' is not a valid number"))
}

impl IblOptions {
    /// `args` are the words after `ibl`. A word without `--` is the HDR file path.
    pub fn parse(args: &[String]) -> Result<IblOptions, String> {
        let mut o = IblOptions::default();
        let mut i = 0;
        while i < args.len() {
            let a = &args[i];
            if let Some(key) = a.strip_prefix("--") {
                let val = args.get(i + 1).ok_or(format!("--{key} needs a value"))?;
                match key {
                    "scene" => {
                        o.scene = match val.as_str() {
                            "spheres" => SceneName::Spheres,
                            "placeholder" => SceneName::Placeholder,
                            "helmet" => SceneName::Helmet,
                            other => return Err(format!("--scene: unknown scene '{other}' (try: spheres, placeholder, helmet)")),
                        }
                    }
                    "width" => o.width = num(key, val)?,
                    "height" => o.height = num(key, val)?,
                    "spp" => o.samples = num(key, val)?,
                    "exposure" => o.exposure = num(key, val)?,
                    "yaw" => o.yaw_deg = num(key, val)?,
                    "clamp" => o.clamp = if val == "off" { None } else { Some(num(key, val)?) },
                    "out" => o.out = val.clone(),
                    "model" => o.model = Some(val.clone()),
                    "model-yaw" => o.model_yaw_deg = num(key, val)?,
                    "sampling" => {
                        o.importance = match val.as_str() {
                            "cosine" => false,
                            "importance" => true,
                            _ => return Err("--sampling must be 'cosine' or 'importance'".to_string()),
                        }
                    }
                    "threads" => o.threads = num(key, val)?,
                    "glass-ball" => {
                        o.glass_ball = match val.as_str() {
                            "on" => true,
                            "off" => false,
                            _ => return Err("--glass-ball must be 'on' or 'off'".to_string()),
                        }
                    }
                    "bvh" => {
                        o.bvh = match val.as_str() {
                            "on" => true,
                            "off" => false,
                            _ => return Err("--bvh must be 'on' or 'off'".to_string()),
                        }
                    }
                    "floor" => {
                        o.floor = match val.as_str() {
                            "on" => true,
                            "off" => false,
                            _ => return Err("--floor must be 'on' or 'off'".to_string()),
                        }
                    }
                    "albedo" => o.albedo = Some(val.clone()),
                    "metalness" => o.metalness = Some(val.clone()),
                    "lighting" => {
                        o.points = match val.as_str() {
                            "hdr" => false,
                            "points" => true,
                            _ => return Err("--lighting must be 'hdr' or 'points'".to_string()),
                        }
                    }
                    _ => return Err(format!("unknown option --{key}")),
                }
                i += 2;
            } else {
                o.hdr_path = a.clone();
                i += 1;
            }
        }
        if o.width == 0 || o.height == 0 || o.samples == 0 {
            return Err("--width, --height and --spp must be at least 1".to_string());
        }
        if o.scene == SceneName::Helmet && o.model.is_none() {
            return Err("--scene helmet needs --model <file.obj>".to_string());
        }
        if !(o.exposure.is_finite() && o.exposure > 0.0) {
            return Err("--exposure must be a positive number".to_string());
        }
        if o.metalness.is_some() && o.albedo.is_none() {
            return Err("--metalness needs --albedo".to_string());
        }
        Ok(o)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn no_arguments_gives_the_defaults() {
        let o = IblOptions::parse(&[]).unwrap();
        assert_eq!((o.width, o.height, o.samples), (640, 480, 16));
        assert_eq!(o.clamp, Some(20.0));
    }

    #[test]
    fn reads_path_and_options() {
        let o = IblOptions::parse(&words("my_sky.hdr --spp 4 --width 100 --height 50 --exposure 0.5 --yaw -90 --out a.png")).unwrap();
        assert_eq!(o.hdr_path, "my_sky.hdr");
        assert_eq!((o.width, o.height, o.samples), (100, 50, 4));
        assert_eq!(o.exposure, 0.5);
        assert_eq!(o.yaw_deg, -90.0);
        assert_eq!(o.out, "a.png");
    }

    #[test]
    fn clamp_can_be_switched_off() {
        assert_eq!(IblOptions::parse(&words("--clamp off")).unwrap().clamp, None);
        assert_eq!(IblOptions::parse(&words("--clamp 5")).unwrap().clamp, Some(5.0));
    }

    #[test]
    fn bad_input_gives_a_clear_error() {
        assert!(IblOptions::parse(&words("--spp abc")).unwrap_err().contains("--spp"));
        assert!(IblOptions::parse(&words("--spp")).unwrap_err().contains("needs a value"));
        assert!(IblOptions::parse(&words("--bogus 1")).unwrap_err().contains("unknown"));
        assert!(IblOptions::parse(&words("--scene bogus")).unwrap_err().contains("unknown scene"));
        assert!(IblOptions::parse(&words("--scene helmet")).unwrap_err().contains("--model"));
        assert!(IblOptions::parse(&words("--bvh maybe")).unwrap_err().contains("on' or 'off"));
        assert!(IblOptions::parse(&words("--spp 0")).is_err());
        assert!(IblOptions::parse(&words("--exposure -1")).is_err());
    }

    #[test]
    fn scene_model_and_bvh_options() {
        let o = IblOptions::parse(&words("--scene helmet --model assets/helmet/wizard.obj --model-yaw 180 --bvh off")).unwrap();
        assert_eq!(o.scene, SceneName::Helmet);
        assert_eq!(o.model.as_deref(), Some("assets/helmet/wizard.obj"));
        assert_eq!(o.model_yaw_deg, 180.0);
        assert!(!o.bvh);
        assert_eq!(IblOptions::parse(&words("--scene placeholder")).unwrap().scene, SceneName::Placeholder);
        assert!(IblOptions::parse(&[]).unwrap().bvh);
    }

    #[test]
    fn sampling_and_threads_options() {
        let o = IblOptions::parse(&words("--sampling importance --threads 4")).unwrap();
        assert!(o.importance);
        assert_eq!(o.threads, 4);
        let d = IblOptions::parse(&[]).unwrap();
        assert!(d.importance && d.threads == 0); // importance sampling is the default
        assert!(!IblOptions::parse(&words("--sampling cosine")).unwrap().importance);
        assert!(IblOptions::parse(&words("--sampling both")).unwrap_err().contains("'cosine' or 'importance'"));
    }

    #[test]
    fn lighting_option() {
        assert!(IblOptions::parse(&words("--lighting points")).unwrap().points);
        assert!(!IblOptions::parse(&words("--lighting hdr")).unwrap().points);
        assert!(!IblOptions::parse(&[]).unwrap().points);
        assert!(IblOptions::parse(&words("--lighting lamp")).unwrap_err().contains("'hdr' or 'points'"));
    }

    #[test]
    fn glass_ball_option() {
        assert!(!IblOptions::parse(&[]).unwrap().glass_ball);
        assert!(IblOptions::parse(&words("--glass-ball on")).unwrap().glass_ball);
        assert!(IblOptions::parse(&words("--glass-ball yes")).unwrap_err().contains("'on' or 'off'"));
    }

    #[test]
    fn texture_options() {
        let o = IblOptions::parse(&words("--albedo a.png --metalness m.png")).unwrap();
        assert_eq!((o.albedo.as_deref(), o.metalness.as_deref()), (Some("a.png"), Some("m.png")));
        assert!(IblOptions::parse(&[]).unwrap().albedo.is_none());
        assert!(IblOptions::parse(&words("--metalness m.png")).unwrap_err().contains("--albedo"));
    }

    #[test]
    fn floor_option() {
        assert!(IblOptions::parse(&[]).unwrap().floor);
        assert!(!IblOptions::parse(&words("--floor off")).unwrap().floor);
        assert!(IblOptions::parse(&words("--floor sand")).unwrap_err().contains("'on' or 'off'"));
    }
}
