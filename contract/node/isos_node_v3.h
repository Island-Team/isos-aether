#ifndef ISOS_NODE_V3_H
#define ISOS_NODE_V3_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Linux EOS observation/software media ABI. No command or actuator authority. */
#define ISOS_NODE_ABI_V3 3u
#define ISOS_NODE_V3_METADATA_MAX 65536u

typedef struct isos_node_v3_handle isos_node_v3_handle;

typedef struct {
  uint32_t abi_version;
  uint32_t struct_size;
  void *context;
  /* JSON {port,payload:{sample,width_px,height_px,encoding}} and raw RGB8/JPEG.
   * No payload.data field. Host validates and copies BOTH spans before return.
   * Metadata <= 64 KiB; complete sample <= admitted graph output byte bound.
   * Return 0 on acceptance; negative rejects. Spans are borrowed for this call. */
  int32_t (*emit_media)(void *context, const uint8_t *metadata, size_t metadata_length,
                        const uint8_t *data, size_t data_length);
  /* Sanitized UTF-8; never raw media, command payloads or credentials. */
  void (*log)(void *context, uint32_t level, const uint8_t *bytes, size_t length);
} isos_node_host_v3;

typedef struct {
  uint32_t abi_version;
  uint32_t struct_size;
  int32_t (*create)(const uint8_t *config, size_t length,
                    const isos_node_host_v3 *host, isos_node_v3_handle **out);
  int32_t (*start)(isos_node_v3_handle *node);
  /* Bounded JSON capture request; outputs use host.emit_media. */
  int32_t (*observe)(isos_node_v3_handle *node, const uint8_t *bytes, size_t length);
  /* JSON graph envelope with payload.data omitted; raw image is separate.
   * Both immutable spans remain valid only until this callback returns. */
  int32_t (*input)(isos_node_v3_handle *node, const uint8_t *metadata,
                   size_t metadata_length, const uint8_t *data, size_t data_length);
  /* 1 ready, 0 degraded, negative failed. */
  int32_t (*health)(isos_node_v3_handle *node);
  /* Zero confirms quiescence. Host callbacks must cease before return. */
  int32_t (*stop)(isos_node_v3_handle *node);
  void (*destroy)(isos_node_v3_handle *node);
} isos_node_api_v3;

/* Immutable table remains valid until dlclose. All callbacks are required.
 * Host serializes calls per instance. Invoke host callbacks synchronously on
 * that calling thread; plugin-created threads must not invoke host callbacks. */
const isos_node_api_v3 *isos_node_v3(void);

#ifdef __cplusplus
}
#endif

#endif
