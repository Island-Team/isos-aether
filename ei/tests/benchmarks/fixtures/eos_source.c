#define _GNU_SOURCE
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

#include "isos_node_v1.h"
#ifndef FIXTURE_ROOT
#error FIXTURE_ROOT is required
#endif
struct isos_node_handle {
  const isos_node_host_v1* host;
  char id[64];
  char* frame;
  size_t size;
  uint64_t count, success, first_ns, last_ns;
};
static uint64_t clock_ns(clockid_t domain) {
  struct timespec value;
  clock_gettime(domain, &value);
  return (uint64_t)value.tv_sec * 1000000000 + value.tv_nsec;
}
static int32_t create(const uint8_t* config, size_t length, const isos_node_host_v1* host,
                      isos_node_handle** out) {
  char* text = malloc(length + 1);
  if (!text) return -1;
  memcpy(text, config, length);
  text[length] = 0;
  char* at = strstr(text, "\"path\":\"");
  if (!at) {
    free(text);
    return -1;
  }
  at += 8;
  char* end = strchr(at, '"');
  if (!end) {
    free(text);
    return -1;
  }
  *end = 0;
  char* id = strrchr(at, '/');
  if (!id || strlen(id + 1) >= 64) {
    free(text);
    return -1;
  }
  isos_node_handle* node = calloc(1, sizeof(*node));
  if (!node) {
    free(text);
    return -1;
  }
  node->host = host;
  strcpy(node->id, id + 1);
  free(text);
  char path[1024];
  snprintf(path, sizeof(path), "%s/%s.frame.json", FIXTURE_ROOT, node->id);
  FILE* file = fopen(path, "rb");
  if (!file) {
    free(node);
    return -1;
  }
  fseek(file, 0, SEEK_END);
  long size = ftell(file);
  rewind(file);
  if (size <= 0 || size > 65536) {
    fclose(file);
    free(node);
    return -1;
  }
  node->size = (size_t)size;
  node->frame = malloc(node->size + 1);
  if (!node->frame || fread(node->frame, 1, node->size, file) != node->size) {
    fclose(file);
    free(node->frame);
    free(node);
    return -1;
  }
  fclose(file);
  node->frame[node->size] = 0;
  *out = node;
  return 0;
}
static int32_t start(isos_node_handle* node) { return node ? 0 : -1; }
static void stamp(char* frame, const char* key, uint64_t value) {
  char* at = strstr(frame, key);
  char buffer[21];
  /* Twenty-column JSON integers are space padded, never zero padded. */
  snprintf(buffer, sizeof(buffer), "%20llu", (unsigned long long)value);
  if (at) memcpy(at + strlen(key), buffer, 20);
}
static int32_t input(isos_node_handle* node, const uint8_t* bytes, size_t size) {
  (void)bytes;
  (void)size;
  if (access(FIXTURE_ROOT "/enable", F_OK)) return 0;
  if (!access(FIXTURE_ROOT "/fail", F_OK)) return -1;
  uint64_t now = clock_ns(CLOCK_MONOTONIC);
  stamp(node->frame, "\"source_time_ns\":", now);
  stamp(node->frame, "\"source_unix_ns\":", clock_ns(CLOCK_REALTIME));
  stamp(node->frame, "\"sequence\":", ++node->count);
  if (!node->first_ns) node->first_ns = now;
  node->last_ns = now;
  int32_t result = node->host->emit(node->host->context, (const uint8_t*)node->frame, node->size);
  if (!result) node->success++;
  return result;
}
static int32_t health(isos_node_handle* node) { return node ? 1 : -1; }
static int32_t stop(isos_node_handle* node) {
  char path[1024];
  snprintf(path, sizeof(path), "%s/%s.report.json", FIXTURE_ROOT, node->id);
  FILE* file = fopen(path, "w");
  if (!file) return -1;
  fprintf(file, "{\"count\":%llu,\"successful\":%llu,\"first_ns\":%llu,\"last_ns\":%llu}",
          (unsigned long long)node->count, (unsigned long long)node->success,
          (unsigned long long)node->first_ns, (unsigned long long)node->last_ns);
  return fclose(file) ? -1 : 0;
}
static void destroy(isos_node_handle* node) {
  free(node->frame);
  free(node);
}
static const isos_node_api_v1 api = {
    1, sizeof(isos_node_api_v1), create, start, input, health, stop, destroy};
const isos_node_api_v1* isos_node_v1(void) { return &api; }
