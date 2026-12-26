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

/* ---------- Ring Buffer ---------- */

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

/* ---------- Danmaku Track & Collision Engine ---------- */

typedef struct LanDanmakuEngine LanDanmakuEngine;

typedef struct LanDanmakuInput {
    uint64_t id;
    uint32_t start_ms;
    uint32_t duration_ms;
    uint8_t mode;
    uint8_t weight;
    uint16_t _pad;
    uint32_t color_rgb;
    float font_px;
    float measured_width;
} LanDanmakuInput;

typedef struct LanDanmakuViewport {
    float width;
    float height;
    float line_height;
    float top_margin;
    float area_ratio;
    uint32_t density_limit;
    float speed_scale;
} LanDanmakuViewport;

typedef struct LanDanmakuPlacement {
    uint64_t id;
    float x;
    float y;
    float width;
    float height;
    uint32_t color_rgb;
    float alpha;
    uint8_t mode;
    uint8_t _pad[3];
} LanDanmakuPlacement;

int32_t lan_danmaku_create(LanDanmakuEngine **out_engine);

void lan_danmaku_destroy(LanDanmakuEngine *engine);

int32_t lan_danmaku_configure(
    LanDanmakuEngine *engine,
    const LanDanmakuViewport *viewport
);

int32_t lan_danmaku_load(
    LanDanmakuEngine *engine,
    const LanDanmakuInput *items,
    size_t count
);

int32_t lan_danmaku_seek(
    LanDanmakuEngine *engine,
    uint32_t playhead_ms
);

int32_t lan_danmaku_step(
    LanDanmakuEngine *engine,
    uint32_t playhead_ms,
    LanDanmakuPlacement *out_buf,
    size_t out_cap,
    size_t *out_count
);

/* ---------- Anti-Occlusion Mask Parser & Rasterizer ---------- */

typedef struct LanMaskDecoder LanMaskDecoder;

typedef enum LanMaskFormat {
    LAN_MASK_WEBMASK = 1,
    LAN_MASK_MOBMASK = 2,
} LanMaskFormat;

int32_t lan_mask_create(LanMaskDecoder **out_decoder);

void lan_mask_destroy(LanMaskDecoder *decoder);

int32_t lan_mask_load(
    LanMaskDecoder *decoder,
    uint32_t format,
    const uint8_t *data,
    size_t len
);

int32_t lan_mask_rasterize_at(
    LanMaskDecoder *decoder,
    uint32_t playhead_ms,
    uint32_t out_width,
    uint32_t out_height,
    uint8_t *out_alpha_r8,
    size_t out_len,
    uint8_t *out_has_mask
);

/* ---------- Live WebSocket Binary Codec ---------- */

typedef struct LanLivePacket {
    uint16_t proto_ver;
    uint16_t _pad;
    uint32_t op;
    uint32_t seq;
    uint32_t body_len;
    const uint8_t *body_ptr;
} LanLivePacket;

typedef struct LanLivePacketList {
    LanLivePacket *packets;
    size_t count;
    void *_arena_opaque;
} LanLivePacketList;

int32_t lan_live_encode(
    uint16_t proto_ver,
    uint32_t op,
    uint32_t seq,
    const uint8_t *body,
    size_t body_len,
    uint8_t *out_buf,
    size_t out_cap,
    size_t *out_len
);

int32_t lan_live_decode(
    const uint8_t *frame,
    size_t frame_len,
    LanLivePacketList *out_list
);

void lan_live_packet_list_free(LanLivePacketList *list);

#ifdef __cplusplus
}
#endif

#endif /* LAN_ZIG_CORE_H */
