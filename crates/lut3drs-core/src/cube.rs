use crate::error::LutError;
use crate::types::{
    validate_domain, validate_lut1d_size, validate_lut3d_size, ColorRgb, Lut1d, Lut3d, LutData,
};

/// Parses an Adobe / DaVinci Resolve `.cube` file (1D or 3D LUT).
///
/// Supports `TITLE`, `DOMAIN_MIN`, `DOMAIN_MAX`, `LUT_1D_SIZE`, `LUT_3D_SIZE`,
/// `LUT_1D_INPUT_RANGE`, `LUT_3D_INPUT_RANGE`, and `#` comments.
pub fn parse_cube(input: &str) -> Result<LutData, LutError> {
    if input.trim().is_empty() {
        return Err(LutError::EmptyInput);
    }

    let mut title: Option<String> = None;
    let mut domain_min = [0.0f32, 0.0, 0.0];
    let mut domain_max = [1.0f32, 1.0, 1.0];
    let mut lut_1d_size: Option<usize> = None;
    let mut lut_3d_size: Option<usize> = None;
    let mut entries: Vec<ColorRgb> = Vec::new();
    let mut expected_entries: Option<usize> = None;
    let mut preallocated = false;

    for (idx, raw_line) in input.lines().enumerate() {
        let line_no = idx + 1;
        let stripped = strip_comment(raw_line).trim();
        if stripped.is_empty() {
            continue;
        }

        if let Some(rest) = stripped.strip_prefix("TITLE") {
            let trimmed = rest.trim();
            if trimmed.is_empty() {
                continue;
            }
            // Must be separated from keyword by whitespace.
            if !rest.starts_with(char::is_whitespace) {
                return Err(LutError::ParseError {
                    line: line_no,
                    message: format!("invalid directive: {stripped}"),
                });
            }
            let unquoted = trimmed
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .unwrap_or(trimmed);
            title = Some(unquoted.to_string());
            continue;
        }

        if let Some(rest) = strip_keyword(stripped, "LUT_3D_SIZE") {
            if lut_1d_size.is_some() || lut_3d_size.is_some() {
                return Err(LutError::ParseError {
                    line: line_no,
                    message: "duplicate LUT size directive".to_string(),
                });
            }
            let size = parse_usize(rest, line_no)?;
            validate_lut3d_size(size)?;
            let total = size * size * size;
            lut_3d_size = Some(size);
            expected_entries = Some(total);
            continue;
        }

        if let Some(rest) = strip_keyword(stripped, "LUT_1D_SIZE") {
            if lut_1d_size.is_some() || lut_3d_size.is_some() {
                return Err(LutError::ParseError {
                    line: line_no,
                    message: "duplicate LUT size directive".to_string(),
                });
            }
            let size = parse_usize(rest, line_no)?;
            validate_lut1d_size(size)?;
            lut_1d_size = Some(size);
            expected_entries = Some(size);
            continue;
        }

        if let Some(rest) = strip_keyword(stripped, "DOMAIN_MIN") {
            domain_min = parse_triplet(rest, line_no)?;
            continue;
        }

        if let Some(rest) = strip_keyword(stripped, "DOMAIN_MAX") {
            domain_max = parse_triplet(rest, line_no)?;
            continue;
        }

        if let Some(rest) = strip_keyword(stripped, "LUT_1D_INPUT_RANGE") {
            let [lo, hi] = parse_pair(rest, line_no)?;
            domain_min = [lo, lo, lo];
            domain_max = [hi, hi, hi];
            continue;
        }

        if let Some(rest) = strip_keyword(stripped, "LUT_3D_INPUT_RANGE") {
            let [lo, hi] = parse_pair(rest, line_no)?;
            domain_min = [lo, lo, lo];
            domain_max = [hi, hi, hi];
            continue;
        }

        let Some(expected) = expected_entries else {
            return Err(LutError::ParseError {
                line: line_no,
                message: format!("unexpected line before LUT size declaration: {stripped}"),
            });
        };

        if !preallocated {
            // Avoid massive upfront allocation on truncated or malformed inputs.
            let remaining_bytes = input.len().saturating_sub(stripped.len());
            let rough_cap = (remaining_bytes / 6).min(expected).min(65_536);
            entries.reserve(rough_cap);
            preallocated = true;
        }

        if entries.len() >= expected {
            return Err(LutError::EntryCountMismatch {
                expected,
                found: entries.len() + 1,
            });
        }

        let [r, g, b] = parse_triplet(stripped, line_no)?;
        entries.push(ColorRgb::new(r, g, b));
    }

    validate_domain(domain_min, domain_max)?;

    if let Some(size) = lut_3d_size {
        let mut lut = Lut3d::new(size, entries)?;
        lut.title = title;
        lut.domain_min = domain_min;
        lut.domain_max = domain_max;
        Ok(LutData::Lut3d(lut))
    } else if let Some(size) = lut_1d_size {
        if entries.len() != size {
            return Err(LutError::EntryCountMismatch {
                expected: size,
                found: entries.len(),
            });
        }
        let mut lut = Lut1d::new(entries)?;
        lut.title = title;
        lut.domain_min = domain_min;
        lut.domain_max = domain_max;
        Ok(LutData::Lut1d(lut))
    } else {
        Err(LutError::InvalidSize {
            size: 0,
            reason: "missing LUT_3D_SIZE or LUT_1D_SIZE header",
        })
    }
}

