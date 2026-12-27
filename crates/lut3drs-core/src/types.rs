use crate::error::LutError;

/// Maximum allowed side length for a 3D LUT (anti-OOM guard).
/// 256^3 = 16,777,216 entries.
pub const MAX_LUT3D_SIZE: usize = 256;

/// Maximum allowed entry count for a 1D LUT (anti-OOM guard).
pub const MAX_LUT1D_SIZE: usize = 65_536;

/// Linear RGB triplet stored as single-precision floats.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ColorRgb {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

impl ColorRgb {
    #[inline]
    pub const fn new(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b }
    }

    #[inline]
    pub fn sanitize(self) -> Self {
        Self {
            r: sanitize_f32(self.r),
            g: sanitize_f32(self.g),
            b: sanitize_f32(self.b),
        }
    }

    #[inline]
    pub fn lerp(self, other: Self, t: f32) -> Self {
        Self {
            r: self.r + (other.r - self.r) * t,
            g: self.g + (other.g - self.g) * t,
            b: self.b + (other.b - self.b) * t,
        }
    }
}

/// Replaces NaN with `0.0` and clamps infinities to safe bounds.
#[inline]
pub fn sanitize_f32(v: f32) -> f32 {
    if v.is_nan() {
        0.0
    } else if v == f32::INFINITY {
        1.0
    } else if v == f32::NEG_INFINITY {
        0.0
    } else {
        v
    }
}

/// Interpolation algorithm used when sampling a 3D LUT.
/// Matches FFmpeg's `vf_lut3d.c` modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Interpolation {
    /// Nearest-neighbor lattice lookup.
    Nearest,
    /// Standard 8-corner trilinear interpolation.
    Trilinear,
    /// 6-simplex tetrahedral interpolation matching FFmpeg `vf_lut3d.c`.
    #[default]
    Tetrahedral,
}

/// A 1D color lookup table.
#[derive(Debug, Clone, PartialEq)]
pub struct Lut1d {
    pub title: Option<String>,
    pub domain_min: [f32; 3],
    pub domain_max: [f32; 3],
    pub table: Vec<ColorRgb>,
}

impl Lut1d {
    pub fn new(table: Vec<ColorRgb>) -> Result<Self, LutError> {
        let len = table.len();
        if len < 2 {
            return Err(LutError::InvalidSize {
                size: len,
                reason: "1D LUT requires at least 2 entries",
            });
        }
        if len > MAX_LUT1D_SIZE {
            return Err(LutError::SizeLimitExceeded {
                size: len,
                max: MAX_LUT1D_SIZE,
            });
        }
        Ok(Self {
            title: None,
            domain_min: [0.0, 0.0, 0.0],
            domain_max: [1.0, 1.0, 1.0],
            table,
        })
    }

    #[inline]
    pub fn size(&self) -> usize {
        self.table.len()
    }

    #[inline]
    pub fn sample(&self, color: ColorRgb, interp: Interpolation) -> ColorRgb {
        let c = color.sanitize();
        let max_idx = (self.table.len() - 1) as f32;

        let sr = normalize_channel(c.r, self.domain_min[0], self.domain_max[0]) * max_idx;
        let sg = normalize_channel(c.g, self.domain_min[1], self.domain_max[1]) * max_idx;
        let sb = normalize_channel(c.b, self.domain_min[2], self.domain_max[2]) * max_idx;

        match interp {
            Interpolation::Nearest => ColorRgb {
                r: self.table[nearest_idx(sr, self.table.len() - 1)].r,
                g: self.table[nearest_idx(sg, self.table.len() - 1)].g,
                b: self.table[nearest_idx(sb, self.table.len() - 1)].b,
            },
            Interpolation::Trilinear | Interpolation::Tetrahedral => ColorRgb {
                r: self.sample_channel_linear(sr, 0),
                g: self.sample_channel_linear(sg, 1),
                b: self.sample_channel_linear(sb, 2),
            },
        }
    }

    #[inline]
    fn sample_channel_linear(&self, pos: f32, ch: usize) -> f32 {
        let max_i = self.table.len() - 1;
        let i0 = (pos.floor() as usize).min(max_i);
        let i1 = (i0 + 1).min(max_i);
        let t = (pos - i0 as f32).clamp(0.0, 1.0);
        let (v0, v1) = match ch {
            0 => (self.table[i0].r, self.table[i1].r),
            1 => (self.table[i0].g, self.table[i1].g),
            _ => (self.table[i0].b, self.table[i1].b),
        };
        v0 + (v1 - v0) * t
    }
}

/// A 3D color lookup table stored in red-fastest order:
/// `table[r + g * size + b * size * size]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Lut3d {
    pub title: Option<String>,
    pub domain_min: [f32; 3],
    pub domain_max: [f32; 3],
    pub size: usize,
    pub table: Vec<ColorRgb>,
}

