//! `cargo run --release -- compare reference.png other.png [more.png ...]`
//!
//! Measures how far each image is from a reference render (the same scene at a very high
//! sample count). Two numbers per image, both on the 0 to 255 display scale:
//!   RMSE          how noisy / wrong the image is (0 = identical)
//!   mean offset   average (image - reference): negative means the image is darker, i.e. it lost
//!                 light. A noisy-but-fair estimate sits near 0; a biased trick (like clamping
//!                 bright samples) shows up here as a negative number.

pub struct Diff {
    pub rmse: f64,
    pub mean_offset: f64,
}

/// Compares two equally sized byte buffers (RGB, one byte per channel).
pub fn compare_bytes(reference: &[u8], other: &[u8]) -> Result<Diff, String> {
    if reference.len() != other.len() {
        return Err(format!("the images have different sizes ({} vs {} values)", reference.len(), other.len()));
    }
    if reference.is_empty() {
        return Err("the images are empty".to_string());
    }
    let n = reference.len() as f64;
    let (mut sum_sq, mut sum) = (0.0f64, 0.0f64);
    for (&r, &o) in reference.iter().zip(other) {
        let d = o as f64 - r as f64;
        sum_sq += d * d;
        sum += d;
    }
    Ok(Diff { rmse: (sum_sq / n).sqrt(), mean_offset: sum / n })
}

fn load_rgb8(path: &str) -> Result<(u32, u32, Vec<u8>), String> {
    let img = image::open(path).map_err(|e| format!("can't read image {path}: {e}"))?.to_rgb8();
    Ok((img.width(), img.height(), img.into_raw()))
}

/// Runs the command and returns the lines to print.
pub fn run_compare(args: &[String]) -> Result<Vec<String>, String> {
    if args.len() < 2 {
        return Err("usage: compare <reference.png> <image.png> [more images...]".to_string());
    }
    let (rw, rh, reference) = load_rgb8(&args[0])?;
    let mut lines = vec![format!("reference: {} ({}x{})", args[0], rw, rh)];
    for path in &args[1..] {
        let (w, h, pixels) = load_rgb8(path)?;
        if (w, h) != (rw, rh) {
            return Err(format!("{path} is {w}x{h} but the reference is {rw}x{rh}"));
        }
        let d = compare_bytes(&reference, &pixels)?;
        lines.push(format!("{path}: RMSE {:.2}, mean offset {:+.2} (0 to 255 scale)", d.rmse, d.mean_offset));
    }
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    #[test]
    fn identical_images_have_zero_difference() {
        let a = vec![10u8, 20, 30, 40, 50, 60];
        let d = compare_bytes(&a, &a).unwrap();
        assert_eq!((d.rmse, d.mean_offset), (0.0, 0.0));
    }

    #[test]
    fn a_constant_brighter_image_gives_that_rmse_and_a_positive_offset() {
        let a = vec![100u8; 12];
        let b = vec![110u8; 12];
        let d = compare_bytes(&a, &b).unwrap();
        assert!((d.rmse - 10.0).abs() < 1e-9 && (d.mean_offset - 10.0).abs() < 1e-9);
        // The other way round: darker, so the offset is negative but the RMSE is the same.
        let d = compare_bytes(&b, &a).unwrap();
        assert!((d.rmse - 10.0).abs() < 1e-9 && (d.mean_offset + 10.0).abs() < 1e-9);
    }

    #[test]
    fn noise_that_averages_out_has_rmse_but_no_offset() {
        let a = vec![100u8, 100, 100, 100];
        let b = vec![90u8, 110, 95, 105];
        let d = compare_bytes(&a, &b).unwrap();
        assert!(d.rmse > 7.0 && d.mean_offset.abs() < 1e-9);
    }

    #[test]
    fn different_sizes_and_empty_images_are_errors() {
        assert!(compare_bytes(&[1, 2, 3], &[1, 2]).is_err());
        assert!(compare_bytes(&[], &[]).is_err());
    }

    #[test]
    fn the_command_reads_files_and_reports_each_image() {
        let dir = std::env::temp_dir();
        let pid = std::process::id();
        let (p1, p2, p3) = (
            dir.join(format!("ch_cmp_ref_{pid}.png")),
            dir.join(format!("ch_cmp_a_{pid}.png")),
            dir.join(format!("ch_cmp_small_{pid}.png")),
        );
        RgbImage::from_pixel(4, 4, Rgb([100, 100, 100])).save(&p1).unwrap();
        RgbImage::from_pixel(4, 4, Rgb([90, 90, 90])).save(&p2).unwrap();
        RgbImage::from_pixel(2, 2, Rgb([90, 90, 90])).save(&p3).unwrap();
        let s = |p: &std::path::PathBuf| p.to_str().unwrap().to_string();

        let lines = run_compare(&[s(&p1), s(&p2)]).unwrap();
        assert_eq!(lines.len(), 2);
        assert!(lines[1].contains("RMSE 10.00") && lines[1].contains("-10.00"), "{}", lines[1]);

        let err = run_compare(&[s(&p1), s(&p3)]).unwrap_err();
        assert!(err.contains("2x2") && err.contains("4x4"), "{err}");
        assert!(run_compare(&[s(&p1)]).unwrap_err().contains("usage"));
        assert!(run_compare(&[s(&p1), "nope.png".to_string()]).unwrap_err().contains("nope.png"));
        for p in [p1, p2, p3] {
            std::fs::remove_file(p).ok();
        }
    }
}
