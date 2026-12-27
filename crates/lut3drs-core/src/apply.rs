use crate::error::LutError;
use crate::types::{sanitize_f32, ColorRgb, Interpolation, Lut1d, Lut3d};

/// Precomputed per-channel lookup table for 8-bit inputs (`0..=255`).
struct U8ChannelLut {
    i0: [usize; 256],
    i1: [usize; 256],
    frac: [f32; 256],
    nearest: [usize; 256],
}

impl U8ChannelLut {
    #[inline]
    fn build(size: usize, stride: usize, domain_min: f32, domain_max: f32) -> Self {
        let max_i = size - 1;
        let max_f = max_i as f32;
        let span = domain_max - domain_min;
        let valid_span = span > 0.0 && span.is_finite();
        let inv_span = if valid_span { max_f / span } else { 0.0 };

        let mut i0 = [0usize; 256];
        let mut i1 = [0usize; 256];
        let mut frac = [0.0f32; 256];
        let mut nearest = [0usize; 256];

        for v in 0..256usize {
            let f = v as f32 / 255.0;
            let pos = if valid_span {
                ((f - domain_min) * inv_span).clamp(0.0, max_f)
            } else {
                0.0
            };
            let lo = (pos.floor() as usize).min(max_i);
            let hi = (lo + 1).min(max_i);
            i0[v] = lo * stride;
            i1[v] = hi * stride;
            frac[v] = pos - lo as f32;

            let n = (pos + 0.5).floor();
            let ni = if n <= 0.0 {
                0
            } else if n >= max_f {
                max_i
            } else {
                n as usize
            };
            nearest[v] = ni * stride;
        }

        Self {
            i0,
            i1,
            frac,
            nearest,
        }
    }
}

/// Precomputed domain transform constants for floating-point sampling.
struct FastDomain {
    min: [f32; 3],
    scale: [f32; 3],
    max_i: usize,
    max_f: f32,
    size: usize,
    plane: usize,
}

impl FastDomain {
    #[inline]
    fn from_lut(lut: &Lut3d) -> Self {
        let size = lut.size;
        let max_i = size - 1;
        let max_f = max_i as f32;
        let mut scale = [0.0f32; 3];
        for ch in 0..3 {
            let span = lut.domain_max[ch] - lut.domain_min[ch];
            if span > 0.0 && span.is_finite() {
                scale[ch] = max_f / span;
            }
        }
        Self {
            min: lut.domain_min,
            scale,
            max_i,
            max_f,
            size,
            plane: size * size,
        }
    }