impl Lut3d {
    /// Constructs a validated 3D LUT from a red-fastest table of length `size^3`.
    pub fn new(size: usize, table: Vec<ColorRgb>) -> Result<Self, LutError> {
        validate_lut3d_size(size)?;
        let expected = size
            .checked_mul(size)
            .and_then(|v| v.checked_mul(size))
            .ok_or(LutError::SizeLimitExceeded {
                size,
                max: MAX_LUT3D_SIZE,
            })?;
        if table.len() != expected {
            return Err(LutError::EntryCountMismatch {
                expected,
                found: table.len(),
            });
        }
        Ok(Self {
            title: None,
            domain_min: [0.0, 0.0, 0.0],
            domain_max: [1.0, 1.0, 1.0],
            size,
            table,
        })
    }

    /// Creates an identity 3D LUT of the given side length.
    pub fn identity(size: usize) -> Result<Self, LutError> {
        validate_lut3d_size(size)?;
        let scale = 1.0 / (size - 1) as f32;
        let mut table = Vec::with_capacity(size * size * size);
        for b in 0..size {
            for g in 0..size {
                for r in 0..size {
                    table.push(ColorRgb::new(
                        r as f32 * scale,
                        g as f32 * scale,
                        b as f32 * scale,
                    ));
                }
            }
        }
        Ok(Self {
            title: Some("Identity".to_string()),
            domain_min: [0.0, 0.0, 0.0],
            domain_max: [1.0, 1.0, 1.0],
            size,
            table,
        })
    }

    /// Sets the domain bounds after validating finiteness and ordering.
    pub fn set_domain(&mut self, min: [f32; 3], max: [f32; 3]) -> Result<(), LutError> {
        validate_domain(min, max)?;
        self.domain_min = min;
        self.domain_max = max;
        Ok(())
    }

    #[inline]
    pub fn index(&self, r: usize, g: usize, b: usize) -> usize {
        r + g * self.size + b * self.size * self.size
    }

    #[inline]
    pub fn get(&self, r: usize, g: usize, b: usize) -> ColorRgb {
        self.table[self.index(r, g, b)]
    }

    /// Evaluates the 3D LUT at `color` using the specified interpolation mode.
    #[inline]
    pub fn sample(&self, color: ColorRgb, interp: Interpolation) -> ColorRgb {
        let size = self.size;
        let max_i = size - 1;
        let max_f = max_i as f32;

        let r = sanitize_f32(color.r);
        let g = sanitize_f32(color.g);
        let b = sanitize_f32(color.b);

        let sr = normalize_channel(r, self.domain_min[0], self.domain_max[0]) * max_f;
        let sg = normalize_channel(g, self.domain_min[1], self.domain_max[1]) * max_f;
        let sb = normalize_channel(b, self.domain_min[2], self.domain_max[2]) * max_f;

        match interp {
            Interpolation::Nearest => {
                let ri = nearest_idx(sr, max_i);
                let gi = nearest_idx(sg, max_i);
                let bi = nearest_idx(sb, max_i);
                self.table[ri + gi * size + bi * size * size]
            }
            Interpolation::Trilinear => {
                let r0 = (sr.floor() as usize).min(max_i);
                let g0 = (sg.floor() as usize).min(max_i);
                let b0 = (sb.floor() as usize).min(max_i);
                let r1 = (r0 + 1).min(max_i);
                let g1 = (g0 + 1).min(max_i);
                let b1 = (b0 + 1).min(max_i);

                let dr = sr - r0 as f32;
                let dg = sg - g0 as f32;
                let db = sb - b0 as f32;

                let s2 = size * size;
                let c000 = self.table[r0 + g0 * size + b0 * s2];
                let c100 = self.table[r1 + g0 * size + b0 * s2];
                let c010 = self.table[r0 + g1 * size + b0 * s2];
                let c110 = self.table[r1 + g1 * size + b0 * s2];
                let c001 = self.table[r0 + g0 * size + b1 * s2];
                let c101 = self.table[r1 + g0 * size + b1 * s2];
                let c011 = self.table[r0 + g1 * size + b1 * s2];
                let c111 = self.table[r1 + g1 * size + b1 * s2];

                let c00 = c000.lerp(c100, dr);
                let c10 = c010.lerp(c110, dr);
                let c01 = c001.lerp(c101, dr);
                let c11 = c011.lerp(c111, dr);

                let c0 = c00.lerp(c10, dg);
                let c1 = c01.lerp(c11, dg);

                c0.lerp(c1, db)
            }
            Interpolation::Tetrahedral => {
                let r0 = (sr.floor() as usize).min(max_i);
                let g0 = (sg.floor() as usize).min(max_i);
                let b0 = (sb.floor() as usize).min(max_i);
                let r1 = (r0 + 1).min(max_i);
                let g1 = (g0 + 1).min(max_i);
                let b1 = (b0 + 1).min(max_i);

                let d_r = sr - r0 as f32;
                let d_g = sg - g0 as f32;
                let d_b = sb - b0 as f32;

                let s2 = size * size;
                let c000 = self.table[r0 + g0 * size + b0 * s2];
                let c111 = self.table[r1 + g1 * size + b1 * s2];

                // 6-simplex decomposition matching FFmpeg vf_lut3d.c.
                if d_r > d_g {
                    if d_g > d_b {
                        let c100 = self.table[r1 + g0 * size + b0 * s2];
                        let c110 = self.table[r1 + g1 * size + b0 * s2];
                        tetra_blend(c000, c100, c110, c111, d_r, d_g, d_b)
                    } else if d_r > d_b {
                        let c100 = self.table[r1 + g0 * size + b0 * s2];
                        let c101 = self.table[r1 + g0 * size + b1 * s2];
                        tetra_blend(c000, c100, c101, c111, d_r, d_b, d_g)
                    } else {
                        let c001 = self.table[r0 + g0 * size + b1 * s2];
                        let c101 = self.table[r1 + g0 * size + b1 * s2];
                        tetra_blend(c000, c001, c101, c111, d_b, d_r, d_g)
                    }
                } else if d_b > d_g {
                    let c001 = self.table[r0 + g0 * size + b1 * s2];
                    let c011 = self.table[r0 + g1 * size + b1 * s2];
                    tetra_blend(c000, c001, c011, c111, d_b, d_g, d_r)
                } else if d_b > d_r {
                    let c010 = self.table[r0 + g1 * size + b0 * s2];
                    let c011 = self.table[r0 + g1 * size + b1 * s2];
                    tetra_blend(c000, c010, c011, c111, d_g, d_b, d_r)
                } else {
                    let c010 = self.table[r0 + g1 * size + b0 * s2];
                    let c110 = self.table[r1 + g1 * size + b0 * s2];
                    tetra_blend(c000, c010, c110, c111, d_g, d_r, d_b)
                }
            }
        }
    }
}

