#ifndef ISOS_FOUNDATION_H
#define ISOS_FOUNDATION_H
#include <stddef.h>
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
#define ISOS_FOUNDATION_ABI_VERSION 1u
#define ISOS_FOUNDATION_BUFFER_BYTES 65536u
typedef struct IsosClockSnapshot {
  uint64_t monotonic_ns;
  int64_t unix_timestamp_ns;
  uint32_t unix_available;
  uint32_t reserved;
} IsosClockSnapshot;
/* Caller owns all buffers. No Rust allocation crosses this ABI. */
uint32_t isos_foundation_abi_version(void);
/* 0 success; 1 invalid pointer or unavailable host clock. The reserved field is always zero. */
int32_t isos_foundation_clock_read(IsosClockSnapshot *out);
/* Request UTF-8 JSON <=65536 bytes. out_len is required. 0 JSON reply;
 * 1 invalid arguments; 2 output buffer below65536 (no operation executed);
 * 3 caught panic. Buffer-size errors set *out_len=65536. */
int32_t isos_foundation_call(const uint8_t *request, size_t request_len,
                           uint8_t *out, size_t out_capacity, size_t *out_len);
#ifdef __cplusplus
}
#endif
#endif
