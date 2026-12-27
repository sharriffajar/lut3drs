use std::panic::{catch_unwind, AssertUnwindSafe};
use std::slice;
use std::str;

use lut3drs_core::{
    apply_lut3d_rgb24, apply_lut3d_rgb48, apply_lut3d_rgba8, apply_lut3d_rgbaf32, parse_3dl,
    parse_cube_3d, write_cube_3d, Interpolation, Lut3d, Preset,
};

pub const LUT3DRS_OK: i32 = 0;
pub const LUT3DRS_ERR_NULL: i32 = -1;
pub const LUT3DRS_ERR_INVALID_UTF8: i32 = -2;
pub const LUT3DRS_ERR_PARSE: i32 = -3;
pub const LUT3DRS_ERR_INVALID_ARG: i32 = -4;
pub const LUT3DRS_ERR_BUFFER_SIZE: i32 = -5;
pub const LUT3DRS_ERR_PANIC: i32 = -6;

pub const LUT3DRS_INTERP_NEAREST: i32 = 0;
pub const LUT3DRS_INTERP_TRILINEAR: i32 = 1;
pub const LUT3DRS_INTERP_TETRAHEDRAL: i32 = 2;

/// Opaque handle to a 3D LUT instance.
pub struct Lut3drsHandle {
    lut: Lut3d,
}

fn decode_interp(mode: i32) -> Option<Interpolation> {
    match mode {
        LUT3DRS_INTERP_NEAREST => Some(Interpolation::Nearest),
        LUT3DRS_INTERP_TRILINEAR => Some(Interpolation::Trilinear),
        LUT3DRS_INTERP_TETRAHEDRAL => Some(Interpolation::Tetrahedral),
        _ => None,
    }
}

/// Returns the library ABI version string (`"0.1.0\0"`).
#[no_mangle]
pub extern "C" fn lut3drs_version() -> *const std::ffi::c_char {
    c"0.1.0".as_ptr()
}

/// Creates a new identity 3D LUT handle of the given side length.
/// Returns NULL on invalid size or panic.
#[no_mangle]
pub extern "C" fn lut3drs_new_identity(size: usize) -> *mut Lut3drsHandle {
    let res = catch_unwind(|| Lut3d::identity(size).ok());
    match res {
        Ok(Some(lut)) => Box::into_raw(Box::new(Lut3drsHandle { lut })),
        _ => std::ptr::null_mut(),
    }
}

/// Creates a 3D LUT handle from a built-in preset ID (0..=5).
/// Returns NULL on invalid ID/size or panic.
#[no_mangle]
pub extern "C" fn lut3drs_new_preset(preset_id: u32, size: usize) -> *mut Lut3drsHandle {
    let res = catch_unwind(|| Preset::from_id(preset_id)?.build(size).ok());
    match res {
        Ok(Some(lut)) => Box::into_raw(Box::new(Lut3drsHandle { lut })),
        _ => std::ptr::null_mut(),
    }
}

/// Parses an Adobe/Resolve `.cube` 3D LUT from a UTF-8 byte buffer.
/// Writes the resulting handle into `*out_handle` on success.
///
/// # Safety
/// `data` must be valid for reads of `len` bytes, and `out_handle` must be a valid
/// writable pointer (both are checked for null).
#[no_mangle]
pub unsafe extern "C" fn lut3drs_parse_cube(
    data: *const u8,
    len: usize,
    out_handle: *mut *mut Lut3drsHandle,
) -> i32 {
    if data.is_null() || out_handle.is_null() {
        return LUT3DRS_ERR_NULL;
    }
    catch_unwind(AssertUnwindSafe(|| {
        let bytes = slice::from_raw_parts(data, len);
        let text = match str::from_utf8(bytes) {
            Ok(s) => s,
            Err(_) => return LUT3DRS_ERR_INVALID_UTF8,
        };
        match parse_cube_3d(text) {
            Ok(lut) => {
                *out_handle = Box::into_raw(Box::new(Lut3drsHandle { lut }));
                LUT3DRS_OK
            }
            Err(_) => LUT3DRS_ERR_PARSE,
        }
    }))
    .unwrap_or(LUT3DRS_ERR_PANIC)
}

/// Parses an Autodesk `.3dl` 3D LUT from a UTF-8 byte buffer.
///
/// # Safety
/// `data` must be valid for reads of `len` bytes, and `out_handle` must be a valid
/// writable pointer (both are checked for null).
#[no_mangle]
pub unsafe extern "C" fn lut3drs_parse_3dl(
    data: *const u8,
    len: usize,
    out_handle: *mut *mut Lut3drsHandle,
) -> i32 {
    if data.is_null() || out_handle.is_null() {
        return LUT3DRS_ERR_NULL;
    }
    catch_unwind(AssertUnwindSafe(|| {
        let bytes = slice::from_raw_parts(data, len);
        let text = match str::from_utf8(bytes) {
            Ok(s) => s,
            Err(_) => return LUT3DRS_ERR_INVALID_UTF8,
        };
        match parse_3dl(text) {
            Ok(lut) => {
                *out_handle = Box::into_raw(Box::new(Lut3drsHandle { lut }));
                LUT3DRS_OK
            }
            Err(_) => LUT3DRS_ERR_PARSE,
        }
    }))
    .unwrap_or(LUT3DRS_ERR_PANIC)
}

/// Frees a handle previously created by `lut3drs_new_*` or `lut3drs_parse_*`.
/// Passing NULL is a safe no-op.
///
/// # Safety
/// `handle` must be NULL or a live pointer returned by this library and not yet freed.
#[no_mangle]
pub unsafe extern "C" fn lut3drs_free(handle: *mut Lut3drsHandle) {
    if !handle.is_null() {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            drop(Box::from_raw(handle));
        }));
    }
}