#[inline]
fn tetra_blend(
    c0: ColorRgb,
    c1: ColorRgb,
    c2: ColorRgb,
    c3: ColorRgb,
    w1: f32,
    w2: f32,
    w3: f32,
) -> ColorRgb {
    let k0 = 1.0 - w1;
    let k1 = w1 - w2;
    let k2 = w2 - w3;
    let k3 = w3;
    ColorRgb {
        r: k0 * c0.r + k1 * c1.r + k2 * c2.r + k3 * c3.r,
        g: k0 * c0.g + k1 * c1.g + k2 * c2.g + k3 * c3.g,
        b: k0 * c0.b + k1 * c1.b + k2 * c2.b + k3 * c3.b,
    }
}

#[inline]
fn normalize_channel(value: f32, min: f32, max: f32) -> f32 {
    let span = max - min;
    if span <= 0.0 || !span.is_finite() {
        return 0.0;
    }
    ((value - min) / span).clamp(0.0, 1.0)
}

#[inline]
fn nearest_idx(pos: f32, max_i: usize) -> usize {
    let idx = (pos + 0.5).floor();
    if idx <= 0.0 {
        0
    } else if idx >= max_i as f32 {
        max_i
    } else {
        idx as usize
    }
}

/// Validates that a 3D LUT side length is within `[2, MAX_LUT3D_SIZE]`.
pub fn validate_lut3d_size(size: usize) -> Result<(), LutError> {
    if size < 2 {
        return Err(LutError::InvalidSize {
            size,
            reason: "3D LUT size must be at least 2",
        });
    }
    if size > MAX_LUT3D_SIZE {
        return Err(LutError::SizeLimitExceeded {
            size,
            max: MAX_LUT3D_SIZE,
        });
    }
    Ok(())
}

/// Validates that a 1D LUT length is within `[2, MAX_LUT1D_SIZE]`.
pub fn validate_lut1d_size(size: usize) -> Result<(), LutError> {
    if size < 2 {
        return Err(LutError::InvalidSize {
            size,
            reason: "1D LUT size must be at least 2",
        });
    }
    if size > MAX_LUT1D_SIZE {
        return Err(LutError::SizeLimitExceeded {
            size,
            max: MAX_LUT1D_SIZE,
        });
    }
    Ok(())
}

/// Validates that domain bounds are finite and strictly ascending per channel.
pub fn validate_domain(min: [f32; 3], max: [f32; 3]) -> Result<(), LutError> {
    for i in 0..3 {
        if !min[i].is_finite() || !max[i].is_finite() {
            return Err(LutError::InvalidDomain("domain bounds must be finite"));
        }
        if max[i] <= min[i] {
            return Err(LutError::InvalidDomain(
                "DOMAIN_MAX must be strictly greater than DOMAIN_MIN",
            ));
        }
    }
    Ok(())
}

/// Unified parsed LUT representation.
#[derive(Debug, Clone, PartialEq)]
pub enum LutData {
    Lut1d(Lut1d),
    Lut3d(Lut3d),
}
