#![forbid(unsafe_code)]

pub use lut3drs_core::{
    apply_lut1d_rgb24, apply_lut3d_rgb24, apply_lut3d_rgb48, apply_lut3d_rgba8,
    apply_lut3d_rgba8_blend, apply_lut3d_rgbaf32, generate_identity_haldclut_rgb24, generate_lut3d,
    haldclut_dimensions, haldclut_rgb24_to_lut3d, lut3d_to_haldclut_rgb24, parse_3dl, parse_cube,
    parse_cube_3d, write_3dl, write_cube_1d, write_cube_3d, ColorRgb, Interpolation, Lut1d, Lut3d,
    LutData, LutError, Preset, MAX_LUT1D_SIZE, MAX_LUT3D_SIZE,
};

/// Supported text LUT file formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LutFormat {
    Cube,
    ThreeDl,
}

/// Parses a LUT from text using the specified format.
pub fn parse_lut(input: &str, format: LutFormat) -> Result<LutData, LutError> {
    match format {
        LutFormat::Cube => parse_cube(input),
        LutFormat::ThreeDl => parse_3dl(input).map(LutData::Lut3d),
    }
}

/// Attempts to parse a LUT by sniffing `.cube` vs `.3dl` format.
pub fn parse_auto(input: &str) -> Result<LutData, LutError> {
    if input.contains("LUT_3D_SIZE") || input.contains("LUT_1D_SIZE") {
        parse_cube(input)
    } else {
        parse_3dl(input).map(LutData::Lut3d)
    }
}

/// High-level color grading handle wrapping a 3D LUT and default interpolation mode.
#[derive(Debug, Clone)]
pub struct ColorGrader {
    lut: Lut3d,
    interp: Interpolation,
}

impl ColorGrader {
    pub fn new(lut: Lut3d, interp: Interpolation) -> Self {
        Self { lut, interp }
    }

    pub fn from_cube(input: &str, interp: Interpolation) -> Result<Self, LutError> {
        Ok(Self {
            lut: parse_cube_3d(input)?,
            interp,
        })
    }

    pub fn from_3dl(input: &str, interp: Interpolation) -> Result<Self, LutError> {
        Ok(Self {
            lut: parse_3dl(input)?,
            interp,
        })
    }

    pub fn from_preset(
        preset: Preset,
        size: usize,
        interp: Interpolation,
    ) -> Result<Self, LutError> {
        Ok(Self {
            lut: preset.build(size)?,
            interp,
        })
    }

    pub fn lut(&self) -> &Lut3d {
        &self.lut
    }

    pub fn interpolation(&self) -> Interpolation {
        self.interp
    }

    pub fn set_interpolation(&mut self, interp: Interpolation) {
        self.interp = interp;
    }

    pub fn apply_rgb24(&self, buf: &mut [u8]) -> Result<(), LutError> {
        apply_lut3d_rgb24(&self.lut, buf, self.interp)
    }

    pub fn apply_rgba8(&self, buf: &mut [u8]) -> Result<(), LutError> {
        apply_lut3d_rgba8(&self.lut, buf, self.interp)
    }

    pub fn apply_rgba8_blend(&self, buf: &mut [u8], intensity: f32) -> Result<(), LutError> {
        apply_lut3d_rgba8_blend(&self.lut, buf, self.interp, intensity)
    }

    pub fn apply_rgb48(&self, buf: &mut [u16]) -> Result<(), LutError> {
        apply_lut3d_rgb48(&self.lut, buf, self.interp)
    }

    pub fn apply_rgbaf32(&self, buf: &mut [f32]) -> Result<(), LutError> {
        apply_lut3d_rgbaf32(&self.lut, buf, self.interp)
    }

    pub fn to_cube(&self) -> String {
        write_cube_3d(&self.lut)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_grader_workflow() {
        let mut grader =
            ColorGrader::from_preset(Preset::WarmFilm, 17, Interpolation::Tetrahedral).unwrap();
        let cube = grader.to_cube();
        assert!(cube.contains("LUT_3D_SIZE 17"));
        let reparsed = parse_auto(&cube).unwrap();
        assert!(matches!(reparsed, LutData::Lut3d(_)));

        let mut img = vec![120u8, 120, 120, 255];
        grader.apply_rgba8(&mut img).unwrap();
        assert_eq!(img[3], 255);
        assert!(img[0] > img[2]);

        grader.set_interpolation(Interpolation::Trilinear);
        let mut img2 = vec![120u8, 120, 120, 255];
        grader.apply_rgba8_blend(&mut img2, 0.0).unwrap();
        assert_eq!(img2, vec![120, 120, 120, 255]);
    }
}