/// Returns the side length of the 3D LUT, or `0` if `handle` is NULL.
///
/// # Safety
/// `handle` must be NULL or a valid live pointer.
#[no_mangle]
pub unsafe extern "C" fn lut3drs_size(handle: *const Lut3drsHandle) -> usize {
    if handle.is_null() {
        return 0;
    }
    catch_unwind(AssertUnwindSafe(|| (*handle).lut.size)).unwrap_or(0)
}

/// Applies the 3D LUT in-place to a packed `RGB24` buffer of `pixel_count * 3` bytes.
///
/// # Safety
/// `handle` must be valid and `buf` must be writable for `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn lut3drs_apply_rgb24(
    handle: *const Lut3drsHandle,
    buf: *mut u8,
    len: usize,
    interp: i32,
) -> i32 {
    if handle.is_null() || buf.is_null() {
        return LUT3DRS_ERR_NULL;
    }
    let Some(mode) = decode_interp(interp) else {
        return LUT3DRS_ERR_INVALID_ARG;
    };
    catch_unwind(AssertUnwindSafe(|| {
        let pixels = slice::from_raw_parts_mut(buf, len);
        match apply_lut3d_rgb24(&(*handle).lut, pixels, mode) {
            Ok(()) => LUT3DRS_OK,
            Err(_) => LUT3DRS_ERR_BUFFER_SIZE,
        }
    }))
    .unwrap_or(LUT3DRS_ERR_PANIC)
}

/// Applies the 3D LUT in-place to a packed `RGBA8` buffer of `pixel_count * 4` bytes.
///
/// # Safety
/// `handle` must be valid and `buf` must be writable for `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn lut3drs_apply_rgba8(
    handle: *const Lut3drsHandle,
    buf: *mut u8,
    len: usize,
    interp: i32,
) -> i32 {
    if handle.is_null() || buf.is_null() {
        return LUT3DRS_ERR_NULL;
    }
    let Some(mode) = decode_interp(interp) else {
        return LUT3DRS_ERR_INVALID_ARG;
    };
    catch_unwind(AssertUnwindSafe(|| {
        let pixels = slice::from_raw_parts_mut(buf, len);
        match apply_lut3d_rgba8(&(*handle).lut, pixels, mode) {
            Ok(()) => LUT3DRS_OK,
            Err(_) => LUT3DRS_ERR_BUFFER_SIZE,
        }
    }))
    .unwrap_or(LUT3DRS_ERR_PANIC)
}

/// Applies the 3D LUT in-place to a packed `RGB48` buffer of `len` `u16` elements.
///
/// # Safety
/// `handle` must be valid and `buf` must be writable for `len` `u16` elements.
#[no_mangle]
pub unsafe extern "C" fn lut3drs_apply_rgb48(
    handle: *const Lut3drsHandle,
    buf: *mut u16,
    len: usize,
    interp: i32,
) -> i32 {
    if handle.is_null() || buf.is_null() {
        return LUT3DRS_ERR_NULL;
    }
    let Some(mode) = decode_interp(interp) else {
        return LUT3DRS_ERR_INVALID_ARG;
    };
    catch_unwind(AssertUnwindSafe(|| {
        let pixels = slice::from_raw_parts_mut(buf, len);
        match apply_lut3d_rgb48(&(*handle).lut, pixels, mode) {
            Ok(()) => LUT3DRS_OK,
            Err(_) => LUT3DRS_ERR_BUFFER_SIZE,
        }
    }))
    .unwrap_or(LUT3DRS_ERR_PANIC)
}

/// Applies the 3D LUT in-place to a packed `RGBAF32` buffer of `len` `f32` elements.
///
/// # Safety
/// `handle` must be valid and `buf` must be writable for `len` `f32` elements.
#[no_mangle]
pub unsafe extern "C" fn lut3drs_apply_rgbaf32(
    handle: *const Lut3drsHandle,
    buf: *mut f32,
    len: usize,
    interp: i32,
) -> i32 {
    if handle.is_null() || buf.is_null() {
        return LUT3DRS_ERR_NULL;
    }
    let Some(mode) = decode_interp(interp) else {
        return LUT3DRS_ERR_INVALID_ARG;
    };
    catch_unwind(AssertUnwindSafe(|| {
        let pixels = slice::from_raw_parts_mut(buf, len);
        match apply_lut3d_rgbaf32(&(*handle).lut, pixels, mode) {
            Ok(()) => LUT3DRS_OK,
            Err(_) => LUT3DRS_ERR_BUFFER_SIZE,
        }
    }))
    .unwrap_or(LUT3DRS_ERR_PANIC)
}

/// Serializes the LUT as `.cube` text into a caller-provided buffer.
/// If `out_buf` is NULL or `cap` is too small, writes the required byte count to
/// `*out_len` and returns `LUT3DRS_ERR_BUFFER_SIZE`.
///
/// # Safety
/// `handle` and `out_len` must be valid non-null pointers. If `out_buf` is non-null,
/// it must be writable for `cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn lut3drs_write_cube(
    handle: *const Lut3drsHandle,
    out_buf: *mut u8,
    cap: usize,
    out_len: *mut usize,
) -> i32 {
    if handle.is_null() || out_len.is_null() {
        return LUT3DRS_ERR_NULL;
    }
    catch_unwind(AssertUnwindSafe(|| {
        let text = write_cube_3d(&(*handle).lut);
        let bytes = text.as_bytes();
        *out_len = bytes.len();
        if out_buf.is_null() || cap < bytes.len() {
            return LUT3DRS_ERR_BUFFER_SIZE;
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), out_buf, bytes.len());
        LUT3DRS_OK
    }))
    .unwrap_or(LUT3DRS_ERR_PANIC)
}
