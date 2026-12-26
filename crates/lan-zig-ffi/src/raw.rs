use std::ffi::c_void;

pub const LAN_MASK_WEBMASK: u32 = 1;
pub const LAN_MASK_MOBMASK: u32 = 2;

#[repr(C)]
pub struct LanRingBuffer {
    _private: [u8; 0],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LanRingStats {
    pub start_offset: u64,
    pub end_offset: u64,
    pub buffered_bytes: usize,
    pub capacity_bytes: usize,
    pub fill_ratio: f32,
}

#[repr(C)]
pub struct LanDanmakuEngine {
    _private: [u8; 0],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LanDanmakuInput {
    pub id: u64,
    pub start_ms: u32,
    pub duration_ms: u32,
    pub mode: u8,
    pub weight: u8,
    pub _pad: u16,
    pub color_rgb: u32,
    pub font_px: f32,
    pub measured_width: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LanDanmakuViewport {
    pub width: f32,
    pub height: f32,
    pub line_height: f32,
    pub top_margin: f32,
    pub area_ratio: f32,
    pub density_limit: u32,
    pub speed_scale: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LanDanmakuPlacement {
    pub id: u64,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub color_rgb: u32,
    pub alpha: f32,
    pub mode: u8,
    pub _pad: [u8; 3],
}

#[repr(C)]
pub struct LanMaskDecoder {
    _private: [u8; 0],
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct LanLivePacket {
    pub proto_ver: u16,
    pub _pad: u16,
    pub op: u32,
    pub seq: u32,
    pub body_len: u32,
    pub body_ptr: *const u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct LanLivePacketList {
    pub packets: *mut LanLivePacket,
    pub count: usize,
    pub _arena_opaque: *mut c_void,
}

impl Default for LanLivePacketList {
    fn default() -> Self {
        Self {
            packets: std::ptr::null_mut(),
            count: 0,
            _arena_opaque: std::ptr::null_mut(),
        }
    }
}

const _: () = {
    assert!(std::mem::size_of::<LanDanmakuInput>() == 32);
    assert!(std::mem::size_of::<LanDanmakuViewport>() == 28);
};

extern "C" {
    pub fn lan_ring_create(
        capacity: usize,
        initial_offset: u64,
        out_ring: *mut *mut LanRingBuffer,
    ) -> i32;

    pub fn lan_ring_destroy(ring: *mut LanRingBuffer);

    pub fn lan_ring_write(
        ring: *mut LanRingBuffer,
        offset: u64,
        data: *const u8,
        len: usize,
        out_written: *mut usize,
    ) -> i32;

    pub fn lan_ring_read_at(
        ring: *const LanRingBuffer,
        offset: u64,
        dst: *mut u8,
        dst_len: usize,
        out_read: *mut usize,
    ) -> i32;

    pub fn lan_ring_seek_reset(ring: *mut LanRingBuffer, new_offset: u64) -> i32;

    pub fn lan_ring_stats(ring: *const LanRingBuffer, out_stats: *mut LanRingStats) -> i32;

    pub fn lan_danmaku_create(out_engine: *mut *mut LanDanmakuEngine) -> i32;

    pub fn lan_danmaku_destroy(engine: *mut LanDanmakuEngine);

    pub fn lan_danmaku_configure(
        engine: *mut LanDanmakuEngine,
        viewport: *const LanDanmakuViewport,
    ) -> i32;

    pub fn lan_danmaku_load(
        engine: *mut LanDanmakuEngine,
        items: *const LanDanmakuInput,
        count: usize,
    ) -> i32;

    pub fn lan_danmaku_seek(engine: *mut LanDanmakuEngine, playhead_ms: u32) -> i32;

    pub fn lan_danmaku_step(
        engine: *mut LanDanmakuEngine,
        playhead_ms: u32,
        out_buf: *mut LanDanmakuPlacement,
        out_cap: usize,
        out_count: *mut usize,
    ) -> i32;

    pub fn lan_mask_create(out_decoder: *mut *mut LanMaskDecoder) -> i32;

    pub fn lan_mask_destroy(decoder: *mut LanMaskDecoder);

    pub fn lan_mask_load(
        decoder: *mut LanMaskDecoder,
        format: u32,
        data: *const u8,
        len: usize,
    ) -> i32;

    pub fn lan_mask_rasterize_at(
        decoder: *mut LanMaskDecoder,
        playhead_ms: u32,
        out_width: u32,
        out_height: u32,
        out_alpha_r8: *mut u8,
        out_len: usize,
        out_has_mask: *mut u8,
    ) -> i32;

    pub fn lan_live_encode(
        proto_ver: u16,
        op: u32,
        seq: u32,
        body: *const u8,
        body_len: usize,
        out_buf: *mut u8,
        out_cap: usize,
        out_len: *mut usize,
    ) -> i32;

    pub fn lan_live_decode(
        frame: *const u8,
        frame_len: usize,
        out_list: *mut LanLivePacketList,
    ) -> i32;

    pub fn lan_live_packet_list_free(list: *mut LanLivePacketList);
}
