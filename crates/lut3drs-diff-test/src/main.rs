use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use lut3drs::{apply_lut3d_rgb24, apply_lut3d_rgbaf32, write_cube_3d, Interpolation, Preset};

struct ParityStats {
    max_diff: u8,
    mean_abs_diff: f64,
    rmse: f64,
    psnr_db: f64,
}

fn compute_stats(a: &[u8], b: &[u8]) -> ParityStats {
    assert_eq!(a.len(), b.len());
    let mut max_diff: u8 = 0;
    let mut sum_abs: u64 = 0;
    let mut sum_sq: u64 = 0;
    for (&x, &y) in a.iter().zip(b.iter()) {
        let d = x.abs_diff(y);
        if d > max_diff {
            max_diff = d;
        }
        sum_abs += d as u64;
        sum_sq += (d as u64) * (d as u64);
    }
    let n = a.len() as f64;
    let mean_abs_diff = sum_abs as f64 / n;
    let mse = sum_sq as f64 / n;
    let rmse = mse.sqrt();
    let psnr_db = if mse == 0.0 {
        f64::INFINITY
    } else {
        10.0 * ((255.0_f64 * 255.0) / mse).log10()
    };
    ParityStats {
        max_diff,
        mean_abs_diff,
        rmse,
        psnr_db,
    }
}

fn generate_test_rgb24(width: usize, height: usize) -> Vec<u8> {
    let mut buf = Vec::with_capacity(width * height * 3);
    let mut seed: u64 = 0xD1B5_4A32_D192_ED03;
    let mut next = || -> u8 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 24) as u8
    };

    for y in 0..height {
        for x in 0..width {
            let (r, g, b) = if y < height / 2 {
                // Smooth multi-channel gradients.
                let rf = (x * 255 / (width - 1)) as u8;
                let gf = (y * 255 / (height / 2 - 1)) as u8;
                let bf = (((x + y) * 255) / (width + height / 2 - 2)) as u8;
                (rf, gf, bf)
            } else {
                // Pseudo-random coverage across the full RGB cube.
                (next(), next(), next())
            };
            buf.push(r);
            buf.push(g);
            buf.push(b);
        }
    }
    buf
}

fn run_ffmpeg_lut3d(
    in_path: &Path,
    cube_path: &Path,
    out_path: &Path,
    width: usize,
    height: usize,
    interp: &str,
) -> Result<(), String> {
    let filter = format!("lut3d=file={}:interp={interp}", cube_path.display());
    let size = format!("{width}x{height}");
    let status = Command::new("ffmpeg")
        .args([
            "-y",
            "-v",
            "error",
            "-f",
            "rawvideo",
            "-pixel_format",
            "rgb24",
            "-video_size",
            &size,
            "-i",
        ])
        .arg(in_path)
        .args(["-vf", &filter, "-f", "rawvideo", "-pixel_format", "rgb24"])
        .arg(out_path)
        .status()
        .map_err(|e| format!("failed to spawn ffmpeg: {e}"))?;
    if !status.success() {
        return Err(format!("ffmpeg exited with status {status}"));
    }
    Ok(())
}

fn main() {
    let pid = std::process::id();
    let tmp_dir = PathBuf::from(format!("/tmp/lut3drs_parity_{pid}"));
    fs::create_dir_all(&tmp_dir).expect("create temp parity dir");

    let width = 256usize;
    let height = 256usize;
    let lut = Preset::TealOrange.build(33).expect("build preset LUT");
    let cube_text = write_cube_3d(&lut);
    let cube_path = tmp_dir.join("teal_orange_33.cube");
    let in_path = tmp_dir.join("input_256x256.rgb24");
    let input_rgb = generate_test_rgb24(width, height);

    fs::write(&cube_path, cube_text.as_bytes()).expect("write cube file");
    fs::write(&in_path, &input_rgb).expect("write input image");

    println!("=== FFmpeg 6.1.1 Parity (256x256 RGB24, 33x33x33 Teal & Orange .cube) ===");
    let modes = [
        ("nearest", Interpolation::Nearest),
        ("trilinear", Interpolation::Trilinear),
        ("tetrahedral", Interpolation::Tetrahedral),
    ];

    for (name, mode) in modes {
        let out_path = tmp_dir.join(format!("ffmpeg_{name}.rgb24"));
        run_ffmpeg_lut3d(&in_path, &cube_path, &out_path, width, height, name)
            .expect("ffmpeg lut3d failed");
        let ff_bytes = fs::read(&out_path).expect("read ffmpeg output");
        let mut rs_bytes = input_rgb.clone();
        apply_lut3d_rgb24(&lut, &mut rs_bytes, mode).expect("apply lut3drs");
        let stats = compute_stats(&ff_bytes, &rs_bytes);
        let psnr_str = if stats.psnr_db.is_infinite() {
            "inf".to_string()
        } else {
            format!("{:.2} dB", stats.psnr_db)
        };
        println!(
            "  {name:<12} max_diff={:<3} mean_abs={:.5} rmse={:.5} psnr={psnr_str}",
            stats.max_diff, stats.mean_abs_diff, stats.rmse
        );
    }

    // Clean up temporary directory before benchmarking.
    fs::remove_dir_all(&tmp_dir).expect("cleanup temp parity dir");
    println!("Cleaned up {}", tmp_dir.display());

    println!("\n=== Throughput Benchmark (1920x1080, 33x33x33 LUT) ===");
    let bw = 1920usize;
    let bh = 1080usize;
    let pixels = bw * bh;
    let iters = 10usize;
    let base_rgb24 = generate_test_rgb24(bw, bh);

    for (name, mode) in modes {
        let mut work = base_rgb24.clone();
        // Warmup
        apply_lut3d_rgb24(&lut, &mut work, mode).unwrap();
        let start = Instant::now();
        for _ in 0..iters {
            apply_lut3d_rgb24(&lut, &mut work, mode).unwrap();
        }
        let elapsed = start.elapsed().as_secs_f64();
        let mps = (pixels * iters) as f64 / elapsed / 1_000_000.0;
        let ms_frame = elapsed * 1000.0 / iters as f64;
        println!("  RGB24   {name:<12} {mps:7.2} MP/s ({ms_frame:.2} ms/frame)");
    }

    let base_f32: Vec<f32> = base_rgb24
        .chunks_exact(3)
        .flat_map(|c| {
            [
                c[0] as f32 / 255.0,
                c[1] as f32 / 255.0,
                c[2] as f32 / 255.0,
                1.0,
            ]
        })
        .collect();

    for (name, mode) in [
        ("trilinear", Interpolation::Trilinear),
        ("tetrahedral", Interpolation::Tetrahedral),
    ] {
        let mut work = base_f32.clone();
        apply_lut3d_rgbaf32(&lut, &mut work, mode).unwrap();
        let start = Instant::now();
        for _ in 0..iters {
            apply_lut3d_rgbaf32(&lut, &mut work, mode).unwrap();
        }
        let elapsed = start.elapsed().as_secs_f64();
        let mps = (pixels * iters) as f64 / elapsed / 1_000_000.0;
        let ms_frame = elapsed * 1000.0 / iters as f64;
        println!("  RGBAF32 {name:<12} {mps:7.2} MP/s ({ms_frame:.2} ms/frame)");
    }
}
