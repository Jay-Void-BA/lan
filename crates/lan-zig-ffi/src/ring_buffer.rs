use std::ptr::{self, NonNull};

use crate::error::{check_status, ZigError};
use crate::raw;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RingStats {
    pub start_offset: u64,
    pub end_offset: u64,
    pub buffered_bytes: usize,
    pub capacity_bytes: usize,
    pub fill_ratio: f32,
}

pub struct MediaRingBuffer {
    ptr: NonNull<raw::LanRingBuffer>,
}

// SAFETY: Each MediaRingBuffer uniquely owns its heap-allocated LanRingBuffer and
// exposes mutation only through `&mut self`, so transferring ownership across
// threads is safe.
unsafe impl Send for MediaRingBuffer {}

impl MediaRingBuffer {
    pub fn new(capacity: usize, initial_offset: u64) -> Result<Self, ZigError> {
        let mut out_ptr: *mut raw::LanRingBuffer = ptr::null_mut();
        // SAFETY: `out_ptr` is a valid writable pointer to a stack local.
        let code = unsafe { raw::lan_ring_create(capacity, initial_offset, &mut out_ptr) };
        check_status(code)?;
        let ptr = NonNull::new(out_ptr).ok_or(ZigError::OutOfMemory)?;
        Ok(Self { ptr })
    }

    pub fn write(&mut self, offset: u64, data: &[u8]) -> Result<usize, ZigError> {
        let mut written: usize = 0;
        let data_ptr = if data.is_empty() {
            ptr::null()
        } else {
            data.as_ptr()
        };
        // SAFETY: `self.ptr` is uniquely owned and valid; `data_ptr` is valid for
        // `data.len()` bytes when non-empty (and Zig does not dereference null when
        // `len == 0`); `written` is a valid writable stack local.
        let code = unsafe {
            raw::lan_ring_write(self.ptr.as_ptr(), offset, data_ptr, data.len(), &mut written)
        };
        check_status(code)?;
        Ok(written)
    }

    pub fn read_at(&self, offset: u64, dst: &mut [u8]) -> Result<usize, ZigError> {
        let mut read: usize = 0;
        let dst_ptr = if dst.is_empty() {
            ptr::null_mut()
        } else {
            dst.as_mut_ptr()
        };
        // SAFETY: `self.ptr` is valid for shared read access; `dst_ptr` is uniquely
        // borrowed and writable for `dst.len()` bytes when non-empty (and Zig does
        // not dereference null when `dst_len == 0`); `read` is a valid writable
        // stack local.
        let code = unsafe {
            raw::lan_ring_read_at(
                self.ptr.as_ptr().cast_const(),
                offset,
                dst_ptr,
                dst.len(),
                &mut read,
            )
        };
        check_status(code)?;
        Ok(read)
    }

    pub fn seek_reset(&mut self, new_offset: u64) -> Result<(), ZigError> {
        // SAFETY: `self.ptr` is uniquely owned and valid.
        let code = unsafe { raw::lan_ring_seek_reset(self.ptr.as_ptr(), new_offset) };
        check_status(code)
    }

    pub fn stats(&self) -> Result<RingStats, ZigError> {
        let mut raw_stats = raw::LanRingStats::default();
        // SAFETY: `self.ptr` is valid for shared read access and `raw_stats` is a
        // valid writable stack local matching `LanRingStats`.
        let code = unsafe { raw::lan_ring_stats(self.ptr.as_ptr().cast_const(), &mut raw_stats) };
        check_status(code)?;
        Ok(RingStats {
            start_offset: raw_stats.start_offset,
            end_offset: raw_stats.end_offset,
            buffered_bytes: raw_stats.buffered_bytes,
            capacity_bytes: raw_stats.capacity_bytes,
            fill_ratio: raw_stats.fill_ratio,
        })
    }
}

impl Drop for MediaRingBuffer {
    fn drop(&mut self) {
        // SAFETY: `self.ptr` was allocated by `lan_ring_create` and is destroyed once here.
        unsafe { raw::lan_ring_destroy(self.ptr.as_ptr()) };
    }
}
