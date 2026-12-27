use std::slice;
use std::str;
use std::sync::{Mutex, OnceLock};

use lut3drs_core::{
    apply_lut3d_rgba8_blend, parse_cube_3d, write_cube_3d, Interpolation, Lut3d, Preset,
};

struct StudioState {
    lut: Lut3d,
    last_export: Vec<u8>,
}

fn state() -> &'static Mutex<StudioState> {
    static STATE: OnceLock<Mutex<StudioState>> = OnceLock::new();
    STATE.get_or_init(|| {
        let lut = Preset::TealOrange
            .build(17)
            .unwrap_or_else(|_| Lut3d::identity(2).expect("identity"));
        Mutex::new(StudioState {
            lut,
            last_export: Vec::new(),
        })
    })
}

fn decode_interp(mode: u32) -> Interpolation {
    match mode {
        0 => Interpolation::Nearest,
        1 => Interpolation::Trilinear,
        _ => Interpolation::Tetrahedral,
    }
}

/// Allocates `len` bytes in linear memory for JS-to-WASM transfers.
#[no_mangle]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    let mut buf = vec![0u8; len];
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

/// Frees a buffer previously allocated by `alloc`.
///
/// # Safety
/// `ptr` and `len` must match a prior `alloc(len)` call.
#[no_mangle]
pub unsafe extern "C" fn dealloc(ptr: *mut u8, len: usize) {
    if !ptr.is_null() && len > 0 {
        drop(Vec::from_raw_parts(ptr, len, len));
    }
}

/// Loads a built-in creative preset (0..=5) at the given cube size.
/// Returns `0` on success, `-1` on error.
#[no_mangle]
pub extern "C" fn load_preset(preset_id: u32, size: usize) -> i32 {
    let Some(preset) = Preset::from_id(preset_id) else {
        return -1;
    };
    let Ok(lut) = preset.build(size) else {
        return -1;
    };
    if let Ok(mut guard) = state().lock() {
        guard.lut = lut;
        0
    } else {
        -1
    }
}

/// Loads a `.cube` 3D LUT from UTF-8 bytes in linear memory.
/// Returns `0` on success, negative on error.
///
/// # Safety
/// `ptr` must be valid for reads of `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn load_cube(ptr: *const u8, len: usize) -> i32 {
    if ptr.is_null() || len == 0 {
        return -1;
    }
    let bytes = slice::from_raw_parts(ptr, len);
    let Ok(text) = str::from_utf8(bytes) else {
        return -2;
    };
    let Ok(lut) = parse_cube_3d(text) else {
        return -3;
    };
    if let Ok(mut guard) = state().lock() {
        guard.lut = lut;
        0
    } else {
        -1
    }
}

/// Returns the current 3D LUT side length.
#[no_mangle]
pub extern "C" fn get_lut_size() -> usize {
    state().lock().map(|g| g.lut.size).unwrap_or(0)
}

/// Applies the active 3D LUT in-place to an `RGBA8` pixel buffer with blend intensity.
/// Returns `0` on success, `-1` on error.
///
/// # Safety
/// `ptr` must be valid for reads and writes of `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn apply_rgba8(
    ptr: *mut u8,
    len: usize,
    interp_mode: u32,
    intensity: f32,
) -> i32 {
    if ptr.is_null() || len == 0 {
        return -1;
    }
    let pixels = slice::from_raw_parts_mut(ptr, len);
    let interp = decode_interp(interp_mode);
    let Ok(guard) = state().lock() else {
        return -1;
    };
    if apply_lut3d_rgba8_blend(&guard.lut, pixels, interp, intensity).is_ok() {
        0
    } else {
        -1
    }
}

/// Serializes the active LUT to `.cube` text inside an internal buffer and returns its byte length.
#[no_mangle]
pub extern "C" fn export_cube_prepare() -> usize {
    let Ok(mut guard) = state().lock() else {
        return 0;
    };
    guard.last_export = write_cube_3d(&guard.lut).into_bytes();
    guard.last_export.len()
}

/// Returns a pointer to the prepared `.cube` UTF-8 bytes.
#[no_mangle]
pub extern "C" fn export_cube_ptr() -> *const u8 {
    state()
        .lock()
        .map(|g| g.last_export.as_ptr())
        .unwrap_or(std::ptr::null())
}
