use crate::error::LutError;
use crate::types::{sanitize_f32, ColorRgb, Interpolation, Lut1d, Lut3d};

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
    let inv = 1.0 / 255.0;
    for px in buf.chunks_exact_mut(3) {
        let out = lut.sample(
            ColorRgb::new(px[0] as f32 * inv, px[1] as f32 * inv, px[2] as f32 * inv),
            interp,
        );
        px[0] = to_u8(out.r);
        px[1] = to_u8(out.g);
        px[2] = to_u8(out.b);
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
    let inv = 1.0 / 255.0;
    for px in buf.chunks_exact_mut(4) {
        let out = lut.sample(
            ColorRgb::new(px[0] as f32 * inv, px[1] as f32 * inv, px[2] as f32 * inv),
            interp,
        );
        px[0] = to_u8(out.r);
        px[1] = to_u8(out.g);
        px[2] = to_u8(out.b);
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
    let inv = 1.0 / 255.0;
    let inv_k = 1.0 - k;
    for px in buf.chunks_exact_mut(4) {
        let r_in = px[0] as f32 * inv;
        let g_in = px[1] as f32 * inv;
        let b_in = px[2] as f32 * inv;
        let out = lut.sample(ColorRgb::new(r_in, g_in, b_in), interp);
        px[0] = to_u8(r_in * inv_k + out.r * k);
        px[1] = to_u8(g_in * inv_k + out.g * k);
        px[2] = to_u8(b_in * inv_k + out.b * k);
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
    for px in buf.chunks_exact_mut(3) {
        let out = lut.sample(
            ColorRgb::new(px[0] as f32 * inv, px[1] as f32 * inv, px[2] as f32 * inv),
            interp,
        );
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
    for px in buf.chunks_exact_mut(4) {
        let out = lut.sample(ColorRgb::new(px[0], px[1], px[2]), interp);
        px[0] = sanitize_f32(out.r);
        px[1] = sanitize_f32(out.g);
        px[2] = sanitize_f32(out.b);
        px[3] = sanitize_f32(px[3]);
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
    let inv = 1.0 / 255.0;
    for px in buf.chunks_exact_mut(3) {
        let out = lut.sample(
            ColorRgb::new(px[0] as f32 * inv, px[1] as f32 * inv, px[2] as f32 * inv),
            interp,
        );
        px[0] = to_u8(out.r);
        px[1] = to_u8(out.g);
        px[2] = to_u8(out.b);
    }
    Ok(())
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