    #[inline(always)]
    fn coords(&self, r: f32, g: f32, b: f32) -> (f32, f32, f32) {
        let sr = ((sanitize_f32(r) - self.min[0]) * self.scale[0]).clamp(0.0, self.max_f);
        let sg = ((sanitize_f32(g) - self.min[1]) * self.scale[1]).clamp(0.0, self.max_f);
        let sb = ((sanitize_f32(b) - self.min[2]) * self.scale[2]).clamp(0.0, self.max_f);
        (sr, sg, sb)
    }
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn sample_trilinear_indexed(
    table: &[ColorRgb],
    r0: usize,
    r1: usize,
    g0: usize,
    g1: usize,
    b0: usize,
    b1: usize,
    dr: f32,
    dg: f32,
    db: f32,
) -> ColorRgb {
    let c000 = table[r0 + g0 + b0];
    let c100 = table[r1 + g0 + b0];
    let c010 = table[r0 + g1 + b0];
    let c110 = table[r1 + g1 + b0];
    let c001 = table[r0 + g0 + b1];
    let c101 = table[r1 + g0 + b1];
    let c011 = table[r0 + g1 + b1];
    let c111 = table[r1 + g1 + b1];

    let c00 = c000.lerp(c100, dr);
    let c10 = c010.lerp(c110, dr);
    let c01 = c001.lerp(c101, dr);
    let c11 = c011.lerp(c111, dr);

    let c0 = c00.lerp(c10, dg);
    let c1 = c01.lerp(c11, dg);

    c0.lerp(c1, db)
}

#[inline(always)]
fn tetra_blend_fast(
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

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn sample_tetrahedral_indexed(
    table: &[ColorRgb],
    r0: usize,
    r1: usize,
    g0: usize,
    g1: usize,
    b0: usize,
    b1: usize,
    d_r: f32,
    d_g: f32,
    d_b: f32,
) -> ColorRgb {
    let c000 = table[r0 + g0 + b0];
    let c111 = table[r1 + g1 + b1];

    // 6-simplex decomposition matching FFmpeg vf_lut3d.c.
    if d_r > d_g {
        if d_g > d_b {
            let c100 = table[r1 + g0 + b0];
            let c110 = table[r1 + g1 + b0];
            tetra_blend_fast(c000, c100, c110, c111, d_r, d_g, d_b)
        } else if d_r > d_b {
            let c100 = table[r1 + g0 + b0];
            let c101 = table[r1 + g0 + b1];
            tetra_blend_fast(c000, c100, c101, c111, d_r, d_b, d_g)
        } else {
            let c001 = table[r0 + g0 + b1];
            let c101 = table[r1 + g0 + b1];
            tetra_blend_fast(c000, c001, c101, c111, d_b, d_r, d_g)
        }
    } else if d_b > d_g {
        let c001 = table[r0 + g0 + b1];
        let c011 = table[r0 + g1 + b1];
        tetra_blend_fast(c000, c001, c011, c111, d_b, d_g, d_r)
    } else if d_b > d_r {
        let c010 = table[r0 + g1 + b0];
        let c011 = table[r0 + g1 + b1];
        tetra_blend_fast(c000, c010, c011, c111, d_g, d_b, d_r)
    } else {
        let c010 = table[r0 + g1 + b0];
        let c110 = table[r1 + g1 + b0];
        tetra_blend_fast(c000, c010, c110, c111, d_g, d_r, d_b)
    }
}

/// Applies a 3D LUT in-place to a packed `RGB24` buffer (`3 * pixel_count` bytes).
pub fn apply_lut3d_rgb24(
    lut: &Lut3d,
    buf: &mut [u8],
    interp: Interpolation,
) -> Result<(), LutError> {
    if !buf.len().is_multiple_of(3) {
        return Err(LutError::BufferSizeMismatch {
            expected: buf.len() + (3 - buf.len() % 3),
            actual: buf.len(),
        });
    }
    let size = lut.size;
    let plane = size * size;
    let table = &lut.table;
    let rl = U8ChannelLut::build(size, 1, lut.domain_min[0], lut.domain_max[0]);
    let gl = U8ChannelLut::build(size, size, lut.domain_min[1], lut.domain_max[1]);
    let bl = U8ChannelLut::build(size, plane, lut.domain_min[2], lut.domain_max[2]);

    match interp {
        Interpolation::Nearest => {
            for px in buf.chunks_exact_mut(3) {
                let out = table[rl.nearest[px[0] as usize]
                    + gl.nearest[px[1] as usize]
                    + bl.nearest[px[2] as usize]];
                px[0] = to_u8(out.r);
                px[1] = to_u8(out.g);
                px[2] = to_u8(out.b);
            }
        }
        Interpolation::Trilinear => {
            for px in buf.chunks_exact_mut(3) {
                let ri = px[0] as usize;
                let gi = px[1] as usize;
                let bi = px[2] as usize;
                let out = sample_trilinear_indexed(
                    table,
                    rl.i0[ri],
                    rl.i1[ri],
                    gl.i0[gi],
                    gl.i1[gi],
                    bl.i0[bi],
                    bl.i1[bi],
                    rl.frac[ri],
                    gl.frac[gi],
                    bl.frac[bi],
                );
                px[0] = to_u8(out.r);
                px[1] = to_u8(out.g);
                px[2] = to_u8(out.b);
            }
        }
        Interpolation::Tetrahedral => {
            for px in buf.chunks_exact_mut(3) {
                let ri = px[0] as usize;
                let gi = px[1] as usize;
                let bi = px[2] as usize;
                let out = sample_tetrahedral_indexed(
                    table,
                    rl.i0[ri],
                    rl.i1[ri],
                    gl.i0[gi],
                    gl.i1[gi],
                    bl.i0[bi],
                    bl.i1[bi],
                    rl.frac[ri],
                    gl.frac[gi],
                    bl.frac[bi],
                );
                px[0] = to_u8(out.r);
                px[1] = to_u8(out.g);
                px[2] = to_u8(out.b);
            }
        }
    }
    Ok(())
}

/// Applies a 3D LUT in-place to a packed `RGBA8` buffer (`4 * pixel_count` bytes).
/// Alpha is preserved unchanged.
pub fn apply_lut3d_rgba8(
    lut: &Lut3d,
    buf: &mut [u8],
    interp: Interpolation,
) -> Result<(), LutError> {
    if !buf.len().is_multiple_of(4) {
        return Err(LutError::BufferSizeMismatch {
            expected: buf.len() + (4 - buf.len() % 4),
            actual: buf.len(),
        });
    }
    let size = lut.size;
    let plane = size * size;
    let table = &lut.table;
    let rl = U8ChannelLut::build(size, 1, lut.domain_min[0], lut.domain_max[0]);
    let gl = U8ChannelLut::build(size, size, lut.domain_min[1], lut.domain_max[1]);
    let bl = U8ChannelLut::build(size, plane, lut.domain_min[2], lut.domain_max[2]);

    match interp {
        Interpolation::Nearest => {
            for px in buf.chunks_exact_mut(4) {
                let out = table[rl.nearest[px[0] as usize]
                    + gl.nearest[px[1] as usize]
                    + bl.nearest[px[2] as usize]];
                px[0] = to_u8(out.r);
                px[1] = to_u8(out.g);
                px[2] = to_u8(out.b);
            }
        }
        Interpolation::Trilinear => {
            for px in buf.chunks_exact_mut(4) {
                let ri = px[0] as usize;
                let gi = px[1] as usize;
                let bi = px[2] as usize;
                let out = sample_trilinear_indexed(
                    table,
                    rl.i0[ri],
                    rl.i1[ri],
                    gl.i0[gi],
                    gl.i1[gi],
                    bl.i0[bi],
                    bl.i1[bi],
                    rl.frac[ri],
                    gl.frac[gi],
                    bl.frac[bi],
                );
                px[0] = to_u8(out.r);
                px[1] = to_u8(out.g);
                px[2] = to_u8(out.b);
            }
        }
        Interpolation::Tetrahedral => {
            for px in buf.chunks_exact_mut(4) {
                let ri = px[0] as usize;
                let gi = px[1] as usize;
                let bi = px[2] as usize;
                let out = sample_tetrahedral_indexed(
                    table,
                    rl.i0[ri],
                    rl.i1[ri],
                    gl.i0[gi],
                    gl.i1[gi],
                    bl.i0[bi],
                    bl.i1[bi],
                    rl.frac[ri],
                    gl.frac[gi],
                    bl.frac[bi],
                );
                px[0] = to_u8(out.r);
                px[1] = to_u8(out.g);
                px[2] = to_u8(out.b);
            }
        }
    }
    Ok(())
}

/// Applies a 3D LUT in-place to a packed `RGBA8` buffer with blend `intensity` in `[0.0, 1.0]`.
pub fn apply_lut3d_rgba8_blend(
    lut: &Lut3d,
    buf: &mut [u8],
    interp: Interpolation,
    intensity: f32,
) -> Result<(), LutError> {
    if !buf.len().is_multiple_of(4) {
        return Err(LutError::BufferSizeMismatch {
            expected: buf.len() + (4 - buf.len() % 4),
            actual: buf.len(),
        });
    }
    let k = sanitize_f32(intensity).clamp(0.0, 1.0);
    if k <= 0.0 {
        return Ok(());
    }
    if k >= 1.0 {
        return apply_lut3d_rgba8(lut, buf, interp);
    }
    let size = lut.size;
    let plane = size * size;
    let table = &lut.table;
    let rl = U8ChannelLut::build(size, 1, lut.domain_min[0], lut.domain_max[0]);
    let gl = U8ChannelLut::build(size, size, lut.domain_min[1], lut.domain_max[1]);
    let bl = U8ChannelLut::build(size, plane, lut.domain_min[2], lut.domain_max[2]);
    let u8_f32: [f32; 256] = core::array::from_fn(|i| i as f32 / 255.0);
    let inv_k = 1.0 - k;

    for px in buf.chunks_exact_mut(4) {
        let ri = px[0] as usize;
        let gi = px[1] as usize;
        let bi = px[2] as usize;
        let out = match interp {
            Interpolation::Nearest => table[rl.nearest[ri] + gl.nearest[gi] + bl.nearest[bi]],
            Interpolation::Trilinear => sample_trilinear_indexed(
                table,
                rl.i0[ri],
                rl.i1[ri],
                gl.i0[gi],
                gl.i1[gi],
                bl.i0[bi],
                bl.i1[bi],
                rl.frac[ri],
                gl.frac[gi],
                bl.frac[bi],
            ),
            Interpolation::Tetrahedral => sample_tetrahedral_indexed(
                table,
                rl.i0[ri],
                rl.i1[ri],
                gl.i0[gi],
                gl.i1[gi],
                bl.i0[bi],
                bl.i1[bi],
                rl.frac[ri],
                gl.frac[gi],
                bl.frac[bi],
            ),
        };
        px[0] = to_u8(u8_f32[ri] * inv_k + out.r * k);
        px[1] = to_u8(u8_f32[gi] * inv_k + out.g * k);
        px[2] = to_u8(u8_f32[bi] * inv_k + out.b * k);
    }
    Ok(())
}

/// Applies a 3D LUT in-place to a packed `RGB48` (`u16` per channel) buffer.
pub fn apply_lut3d_rgb48(
    lut: &Lut3d,
    buf: &mut [u16],
    interp: Interpolation,
) -> Result<(), LutError> {
    if !buf.len().is_multiple_of(3) {
        return Err(LutError::BufferSizeMismatch {
            expected: buf.len() + (3 - buf.len() % 3),
            actual: buf.len(),
        });
    }
    let inv = 1.0 / 65_535.0;
    let dom = FastDomain::from_lut(lut);
    let table = &lut.table;
    let size = dom.size;
    let plane = dom.plane;
    let max_i = dom.max_i;

    for px in buf.chunks_exact_mut(3) {
        let (sr, sg, sb) = dom.coords(px[0] as f32 * inv, px[1] as f32 * inv, px[2] as f32 * inv);
        let out = sample_fast(table, size, plane, max_i, sr, sg, sb, interp);
        px[0] = to_u16(out.r);
        px[1] = to_u16(out.g);
        px[2] = to_u16(out.b);
    }
    Ok(())
}

/// Applies a 3D LUT in-place to a packed `RGBAF32` buffer (`4 * pixel_count` floats).
/// NaN/Inf RGB inputs are sanitized; alpha is sanitized and preserved.
pub fn apply_lut3d_rgbaf32(
    lut: &Lut3d,
    buf: &mut [f32],
    interp: Interpolation,
) -> Result<(), LutError> {
    if !buf.len().is_multiple_of(4) {
        return Err(LutError::BufferSizeMismatch {
            expected: buf.len() + (4 - buf.len() % 4),
            actual: buf.len(),
        });
    }
    let dom = FastDomain::from_lut(lut);
    let table = &lut.table;
    let size = dom.size;
    let plane = dom.plane;
    let max_i = dom.max_i;

    match interp {
        Interpolation::Nearest => {
            let max_f = dom.max_f;
            for px in buf.chunks_exact_mut(4) {
                let (sr, sg, sb) = dom.coords(px[0], px[1], px[2]);
                let ri = nearest_idx_fast(sr, max_i, max_f);
                let gi = nearest_idx_fast(sg, max_i, max_f);
                let bi = nearest_idx_fast(sb, max_i, max_f);
                let out = table[ri + gi * size + bi * plane];
                px[0] = sanitize_f32(out.r);
                px[1] = sanitize_f32(out.g);
                px[2] = sanitize_f32(out.b);
                px[3] = sanitize_f32(px[3]);
            }
        }
        Interpolation::Trilinear => {
            for px in buf.chunks_exact_mut(4) {
                let (sr, sg, sb) = dom.coords(px[0], px[1], px[2]);
                let r0 = (sr.floor() as usize).min(max_i);
                let g0 = (sg.floor() as usize).min(max_i);
                let b0 = (sb.floor() as usize).min(max_i);
                let r1 = (r0 + 1).min(max_i);
                let g1 = (g0 + 1).min(max_i);
                let b1 = (b0 + 1).min(max_i);
                let out = sample_trilinear_indexed(
                    table,
                    r0,
                    r1,
                    g0 * size,
                    g1 * size,
                    b0 * plane,
                    b1 * plane,
                    sr - r0 as f32,
                    sg - g0 as f32,
                    sb - b0 as f32,
                );
                px[0] = sanitize_f32(out.r);
                px[1] = sanitize_f32(out.g);
                px[2] = sanitize_f32(out.b);
                px[3] = sanitize_f32(px[3]);
            }
        }
        Interpolation::Tetrahedral => {
            for px in buf.chunks_exact_mut(4) {
                let (sr, sg, sb) = dom.coords(px[0], px[1], px[2]);
                let r0 = (sr.floor() as usize).min(max_i);
                let g0 = (sg.floor() as usize).min(max_i);
                let b0 = (sb.floor() as usize).min(max_i);
                let r1 = (r0 + 1).min(max_i);
                let g1 = (g0 + 1).min(max_i);
                let b1 = (b0 + 1).min(max_i);
                let out = sample_tetrahedral_indexed(
                    table,
                    r0,
                    r1,
                    g0 * size,
                    g1 * size,
                    b0 * plane,
                    b1 * plane,
                    sr - r0 as f32,
                    sg - g0 as f32,
                    sb - b0 as f32,
                );
                px[0] = sanitize_f32(out.r);
                px[1] = sanitize_f32(out.g);
                px[2] = sanitize_f32(out.b);
                px[3] = sanitize_f32(px[3]);
            }
        }
    }
    Ok(())
}

/// Applies a 1D LUT in-place to a packed `RGB24` buffer.
pub fn apply_lut1d_rgb24(
    lut: &Lut1d,
    buf: &mut [u8],
    interp: Interpolation,
) -> Result<(), LutError> {
    if !buf.len().is_multiple_of(3) {
        return Err(LutError::BufferSizeMismatch {
            expected: buf.len() + (3 - buf.len() % 3),
            actual: buf.len(),
        });
    }
    let u8_f32: [f32; 256] = core::array::from_fn(|i| i as f32 / 255.0);
    for px in buf.chunks_exact_mut(3) {
        let out = lut.sample(
            ColorRgb::new(
                u8_f32[px[0] as usize],
                u8_f32[px[1] as usize],
                u8_f32[px[2] as usize],
            ),
            interp,
        );
        px[0] = to_u8(out.r);
        px[1] = to_u8(out.g);
        px[2] = to_u8(out.b);
    }
    Ok(())
}

#[inline(always)]
fn nearest_idx_fast(pos: f32, max_i: usize, max_f: f32) -> usize {
    let idx = (pos + 0.5).floor();
    if idx <= 0.0 {
        0
    } else if idx >= max_f {
        max_i
    } else {
        idx as usize
    }
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn sample_fast(
    table: &[ColorRgb],
    size: usize,
    plane: usize,
    max_i: usize,
    sr: f32,
    sg: f32,
    sb: f32,
    interp: Interpolation,
) -> ColorRgb {
    let max_f = max_i as f32;
    match interp {
        Interpolation::Nearest => {
            let ri = nearest_idx_fast(sr, max_i, max_f);
            let gi = nearest_idx_fast(sg, max_i, max_f);
            let bi = nearest_idx_fast(sb, max_i, max_f);
            table[ri + gi * size + bi * plane]
        }
        Interpolation::Trilinear => {
            let r0 = (sr.floor() as usize).min(max_i);
            let g0 = (sg.floor() as usize).min(max_i);
            let b0 = (sb.floor() as usize).min(max_i);
            let r1 = (r0 + 1).min(max_i);
            let g1 = (g0 + 1).min(max_i);
            let b1 = (b0 + 1).min(max_i);
            sample_trilinear_indexed(
                table,
                r0,
                r1,
                g0 * size,
                g1 * size,
                b0 * plane,
                b1 * plane,
                sr - r0 as f32,
                sg - g0 as f32,
                sb - b0 as f32,
            )
        }
        Interpolation::Tetrahedral => {
            let r0 = (sr.floor() as usize).min(max_i);
            let g0 = (sg.floor() as usize).min(max_i);
            let b0 = (sb.floor() as usize).min(max_i);
            let r1 = (r0 + 1).min(max_i);
            let g1 = (g0 + 1).min(max_i);
            let b1 = (b0 + 1).min(max_i);
            sample_tetrahedral_indexed(
                table,
                r0,
                r1,
                g0 * size,
                g1 * size,
                b0 * plane,
                b1 * plane,
                sr - r0 as f32,
                sg - g0 as f32,
                sb - b0 as f32,
            )
        }
    }
}

#[inline]
fn to_u8(v: f32) -> u8 {
    let s = sanitize_f32(v).clamp(0.0, 1.0);
    // Matches FFmpeg vf_lut3d.c uint8 quantization: (int)(v * 255.0f).
    (s * 255.0) as u8
}

#[inline]
fn to_u16(v: f32) -> u16 {
    let s = sanitize_f32(v).clamp(0.0, 1.0);
    (s * 65_535.0 + 0.5) as u16
}
