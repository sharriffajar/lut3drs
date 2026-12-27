use crate::error::LutError;
use crate::types::{sanitize_f32, validate_lut3d_size, ColorRgb, Lut3d};

/// Builds a 3D LUT by evaluating a pure color transform function on every lattice point.
pub fn generate_lut3d<F>(size: usize, title: &str, mut f: F) -> Result<Lut3d, LutError>
where
    F: FnMut(f32, f32, f32) -> ColorRgb,
{
    validate_lut3d_size(size)?;
    let scale = 1.0 / (size - 1) as f32;
    let mut table = Vec::with_capacity(size * size * size);
    for b in 0..size {
        let bf = b as f32 * scale;
        for g in 0..size {
            let gf = g as f32 * scale;
            for r in 0..size {
                let rf = r as f32 * scale;
                let c = f(rf, gf, bf);
                table.push(ColorRgb::new(
                    sanitize_f32(c.r).clamp(0.0, 1.0),
                    sanitize_f32(c.g).clamp(0.0, 1.0),
                    sanitize_f32(c.b).clamp(0.0, 1.0),
                ));
            }
        }
    }
    let mut lut = Lut3d::new(size, table)?;
    lut.title = Some(title.to_string());
    Ok(lut)
}

/// Built-in creative preset LUTs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    Identity,
    WarmFilm,
    CoolCinema,
    TealOrange,
    BwHighContrast,
    VintageFade,
}

impl Preset {
    /// Parses a preset by numeric ID (useful for C ABI and WASM).
    pub fn from_id(id: u32) -> Option<Self> {
        match id {
            0 => Some(Self::Identity),
            1 => Some(Self::WarmFilm),
            2 => Some(Self::CoolCinema),
            3 => Some(Self::TealOrange),
            4 => Some(Self::BwHighContrast),
            5 => Some(Self::VintageFade),
            _ => None,
        }
    }

    pub fn build(self, size: usize) -> Result<Lut3d, LutError> {
        match self {
            Preset::Identity => Lut3d::identity(size),
            Preset::WarmFilm => generate_lut3d(size, "Warm Film", |r, g, b| {
                let s = |x: f32| {
                    let c = x.clamp(0.0, 1.0);
                    c * c * (3.0 - 2.0 * c)
                };
                ColorRgb::new(
                    (r * 0.72 + s(r) * 0.28 + 0.03).clamp(0.0, 1.0).powf(0.92),
                    (g * 0.80 + s(g) * 0.20 + 0.01).clamp(0.0, 1.0).powf(0.98),
                    (b * 0.85 + s(b) * 0.15 - 0.03).clamp(0.0, 1.0).powf(1.08),
                )
            }),
            Preset::CoolCinema => generate_lut3d(size, "Cool Cinema", |r, g, b| {
                let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                let desat = |c: f32| c * 0.82 + luma * 0.18;
                let rr = desat(r) * 0.92;
                let gg = desat(g) * 0.99 + 0.01;
                let bb = (desat(b) * 1.08 + 0.04).clamp(0.0, 1.0).powf(0.94);
                ColorRgb::new(
                    rr.clamp(0.0, 1.0).powf(1.08),
                    gg.clamp(0.0, 1.0).powf(1.02),
                    bb,
                )
            }),
            Preset::TealOrange => generate_lut3d(size, "Teal & Orange", |r, g, b| {
                let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                let shadow = (1.0 - luma).clamp(0.0, 1.0);
                let hi = luma.clamp(0.0, 1.0);
                let rr = r + hi * 0.14 - shadow * 0.07;
                let gg = g + shadow * 0.05 + hi * 0.02;
                let bb = b + shadow * 0.15 - hi * 0.10;
                ColorRgb::new(
                    rr.clamp(0.0, 1.0).powf(1.04),
                    gg.clamp(0.0, 1.0).powf(1.02),
                    bb.clamp(0.0, 1.0).powf(1.02),
                )
            }),
            Preset::BwHighContrast => generate_lut3d(size, "B&W High Contrast", |r, g, b| {
                let l = (0.299 * r + 0.587 * g + 0.114 * b).clamp(0.0, 1.0);
                let c = l * l * (3.0 - 2.0 * l);
                let v = (c * 0.85 + l * 0.15).powf(1.05);
                ColorRgb::new(v, v, v)
            }),
            Preset::VintageFade => generate_lut3d(size, "Vintage Fade", |r, g, b| {
                let rr = 0.06 + r * 0.86 + 0.03 * g;
                let gg = 0.05 + g * 0.83 + 0.02 * r;
                let bb = 0.08 + b * 0.74;
                ColorRgb::new(rr, gg, bb)
            }),
        }
    }
}
