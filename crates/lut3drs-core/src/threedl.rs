use crate::error::LutError;
use crate::types::{validate_lut3d_size, ColorRgb, Lut3d, MAX_LUT3D_SIZE};

/// Parses an Autodesk `.3dl` 3D LUT file.
///
/// Format:
/// - Optional `#` comment lines.
/// - First non-comment line is the shaper grid (monotonic integer sample positions).
/// - Remaining non-comment lines are integer RGB triplets in blue-fastest order.
///   Bit depth (10, 12, or 16 bit) is inferred from the maximum observed value.
pub fn parse_3dl(input: &str) -> Result<Lut3d, LutError> {
    if input.trim().is_empty() {
        return Err(LutError::EmptyInput);
    }

    let max_entries = MAX_LUT3D_SIZE * MAX_LUT3D_SIZE * MAX_LUT3D_SIZE;
    let mut shaper: Option<Vec<u32>> = None;
    let mut raw_entries: Vec<[u32; 3]> = Vec::new();
    let mut max_val: u32 = 0;

    for (idx, raw_line) in input.lines().enumerate() {
        let line_no = idx + 1;
        let stripped = match raw_line.find('#') {
            Some(pos) => &raw_line[..pos],
            None => raw_line,
        }
        .trim();
        if stripped.is_empty() {
            continue;
        }

        if shaper.is_none() {
            let mut vals = Vec::new();
            for tok in stripped.split_whitespace() {
                let v = tok.parse::<u32>().map_err(|_| LutError::ParseError {
                    line: line_no,
                    message: format!("invalid shaper integer: {tok}"),
                })?;
                vals.push(v);
            }
            if vals.len() < 2 {
                return Err(LutError::ParseError {
                    line: line_no,
                    message: "shaper header must contain at least 2 integers".to_string(),
                });
            }
            if vals.len() > MAX_LUT3D_SIZE {
                return Err(LutError::SizeLimitExceeded {
                    size: vals.len(),
                    max: MAX_LUT3D_SIZE,
                });
            }
            shaper = Some(vals);
            continue;
        }

        if raw_entries.len() >= max_entries {
            return Err(LutError::SizeLimitExceeded {
                size: MAX_LUT3D_SIZE + 1,
                max: MAX_LUT3D_SIZE,
            });
        }

        let mut parts = stripped.split_whitespace();
        let r_tok = parts.next().ok_or_else(|| LutError::ParseError {
            line: line_no,
            message: "expected 3 integer values".to_string(),
        })?;
        let g_tok = parts.next().ok_or_else(|| LutError::ParseError {
            line: line_no,
            message: "expected 3 integer values".to_string(),
        })?;
        let b_tok = parts.next().ok_or_else(|| LutError::ParseError {
            line: line_no,
            message: "expected 3 integer values".to_string(),
        })?;
        if parts.next().is_some() {
            return Err(LutError::ParseError {
                line: line_no,
                message: format!("expected exactly 3 integer values: {stripped}"),
            });
        }

        let r = r_tok.parse::<u32>().map_err(|_| LutError::ParseError {
            line: line_no,
            message: format!("invalid integer: {r_tok}"),
        })?;
        let g = g_tok.parse::<u32>().map_err(|_| LutError::ParseError {
            line: line_no,
            message: format!("invalid integer: {g_tok}"),
        })?;
        let b = b_tok.parse::<u32>().map_err(|_| LutError::ParseError {
            line: line_no,
            message: format!("invalid integer: {b_tok}"),
        })?;

        max_val = max_val.max(r).max(g).max(b);
        raw_entries.push([r, g, b]);
    }

    let shaper = shaper.ok_or(LutError::EmptyInput)?;
    let size = shaper.len();
    validate_lut3d_size(size)?;

    let expected = size * size * size;
    if raw_entries.len() != expected {
        return Err(LutError::EntryCountMismatch {
            expected,
            found: raw_entries.len(),
        });
    }

    let scale_max = if max_val <= 1023 {
        1023.0f32
    } else if max_val <= 4095 {
        4095.0f32
    } else if max_val <= 65_535 {
        65_535.0f32
    } else {
        return Err(LutError::UnsupportedBitDepth(32));
    };

    // Convert from Autodesk .3dl blue-fastest order to internal red-fastest order.
    let mut table = vec![ColorRgb::default(); expected];
    let inv = 1.0 / scale_max;
    for r in 0..size {
        for g in 0..size {
            for b in 0..size {
                let src_idx = b + g * size + r * size * size;
                let dst_idx = r + g * size + b * size * size;
                let [rv, gv, bv] = raw_entries[src_idx];
                table[dst_idx] = ColorRgb::new(rv as f32 * inv, gv as f32 * inv, bv as f32 * inv);
            }
        }
    }

    Lut3d::new(size, table)
}

/// Serializes a 3D LUT to Autodesk `.3dl` format with the given output bit depth
/// (supported values: `10`, `12`, `16`).
pub fn write_3dl(lut: &Lut3d, bit_depth: u32) -> Result<String, LutError> {
    let max_val: u32 = match bit_depth {
        10 => 1023,
        12 => 4095,
        16 => 65_535,
        other => return Err(LutError::UnsupportedBitDepth(other)),
    };

    let size = lut.size;
    let mut out = String::with_capacity(lut.table.len() * 18 + size * 6);

    // Shaper line (0..1023 typical).
    for i in 0..size {
        if i > 0 {
            out.push(' ');
        }
        let v = ((i as f32 / (size - 1) as f32) * 1023.0 + 0.5) as u32;
        out.push_str(&v.to_string());
    }
    out.push('\n');

    let scale = max_val as f32;
    for r in 0..size {
        for g in 0..size {
            for b in 0..size {
                let c = lut.get(r, g, b);
                let ri = (c.r.clamp(0.0, 1.0) * scale + 0.5) as u32;
                let gi = (c.g.clamp(0.0, 1.0) * scale + 0.5) as u32;
                let bi = (c.b.clamp(0.0, 1.0) * scale + 0.5) as u32;
                out.push_str(&format!("{ri} {gi} {bi}\n"));
            }
        }
    }
    Ok(out)
}
