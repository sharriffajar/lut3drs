#![forbid(unsafe_code)]

pub mod apply;
pub mod cube;
pub mod error;
pub mod haldclut;
pub mod presets;
pub mod threedl;
pub mod types;

pub use apply::{
    apply_lut1d_rgb24, apply_lut3d_rgb24, apply_lut3d_rgb48, apply_lut3d_rgba8,
    apply_lut3d_rgba8_blend, apply_lut3d_rgbaf32,
};
pub use cube::{parse_cube, parse_cube_3d, write_cube_1d, write_cube_3d};
pub use error::LutError;
pub use haldclut::{
    generate_identity_haldclut_rgb24, haldclut_dimensions, haldclut_rgb24_to_lut3d,
    lut3d_to_haldclut_rgb24,
};
pub use presets::{generate_lut3d, Preset};
pub use threedl::{parse_3dl, write_3dl};
pub use types::{
    sanitize_f32, validate_domain, validate_lut1d_size, validate_lut3d_size, ColorRgb,
    Interpolation, Lut1d, Lut3d, LutData, MAX_LUT1D_SIZE, MAX_LUT3D_SIZE,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cube_3d_roundtrip_and_identity() {
        let id = Lut3d::identity(5).unwrap();
        let text = write_cube_3d(&id);
        let parsed = parse_cube_3d(&text).unwrap();
        assert_eq!(parsed.size, 5);
        assert_eq!(parsed.title.as_deref(), Some("Identity"));
        for (a, b) in id.table.iter().zip(parsed.table.iter()) {
            assert!((a.r - b.r).abs() < 1e-5);
            assert!((a.g - b.g).abs() < 1e-5);
            assert!((a.b - b.b).abs() < 1e-5);
        }

        let probe = ColorRgb::new(0.23, 0.57, 0.89);
        for mode in [
            Interpolation::Nearest,
            Interpolation::Trilinear,
            Interpolation::Tetrahedral,
        ] {
            let out = parsed.sample(probe, mode);
            let tol = if mode == Interpolation::Nearest {
                0.15
            } else {
                1e-4
            };
            assert!((out.r - probe.r).abs() < tol);
            assert!((out.g - probe.g).abs() < tol);
            assert!((out.b - probe.b).abs() < tol);
        }
    }

    #[test]
    fn cube_1d_roundtrip() {
        let table = (0..16)
            .map(|i| {
                let v = i as f32 / 15.0;
                ColorRgb::new(v, v * v, v.sqrt())
            })
            .collect();
        let mut lut = Lut1d::new(table).unwrap();
        lut.title = Some("Gamma Test".to_string());
        let text = write_cube_1d(&lut);
        let parsed = match parse_cube(&text).unwrap() {
            LutData::Lut1d(l) => l,
            LutData::Lut3d(_) => panic!("expected 1D LUT"),
        };
        assert_eq!(parsed.size(), 16);
        assert_eq!(parsed.title.as_deref(), Some("Gamma Test"));
        let sample = parsed.sample(ColorRgb::new(0.5, 0.5, 0.5), Interpolation::Trilinear);
        assert!((sample.r - 0.5).abs() < 0.01);
        assert!(sample.g < sample.r);
        assert!(sample.b > sample.r);
    }

    #[test]
    fn cube_domain_min_max_and_comments() {
        let input = r#"
# Leading comment
TITLE "Domain Test"
DOMAIN_MIN 0.1 0.2 0.3
DOMAIN_MAX 0.9 0.8 0.7
LUT_3D_SIZE 2 # inline comment
0 0 0
1 0 0
0 1 0
1 1 0
0 0 1
1 0 1
0 1 1
1 1 1
"#;
        let lut = parse_cube_3d(input).unwrap();
        assert_eq!(lut.domain_min, [0.1, 0.2, 0.3]);
        assert_eq!(lut.domain_max, [0.9, 0.8, 0.7]);
        let below = lut.sample(ColorRgb::new(0.0, 0.0, 0.0), Interpolation::Trilinear);
        assert_eq!(below, ColorRgb::new(0.0, 0.0, 0.0));
        let above = lut.sample(ColorRgb::new(1.0, 1.0, 1.0), Interpolation::Trilinear);
        assert_eq!(above, ColorRgb::new(1.0, 1.0, 1.0));
        let mid = lut.sample(ColorRgb::new(0.5, 0.5, 0.5), Interpolation::Trilinear);
        assert!((mid.r - 0.5).abs() < 1e-5);
        assert!((mid.g - 0.5).abs() < 1e-5);
        assert!((mid.b - 0.5).abs() < 1e-5);
    }

    #[test]
    fn threedl_roundtrip() {
        let lut = Preset::TealOrange.build(5).unwrap();
        let text = write_3dl(&lut, 12).unwrap();
        let parsed = parse_3dl(&text).unwrap();
        assert_eq!(parsed.size, 5);
        for (a, b) in lut.table.iter().zip(parsed.table.iter()) {
            assert!((a.r - b.r).abs() < 0.002);
            assert!((a.g - b.g).abs() < 0.002);
            assert!((a.b - b.b).abs() < 0.002);
        }
    }

    #[test]
    fn haldclut_level_4_roundtrip() {
        let (dim, img) = generate_identity_haldclut_rgb24(4).unwrap();
        assert_eq!(dim, 64);
        assert_eq!(img.len(), 64 * 64 * 3);
        let lut = haldclut_rgb24_to_lut3d(4, &img).unwrap();
        assert_eq!(lut.size, 16);
        let (dim2, img2) = lut3d_to_haldclut_rgb24(&lut, 4).unwrap();
        assert_eq!(dim2, dim);
        assert_eq!(img2, img);
    }

    #[test]
    fn apply_all_pixel_formats_and_sanitize() {
        let lut = Lut3d::identity(17).unwrap();

        let mut rgb24 = vec![0u8, 128, 255, 42, 100, 200];
        let orig24 = rgb24.clone();
        apply_lut3d_rgb24(&lut, &mut rgb24, Interpolation::Tetrahedral).unwrap();
        assert_eq!(rgb24, orig24);

        let mut rgba8 = vec![10u8, 90, 220, 77];
        apply_lut3d_rgba8(&lut, &mut rgba8, Interpolation::Trilinear).unwrap();
        assert_eq!(rgba8, vec![10, 90, 220, 77]);

        let mut rgb48 = vec![0u16, 32768, 65535];
        apply_lut3d_rgb48(&lut, &mut rgb48, Interpolation::Tetrahedral).unwrap();
        assert_eq!(rgb48, vec![0, 32768, 65535]);

        let mut rgbaf32 = vec![f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.5];
        apply_lut3d_rgbaf32(&lut, &mut rgbaf32, Interpolation::Tetrahedral).unwrap();
        assert_eq!(rgbaf32, vec![0.0, 1.0, 0.0, 0.5]);
    }

    #[test]
    fn rejects_oom_and_malformed_inputs() {
        assert!(matches!(
            parse_cube("LUT_3D_SIZE 512\n"),
            Err(LutError::SizeLimitExceeded {
                size: 512,
                max: 256
            })
        ));
        assert!(matches!(
            parse_cube("LUT_3D_SIZE 256\n0 0 0\n"),
            Err(LutError::EntryCountMismatch { .. })
        ));
        assert!(parse_cube("LUT_3D_SIZE 2\nNaN 0 0\n").is_err());
        assert!(parse_cube("LUT_3D_SIZE 2\ninf 0 0\n").is_err());
        assert!(parse_cube("LUT_3D_SIZE 1\n").is_err());
        assert!(parse_cube("").is_err());
        assert!(parse_3dl("").is_err());
        assert!(parse_3dl("0 1023\n0 0 0\n").is_err());
        assert!(apply_lut3d_rgb24(
            &Lut3d::identity(2).unwrap(),
            &mut [0u8, 1],
            Interpolation::Nearest
        )
        .is_err());
    }

    #[test]
    fn fuzz_parsers_25000_iterations() {
        // Deterministic xorshift64 PRNG so CI is 100% reproducible.
        let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next = || -> u64 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };

        let alphabet = [
            "LUT_3D_SIZE ",
            "LUT_1D_SIZE ",
            "DOMAIN_MIN ",
            "DOMAIN_MAX ",
            "TITLE \"x\"",
            "LUT_3D_INPUT_RANGE ",
            "NaN",
            "inf",
            "-inf",
            "0.0",
            "1.0",
            "999999",
            "-1",
            "#",
            " ",
            "\t",
            "\n",
            "\r\n",
            "abc",
            "0 512 1023\n",
            "2",
            "3",
            "256",
            "257",
            "65535",
            "4096",
        ];

        for i in 0..25_000usize {
            let mut s = String::new();
            let pieces = (next() as usize % 18) + 1;
            for _ in 0..pieces {
                let tok = alphabet[next() as usize % alphabet.len()];
                s.push_str(tok);
            }
            if i % 2 == 0 {
                let _ = parse_cube(&s);
            } else {
                let _ = parse_3dl(&s);
            }
        }
    }
}
