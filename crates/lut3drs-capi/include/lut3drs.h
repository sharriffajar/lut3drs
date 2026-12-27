#ifndef LUT3DRS_H
#define LUT3DRS_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct Lut3drsHandle Lut3drsHandle;

#define LUT3DRS_OK 0
#define LUT3DRS_ERR_NULL -1
#define LUT3DRS_ERR_INVALID_UTF8 -2
#define LUT3DRS_ERR_PARSE -3
#define LUT3DRS_ERR_INVALID_ARG -4
#define LUT3DRS_ERR_BUFFER_SIZE -5
#define LUT3DRS_ERR_PANIC -6

#define LUT3DRS_INTERP_NEAREST 0
#define LUT3DRS_INTERP_TRILINEAR 1
#define LUT3DRS_INTERP_TETRAHEDRAL 2

const char *lut3drs_version(void);
Lut3drsHandle *lut3drs_new_identity(size_t size);
Lut3drsHandle *lut3drs_new_preset(uint32_t preset_id, size_t size);
int32_t lut3drs_parse_cube(const uint8_t *data, size_t len, Lut3drsHandle **out_handle);
int32_t lut3drs_parse_3dl(const uint8_t *data, size_t len, Lut3drsHandle **out_handle);
void lut3drs_free(Lut3drsHandle *handle);
size_t lut3drs_size(const Lut3drsHandle *handle);
int32_t lut3drs_apply_rgb24(const Lut3drsHandle *handle, uint8_t *buf, size_t len, int32_t interp);
int32_t lut3drs_apply_rgba8(const Lut3drsHandle *handle, uint8_t *buf, size_t len, int32_t interp);
int32_t lut3drs_apply_rgb48(const Lut3drsHandle *handle, uint16_t *buf, size_t len, int32_t interp);
int32_t lut3drs_apply_rgbaf32(const Lut3drsHandle *handle, float *buf, size_t len, int32_t interp);
int32_t lut3drs_write_cube(const Lut3drsHandle *handle, uint8_t *out_buf, size_t cap, size_t *out_len);

#ifdef __cplusplus
}
#endif

#endif /* LUT3DRS_H */
