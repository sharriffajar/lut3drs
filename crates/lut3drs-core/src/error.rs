use core::fmt;

/// Errors returned by LUT parsing, writing, conversion, and application routines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LutError {
    /// Input was empty or contained no LUT data.
    EmptyInput,
    /// LUT size is missing or invalid (for example 0 or 1).
    InvalidSize { size: usize, reason: &'static str },
    /// LUT size exceeds the configured anti-OOM safety limit.
    SizeLimitExceeded { size: usize, max: usize },
    /// `DOMAIN_MIN` / `DOMAIN_MAX` or input range is malformed or degenerate.
    InvalidDomain(&'static str),
    /// A line could not be parsed as a valid header directive or sample entry.
    ParseError { line: usize, message: String },
    /// The number of parsed entries does not match the declared LUT dimensions.
    EntryCountMismatch { expected: usize, found: usize },
    /// A HaldCLUT image level or buffer size is invalid.
    InvalidHaldLevel { level: usize, reason: &'static str },
    /// An image buffer length does not match the expected pixel count and format.
    BufferSizeMismatch { expected: usize, actual: usize },
    /// A numeric parameter (such as `.3dl` bit depth) is unsupported.
    UnsupportedBitDepth(u32),
}

impl fmt::Display for LutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LutError::EmptyInput => write!(f, "input is empty"),
            LutError::InvalidSize { size, reason } => {
                write!(f, "invalid LUT size {size}: {reason}")
            }
            LutError::SizeLimitExceeded { size, max } => {
                write!(f, "LUT size {size} exceeds maximum allowed {max}")
            }
            LutError::InvalidDomain(reason) => write!(f, "invalid domain: {reason}"),
            LutError::ParseError { line, message } => {
                write!(f, "parse error on line {line}: {message}")
            }
            LutError::EntryCountMismatch { expected, found } => {
                write!(
                    f,
                    "LUT entry count mismatch: expected {expected}, found {found}"
                )
            }
            LutError::InvalidHaldLevel { level, reason } => {
                write!(f, "invalid HaldCLUT level {level}: {reason}")
            }
            LutError::BufferSizeMismatch { expected, actual } => {
                write!(
                    f,
                    "buffer size mismatch: expected {expected} elements, got {actual}"
                )
            }
            LutError::UnsupportedBitDepth(bits) => {
                write!(f, "unsupported .3dl bit depth: {bits}")
            }
        }
    }
}

impl std::error::Error for LutError {}
