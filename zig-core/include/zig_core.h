#ifndef LAN_ZIG_CORE_H
#define LAN_ZIG_CORE_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef enum LanStatus {
    LAN_OK = 0,
    LAN_ERR_INVALID_ARG = -1,
    LAN_ERR_OUT_OF_RANGE = -2,
    LAN_ERR_CORRUPT_DATA = -3,
    LAN_ERR_LIMIT_EXCEEDED = -4,
    LAN_ERR_OUT_OF_MEMORY = -5,
    LAN_ERR_CAPACITY = -6,
} LanStatus;

typedef struct LanRingBuffer LanRingBuffer;

typedef struct LanRingStats {
    uint64_t start_offset;
    uint64_t end_offset;
    size_t buffered_bytes;
    size_t capacity_bytes;
    float fill_ratio;
} LanRingStats;

int32_t lan_ring_create(
    size_t capacity,
    uint64_t initial_offset,
    LanRingBuffer **out_ring
);

void lan_ring_destroy(LanRingBuffer *ring);

int32_t lan_ring_write(
    LanRingBuffer *ring,
    uint64_t offset,
    const uint8_t *data,
    size_t len,
    size_t *out_written
);

int32_t lan_ring_read_at(
    const LanRingBuffer *ring,
    uint64_t offset,
    uint8_t *dst,
    size_t dst_len,
    size_t *out_read
);

int32_t lan_ring_seek_reset(
    LanRingBuffer *ring,
    uint64_t new_offset
);

int32_t lan_ring_stats(
    const LanRingBuffer *ring,
    LanRingStats *out_stats
);

#ifdef __cplusplus
}
#endif

#endif /* LAN_ZIG_CORE_H */
