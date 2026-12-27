# lut3drs

Clean-room, zero-dependency pure-Rust 3D LUT and color grading engine (`flt-lut3d` target on the FFmpeg Rust rewrite map).

## Architecture

| Crate | Purpose |
| --- | --- |
| `crates/lut3drs-core` | `#![forbid(unsafe_code)]`, zero external crates. `.cube` (1D/3D), `.3dl` (Autodesk), HaldCLUT generator/extractor, `Nearest`/`Trilinear`/`Tetrahedral` interpolation matching `vf_lut3d.c`, `RGB24`/`RGBA8`/`RGB48`/`RGBAF32` image application, anti-OOM and NaN/Inf guards. |
| `crates/lut3drs` | `#![forbid(unsafe_code)]` high-level safe Rust API (`ColorGrader`, `parse_auto`, re-exports). |
| `crates/lut3drs-capi` | `cdylib`-only C ABI shared library (`SONAME liblut3drs.so.0`) with 12 exported `lut3drs_*` symbols, `catch_unwind` boundaries, and null-pointer guards. Header at `crates/lut3drs-capi/include/lut3drs.h`. |
| `crates/lut3drs-diff-test` | Real-corpus parity verifier against local `ffmpeg 6.1.1` (`-vf lut3d=...`) and 1920x1080 throughput benchmark. |
| `crates/lut3drs-web` | Minimal `wasm32-unknown-unknown` module compiled to `web/lut3drs_web.wasm` for the obsidian live color-grading studio at `web/index.html`. |

## Formats & Interpolation

- **Adobe / DaVinci Resolve `.cube`**: 1D (`LUT_1D_SIZE`) and 3D (`LUT_3D_SIZE`) parsing and writing, including `TITLE`, `DOMAIN_MIN`, `DOMAIN_MAX`, `LUT_1D_INPUT_RANGE`, `LUT_3D_INPUT_RANGE`, and `#` comments.
- **Autodesk `.3dl`**: Integer shaper header and blue-fastest RGB triples converted to/from internal red-fastest layout (10, 12, and 16-bit).
- **HaldCLUT**: Identity generation and LUT extraction/encoding for level `L >= 2` (for example level 4 = `64x64` / `16^3`, level 8 = `512x512` / `64^3`).
- **Interpolation**: `Nearest`, `Trilinear`, and 6-simplex `Tetrahedral` matching FFmpeg's `vf_lut3d.c`.
- **Hardening**: Anti-OOM size caps (`MAX_LUT3D_SIZE = 256`, `MAX_LUT1D_SIZE = 65536`), capped upfront allocation, strict rejection of non-finite float tokens and mismatched entry counts, NaN/Inf sanitization on float image paths, and slice bounds validation.

## Verification

### FFmpeg 6.1.1 Parity (256x256 RGB24, 33x33x33 Teal & Orange `.cube`)

Measured by `crates/lut3drs-diff-test` against `ffmpeg 6.1.1-3ubuntu5` (`-vf lut3d=file=...:interp=<mode>`):

| Mode | Max Pixel Diff | Mean Abs Diff | RMSE | PSNR |
| --- | ---: | ---: | ---: | ---: |
| `nearest` | 1 | 0.00003 | 0.00552 | 93.29 dB |
| `trilinear` | 1 | 0.00005 | 0.00677 | 91.52 dB |
| `tetrahedral` | 1 | 0.00005 | 0.00677 | 91.52 dB |

### Throughput (1920x1080, 33x33x33 LUT, single-threaded release build)

| Format | Mode | Throughput | Frame Time |
| --- | --- | ---: | ---: |
| `RGB24` | `nearest` | 13.33 MP/s | 155.59 ms |
| `RGB24` | `trilinear` | 10.27 MP/s | 201.87 ms |
| `RGB24` | `tetrahedral` | 11.60 MP/s | 178.75 ms |
| `RGBAF32` | `trilinear` | 11.84 MP/s | 175.17 ms |
| `RGBAF32` | `tetrahedral` | 11.93 MP/s | 173.85 ms |

## Scope & Honest Limitations

- Single-threaded scalar Rust implementation (no SIMD intrinsics yet, preserving `#![forbid(unsafe_code)]` in `lut3drs-core` and `lut3drs`).
- Text formats supported: `.cube` (1D/3D) and `.3dl`. Binary LUT formats (such as `.mga` or `.csp`) are out of scope for `0.1.0`.
- `lut3drs-capi` exports `cdylib` only to avoid `rlib` filename collisions.

## License

Dual-licensed under `MIT OR Apache-2.0`.
