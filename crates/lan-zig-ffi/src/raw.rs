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
}
