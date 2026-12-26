use std::ptr::{self, NonNull};

use crate::error::{check_status, ZigError};
use crate::raw;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum MaskFormat {
    WebMask = raw::LAN_MASK_WEBMASK,
    MobMask = raw::LAN_MASK_MOBMASK,
}

pub struct MaskDecoder {
    ptr: NonNull<raw::LanMaskDecoder>,
}

// SAFETY: Each MaskDecoder uniquely owns its heap-allocated LanMaskDecoder and
// exposes mutation only through `&mut self`, so transferring ownership across
// threads is safe.
unsafe impl Send for MaskDecoder {}

impl MaskDecoder {
    pub fn new() -> Result<Self, ZigError> {
        let mut out_ptr: *mut raw::LanMaskDecoder = ptr::null_mut();
        // SAFETY: `out_ptr` is a valid writable pointer to a stack local.
        let code = unsafe { raw::lan_mask_create(&mut out_ptr) };
        check_status(code)?;
        let ptr = NonNull::new(out_ptr).ok_or(ZigError::OutOfMemory)?;
        Ok(Self { ptr })
    }

    pub fn load(&mut self, format: MaskFormat, data: &[u8]) -> Result<(), ZigError> {
        let data_ptr = if data.is_empty() {
            ptr::null()
        } else {
            data.as_ptr()
        };
        // SAFETY: `self.ptr` is uniquely owned and valid; `data_ptr` is valid for
        // `data.len()` bytes when non-empty (Zig does not dereference null when len == 0).
        let code =
            unsafe { raw::lan_mask_load(self.ptr.as_ptr(), format as u32, data_ptr, data.len()) };
        check_status(code)
    }

    pub fn rasterize_at(
        &mut self,
        playhead_ms: u32,
        out_width: u32,
        out_height: u32,
        out_alpha_r8: &mut [u8],
    ) -> Result<bool, ZigError> {
        if out_width == 0 || out_height == 0 {
            return Err(ZigError::InvalidArg);
        }
        if out_alpha_r8.is_empty() {
            return Err(ZigError::Capacity);
        }
        let mut has_mask: u8 = 0;
        // SAFETY: `self.ptr` is valid; `out_alpha_r8` is uniquely borrowed and writable
        // for `out_alpha_r8.len()` bytes; `has_mask` is a valid writable stack local.
        let code = unsafe {
            raw::lan_mask_rasterize_at(
                self.ptr.as_ptr(),
                playhead_ms,
                out_width,
                out_height,
                out_alpha_r8.as_mut_ptr(),
                out_alpha_r8.len(),
                &mut has_mask,
            )
        };
        check_status(code)?;
        Ok(has_mask != 0)
    }
}

impl Drop for MaskDecoder {
    fn drop(&mut self) {
        // SAFETY: `self.ptr` was allocated by `lan_mask_create` and is destroyed once here.
        unsafe { raw::lan_mask_destroy(self.ptr.as_ptr()) };
    }
}