/// Parses a `.cube` file strictly expecting a 3D LUT.
pub fn parse_cube_3d(input: &str) -> Result<Lut3d, LutError> {
    match parse_cube(input)? {
        LutData::Lut3d(lut) => Ok(lut),
        LutData::Lut1d(_) => Err(LutError::InvalidSize {
            size: 0,
            reason: "expected 3D LUT, found 1D LUT",
        }),
    }
}

/// Serializes a 3D LUT to Adobe/Resolve `.cube` format.
pub fn write_cube_3d(lut: &Lut3d) -> String {
    let mut out = String::with_capacity(lut.table.len() * 32 + 128);
    if let Some(ref title) = lut.title {
        out.push_str(&format!("TITLE \"{title}\"\n"));
    }
    out.push_str(&format!("LUT_3D_SIZE {}\n", lut.size));
    if lut.domain_min != [0.0, 0.0, 0.0] {
        out.push_str(&format!(
            "DOMAIN_MIN {:.6} {:.6} {:.6}\n",
            lut.domain_min[0], lut.domain_min[1], lut.domain_min[2]
        ));
    }
    if lut.domain_max != [1.0, 1.0, 1.0] {
        out.push_str(&format!(
            "DOMAIN_MAX {:.6} {:.6} {:.6}\n",
            lut.domain_max[0], lut.domain_max[1], lut.domain_max[2]
        ));
    }
    for c in &lut.table {
        out.push_str(&format!("{:.6} {:.6} {:.6}\n", c.r, c.g, c.b));
    }
    out
}

/// Serializes a 1D LUT to Adobe/Resolve `.cube` format.
pub fn write_cube_1d(lut: &Lut1d) -> String {
    let mut out = String::with_capacity(lut.table.len() * 32 + 128);
    if let Some(ref title) = lut.title {
        out.push_str(&format!("TITLE \"{title}\"\n"));
    }
    out.push_str(&format!("LUT_1D_SIZE {}\n", lut.table.len()));
    if lut.domain_min != [0.0, 0.0, 0.0] {
        out.push_str(&format!(
            "DOMAIN_MIN {:.6} {:.6} {:.6}\n",
            lut.domain_min[0], lut.domain_min[1], lut.domain_min[2]
        ));
    }
    if lut.domain_max != [1.0, 1.0, 1.0] {
        out.push_str(&format!(
            "DOMAIN_MAX {:.6} {:.6} {:.6}\n",
            lut.domain_max[0], lut.domain_max[1], lut.domain_max[2]
        ));
    }
    for c in &lut.table {
        out.push_str(&format!("{:.6} {:.6} {:.6}\n", c.r, c.g, c.b));
    }
    out
}

fn strip_comment(line: &str) -> &str {
    match line.find('#') {
        Some(pos) => &line[..pos],
        None => line,
    }
}

fn strip_keyword<'a>(line: &'a str, kw: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(kw)?;
    if rest.starts_with(char::is_whitespace) {
        Some(rest.trim())
    } else {
        None
    }
}

fn parse_usize(s: &str, line: usize) -> Result<usize, LutError> {
    let mut parts = s.split_whitespace();
    let tok = parts.next().ok_or_else(|| LutError::ParseError {
        line,
        message: "missing integer value".to_string(),
    })?;
    if parts.next().is_some() {
        return Err(LutError::ParseError {
            line,
            message: format!("unexpected trailing token after integer: {s}"),
        });
    }
    tok.parse::<usize>().map_err(|_| LutError::ParseError {
        line,
        message: format!("invalid integer token: {tok}"),
    })
}

fn parse_finite_f32(tok: &str, line: usize) -> Result<f32, LutError> {
    let v = tok.parse::<f32>().map_err(|_| LutError::ParseError {
        line,
        message: format!("invalid float token: {tok}"),
    })?;
    if !v.is_finite() {
        return Err(LutError::ParseError {
            line,
            message: format!("non-finite float token: {tok}"),
        });
    }
    Ok(v)
}

fn parse_pair(s: &str, line: usize) -> Result<[f32; 2], LutError> {
    let mut parts = s.split_whitespace();
    let a = parts.next().ok_or_else(|| LutError::ParseError {
        line,
        message: "expected 2 float values".to_string(),
    })?;
    let b = parts.next().ok_or_else(|| LutError::ParseError {
        line,
        message: "expected 2 float values".to_string(),
    })?;
    if parts.next().is_some() {
        return Err(LutError::ParseError {
            line,
            message: format!("expected exactly 2 float values: {s}"),
        });
    }
    Ok([parse_finite_f32(a, line)?, parse_finite_f32(b, line)?])
}

fn parse_triplet(s: &str, line: usize) -> Result<[f32; 3], LutError> {
    let mut parts = s.split_whitespace();
    let r = parts.next().ok_or_else(|| LutError::ParseError {
        line,
        message: "expected 3 float values".to_string(),
    })?;
    let g = parts.next().ok_or_else(|| LutError::ParseError {
        line,
        message: "expected 3 float values".to_string(),
    })?;
    let b = parts.next().ok_or_else(|| LutError::ParseError {
        line,
        message: "expected 3 float values".to_string(),
    })?;
    if parts.next().is_some() {
        return Err(LutError::ParseError {
            line,
            message: format!("expected exactly 3 float values: {s}"),
        });
    }
    Ok([
        parse_finite_f32(r, line)?,
        parse_finite_f32(g, line)?,
        parse_finite_f32(b, line)?,
    ])
}
