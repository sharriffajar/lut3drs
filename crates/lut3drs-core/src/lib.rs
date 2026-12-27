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
    fn cube_crlf_whitespace_and_non_unit_domain() {
        let input = "  # leading comment\r\n\
            \tTITLE   \"CRLF Domain\"  \r\n\
            DOMAIN_MIN   -0.5   0.25   0.1  # min\r\n\
            DOMAIN_MAX    1.5   0.75   0.9\t# max\r\n\
            \r\n\
            LUT_3D_SIZE   2\r\n\
            0.0\t0.0\t0.0\r\n\
            1.0  0.0  0.0\r\n\
            0.0  1.0  0.0\r\n\
            1.0  1.0  0.0\r\n\
            0.0  0.0  1.0\r\n\
            1.0  0.0  1.0\r\n\
            0.0  1.0  1.0\r\n\
            1.0  1.0  1.0\r\n";
        let lut = parse_cube_3d(input).unwrap();
        assert_eq!(lut.title.as_deref(), Some("CRLF Domain"));
        assert_eq!(lut.domain_min, [-0.5, 0.25, 0.1]);
        assert_eq!(lut.domain_max, [1.5, 0.75, 0.9]);
        // Midpoint of [-0.5..1.5], [0.25..0.75], [0.1..0.9] is (0.5, 0.5, 0.5).
        let mid = lut.sample(ColorRgb::new(0.5, 0.5, 0.5), Interpolation::Tetrahedral);
        assert!((mid.r - 0.5).abs() < 1e-5);
        assert!((mid.g - 0.5).abs() < 1e-5);
        assert!((mid.b - 0.5).abs() < 1e-5);

        let mut buf = vec![0.5f32, 0.5, 0.5, 1.0];
        apply_lut3d_rgbaf32(&lut, &mut buf, Interpolation::Trilinear).unwrap();
        assert!((buf[0] - 0.5).abs() < 1e-5);
        assert!((buf[1] - 0.5).abs() < 1e-5);
        assert!((buf[2] - 0.5).abs() < 1e-5);
        assert_eq!(buf[3], 1.0);
    }

    #[test]
    fn cube_1d_apply_rgb24() {
        let table = (0..17)
            .map(|i| {
                let v = i as f32 / 16.0;
                ColorRgb::new(v, 1.0 - v, v)
            })
            .collect();
        let lut = Lut1d::new(table).unwrap();
        let mut rgb = vec![0u8, 0, 255, 255, 255, 0];
        apply_lut1d_rgb24(&lut, &mut rgb, Interpolation::Trilinear).unwrap();
        assert_eq!(rgb, vec![0, 255, 255, 255, 0, 0]);
        assert!(apply_lut1d_rgb24(&lut, &mut [0u8, 1], Interpolation::Nearest).is_err());
    }

    #[test]
    fn threedl_roundtrip_10_12_16_bit() {
        let lut = Preset::TealOrange.build(5).unwrap();
        for (bits, tol) in [(10u32, 0.002f32), (12u32, 0.001f32), (16u32, 0.0001f32)] {
            let text = write_3dl(&lut, bits).unwrap();
            let parsed = parse_3dl(&text).unwrap();
            assert_eq!(parsed.size, 5);
            for (a, b) in lut.table.iter().zip(parsed.table.iter()) {
                assert!((a.r - b.r).abs() < tol, "bits={bits} r: {} vs {}", a.r, b.r);
                assert!((a.g - b.g).abs() < tol, "bits={bits} g: {} vs {}", a.g, b.g);
                assert!((a.b - b.b).abs() < tol, "bits={bits} b: {} vs {}", a.b, b.b);
            }
        }
        assert!(matches!(
            write_3dl(&lut, 8),
            Err(LutError::UnsupportedBitDepth(8))
        ));
    }

    #[test]
    fn haldclut_level_4_and_8_roundtrip() {
        for (level, expected_dim, expected_cube) in [(4usize, 64usize, 16usize), (8, 512, 64)] {
            let (dim, img) = generate_identity_haldclut_rgb24(level).unwrap();
            assert_eq!(dim, expected_dim);
            assert_eq!(img.len(), expected_dim * expected_dim * 3);
            let lut = haldclut_rgb24_to_lut3d(level, &img).unwrap();
            assert_eq!(lut.size, expected_cube);
            let (dim2, img2) = lut3d_to_haldclut_rgb24(&lut, level).unwrap();
            assert_eq!(dim2, dim);
            assert_eq!(img2, img);
        }
    }

    #[test]
    fn rejects_oom_and_malformed_inputs() {
        assert!(matches!(
            parse_cube("LUT_3D_SIZE 0\n"),
            Err(LutError::InvalidSize { size: 0, .. })
        ));
        assert!(matches!(
            parse_cube("LUT_3D_SIZE 1\n"),
            Err(LutError::InvalidSize { size: 1, .. })
        ));
        assert!(matches!(
            parse_cube("LUT_3D_SIZE 257\n"),
            Err(LutError::SizeLimitExceeded {
                size: 257,
                max: 256
            })
        ));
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
        assert!(matches!(
            parse_cube("DOMAIN_MIN 0.5 0.5 0.5\nDOMAIN_MAX 0.5 0.5 0.5\nLUT_3D_SIZE 2\n0 0 0\n1 0 0\n0 1 0\n1 1 0\n0 0 1\n1 0 1\n0 1 1\n1 1 1\n"),
            Err(LutError::InvalidDomain(_))
        ));
        // Even if domain is mutated to degenerate values directly, apply must not divide by zero or NaN.
        let mut degenerate = Lut3d::identity(2).unwrap();
        assert!(degenerate
            .set_domain([0.5, 0.5, 0.5], [0.5, 0.5, 0.5])
            .is_err());
        degenerate.domain_min = [0.5, 0.5, 0.5];
        degenerate.domain_max = [0.5, 0.5, 0.5];
        let mut px_rgb24 = vec![128u8, 64, 200];
        apply_lut3d_rgb24(&degenerate, &mut px_rgb24, Interpolation::Tetrahedral).unwrap();
        assert_eq!(px_rgb24, vec![0, 0, 0]);
        let mut px_f32 = vec![0.5f32, f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
        apply_lut3d_rgbaf32(&degenerate, &mut px_f32, Interpolation::Trilinear).unwrap();
        assert!(px_f32.iter().all(|v| v.is_finite()));

        assert!(parse_cube("LUT_3D_SIZE 2\nNaN 0 0\n").is_err());
        assert!(parse_cube("LUT_3D_SIZE 2\ninf 0 0\n").is_err());
        assert!(parse_cube("LUT_3D_SIZE 2\n-inf 0 0\n").is_err());
        assert!(parse_cube("").is_err());
        assert!(parse_3dl("").is_err());
        assert!(parse_3dl("0 1023\n0 0 0\n").is_err());

        let id2 = Lut3d::identity(2).unwrap();
        assert!(apply_lut3d_rgb24(&id2, &mut [0u8, 1], Interpolation::Nearest).is_err());
        assert!(apply_lut3d_rgba8(&id2, &mut [0u8, 1, 2], Interpolation::Trilinear).is_err());
        assert!(
            apply_lut3d_rgba8_blend(&id2, &mut [0u8, 1, 2], Interpolation::Tetrahedral, 0.5)
                .is_err()
        );
        assert!(apply_lut3d_rgb48(&id2, &mut [0u16, 1], Interpolation::Nearest).is_err());
        assert!(
            apply_lut3d_rgbaf32(&id2, &mut [0.0f32, 0.5, 1.0], Interpolation::Nearest).is_err()
        );
    }

    #[test]
    fn fuzz_parsers_and_buffers_40000_iterations() {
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
            "LUT_1D_INPUT_RANGE ",
            "NaN",
            "inf",
            "-inf",
            "0.0",
            "0.5",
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
            "0",
            "1",
            "2",
            "3",
            "256",
            "257",
            "65535",
            "4096",
        ];

        let id = Lut3d::identity(4).unwrap();
        let modes = [
            Interpolation::Nearest,
            Interpolation::Trilinear,
            Interpolation::Tetrahedral,
        ];

        for i in 0..40_000usize {
            match i % 4 {
                0 | 2 => {
                    let mut s = String::new();
                    let pieces = (next() as usize % 20) + 1;
                    for _ in 0..pieces {
                        let tok = alphabet[next() as usize % alphabet.len()];
                        s.push_str(tok);
                    }
                    let _ = parse_cube(&s);
                }
                1 => {
                    let mut s = String::new();
                    let pieces = (next() as usize % 20) + 1;
                    for _ in 0..pieces {
                        let tok = alphabet[next() as usize % alphabet.len()];
                        s.push_str(tok);
                    }
                    let _ = parse_3dl(&s);
                }
                _ => {
                    let len = (next() as usize) % 24;
                    let mode = modes[(next() as usize) % modes.len()];
                    let mut buf: Vec<u8> = (0..len).map(|_| next() as u8).collect();
                    let _ = apply_lut3d_rgb24(&id, &mut buf, mode);
                    let _ = apply_lut3d_rgba8(&id, &mut buf, mode);
                    let _ = apply_lut3d_rgba8_blend(&id, &mut buf, mode, (next() as i8) as f32);
                    let mut fbuf: Vec<f32> = (0..len)
                        .map(|_| match next() % 6 {
                            0 => f32::NAN,
                            1 => f32::INFINITY,
                            2 => f32::NEG_INFINITY,
                            _ => ((next() % 1000) as f32 / 500.0) - 0.5,
                        })
                        .collect();
                    let _ = apply_lut3d_rgbaf32(&id, &mut fbuf, mode);
                }
            }
        }
    }
}
