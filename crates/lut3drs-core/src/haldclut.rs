use crate::error::LutError;
use crate::types::{ColorRgb, Lut3d, MAX_LUT3D_SIZE};

/// Returns the cube side length (`level^2`) and square image dimension (`level^3`)
/// for a HaldCLUT level.
pub fn haldclut_dimensions(level: usize) -> Result<(usize, usize), LutError> {
    if level < 2 {
        return Err(LutError::InvalidHaldLevel {
            level,
            reason: "HaldCLUT level must be at least 2",
        });
    }
    let cube_size = level.checked_mul(level).ok_or(LutError::InvalidHaldLevel {
        level,
        reason: "level overflow",
    })?;
    if cube_size > MAX_LUT3D_SIZE {
        return Err(LutError::SizeLimitExceeded {
            size: cube_size,
            max: MAX_LUT3D_SIZE,
        });
    }
    let img_dim = cube_size
        .checked_mul(level)
        .ok_or(LutError::InvalidHaldLevel {
            level,
            reason: "image dimension overflow",
        })?;
    Ok((cube_size, img_dim))
}

/// Generates an identity HaldCLUT image in packed `RGB24` layout.
///
/// For `level = 4`, returns a `64x64` image (`16x16x16` LUT).
/// For `level = 8`, returns a `512x512` image (`64x64x64` LUT).
pub fn generate_identity_haldclut_rgb24(level: usize) -> Result<(usize, Vec<u8>), LutError> {
    let (cube_size, img_dim) = haldclut_dimensions(level)?;
    let pixel_count = img_dim * img_dim;
    let mut out = Vec::with_capacity(pixel_count * 3);
    let scale = 255.0 / (cube_size - 1) as f32;

    for b in 0..cube_size {
        let bv = (b as f32 * scale + 0.5) as u8;
        for g in 0..cube_size {
            let gv = (g as f32 * scale + 0.5) as u8;
            for r in 0..cube_size {
                let rv = (r as f32 * scale + 0.5) as u8;
                out.push(rv);
                out.push(gv);
                out.push(bv);
            }
        }
    }

    Ok((img_dim, out))
}

/// Converts a 3D LUT into a HaldCLUT `RGB24` image.
///
/// The LUT side length must be a perfect square `level^2` (e.g., 16 for level 4,
/// 64 for level 8).
pub fn lut3d_to_haldclut_rgb24(lut: &Lut3d, level: usize) -> Result<(usize, Vec<u8>), LutError> {
    let (cube_size, img_dim) = haldclut_dimensions(level)?;
    if lut.size != cube_size {
        return Err(LutError::InvalidHaldLevel {
            level,
            reason: "LUT size does not equal level^2",
        });
    }
    let mut out = Vec::with_capacity(img_dim * img_dim * 3);
    for c in &lut.table {
        out.push((c.r.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
        out.push((c.g.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
        out.push((c.b.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
    }
    Ok((img_dim, out))
}

/// Extracts a 3D LUT from a HaldCLUT `RGB24` image of the given level.
pub fn haldclut_rgb24_to_lut3d(level: usize, rgb24: &[u8]) -> Result<Lut3d, LutError> {
    let (cube_size, img_dim) = haldclut_dimensions(level)?;
    let expected = img_dim * img_dim * 3;
    if rgb24.len() != expected {
        return Err(LutError::BufferSizeMismatch {
            expected,
            actual: rgb24.len(),
        });
    }
    let inv = 1.0 / 255.0;
    let mut table = Vec::with_capacity(cube_size * cube_size * cube_size);
    for chunk in rgb24.chunks_exact(3) {
        table.push(ColorRgb::new(
            chunk[0] as f32 * inv,
            chunk[1] as f32 * inv,
            chunk[2] as f32 * inv,
        ));
    }
    let mut lut = Lut3d::new(cube_size, table)?;
    lut.title = Some(format!("HaldCLUT Level {level}"));
    Ok(lut)
}
