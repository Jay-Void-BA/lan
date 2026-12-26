use std::ptr::{self, NonNull};

use crate::error::{check_status, ZigError};
use crate::raw;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DanmakuInput {
    pub id: u64,
    pub start_ms: u32,
    pub duration_ms: u32,
    pub mode: u8,
    pub weight: u8,
    pub color_rgb: u32,
    pub font_px: f32,
    pub measured_width: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DanmakuViewport {
    pub width: f32,
    pub height: f32,
    pub line_height: f32,
    pub top_margin: f32,
    pub area_ratio: f32,
    pub density_limit: u32,
    pub speed_scale: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DanmakuPlacement {
    pub id: u64,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub color_rgb: u32,
    pub alpha: f32,
    pub mode: u8,
}

impl From<raw::LanDanmakuPlacement> for DanmakuPlacement {
    fn from(raw_item: raw::LanDanmakuPlacement) -> Self {
        Self {
            id: raw_item.id,
            x: raw_item.x,
            y: raw_item.y,
            width: raw_item.width,
            height: raw_item.height,
            color_rgb: raw_item.color_rgb,
            alpha: raw_item.alpha,
            mode: raw_item.mode,
        }
    }
}

pub struct DanmakuEngine {
    ptr: NonNull<raw::LanDanmakuEngine>,
    input_scratch: Vec<raw::LanDanmakuInput>,
    output_scratch: Vec<raw::LanDanmakuPlacement>,
}

// SAFETY: Each DanmakuEngine uniquely owns its heap-allocated LanDanmakuEngine
// and exposes mutation only through `&mut self`, so transferring ownership across
// threads is safe.
unsafe impl Send for DanmakuEngine {}

impl DanmakuEngine {
    pub fn new() -> Result<Self, ZigError> {
        let mut out_ptr: *mut raw::LanDanmakuEngine = ptr::null_mut();
        // SAFETY: `out_ptr` is a valid writable pointer to a stack local.
        let code = unsafe { raw::lan_danmaku_create(&mut out_ptr) };
        check_status(code)?;
        let ptr = NonNull::new(out_ptr).ok_or(ZigError::OutOfMemory)?;
        Ok(Self {
            ptr,
            input_scratch: Vec::new(),
            output_scratch: vec![raw::LanDanmakuPlacement::default(); 256],
        })
    }

    pub fn configure(&mut self, viewport: DanmakuViewport) -> Result<(), ZigError> {
        let raw_vp = raw::LanDanmakuViewport {
            width: viewport.width,
            height: viewport.height,
            line_height: viewport.line_height,
            top_margin: viewport.top_margin,
            area_ratio: viewport.area_ratio,
            density_limit: viewport.density_limit,
            speed_scale: viewport.speed_scale,
        };
        // SAFETY: `self.ptr` is uniquely owned and valid; `raw_vp` lives for the call.
        let code = unsafe { raw::lan_danmaku_configure(self.ptr.as_ptr(), &raw_vp) };
        check_status(code)?;
        if viewport.density_limit > 0 {
            let cap = (viewport.density_limit as usize)
                .min(16_384)
                .max(self.output_scratch.len());
            self.output_scratch
                .resize(cap, raw::LanDanmakuPlacement::default());
        }
        Ok(())
    }

    pub fn load(&mut self, items: &[DanmakuInput]) -> Result<(), ZigError> {
        self.input_scratch.clear();
        self.input_scratch.reserve(items.len());
        for item in items {
            self.input_scratch.push(raw::LanDanmakuInput {
                id: item.id,
                start_ms: item.start_ms,
                duration_ms: item.duration_ms,
                mode: item.mode,
                weight: item.weight,
                _pad: 0,
                color_rgb: item.color_rgb,
                font_px: item.font_px,
                measured_width: item.measured_width,
            });
        }

        let ptr = if self.input_scratch.is_empty() {
            ptr::null()
        } else {
            self.input_scratch.as_ptr()
        };
        // SAFETY: `self.ptr` is valid; `ptr` points to `self.input_scratch.len()`
        // initialized items when non-empty (Zig does not dereference null when count == 0).
        let code =
            unsafe { raw::lan_danmaku_load(self.ptr.as_ptr(), ptr, self.input_scratch.len()) };
        check_status(code)
    }

    pub fn seek(&mut self, playhead_ms: u32) -> Result<(), ZigError> {
        // SAFETY: `self.ptr` is uniquely owned and valid.
        let code = unsafe { raw::lan_danmaku_seek(self.ptr.as_ptr(), playhead_ms) };
        check_status(code)
    }

    pub fn step_into(
        &mut self,
        playhead_ms: u32,
        out: &mut [DanmakuPlacement],
    ) -> Result<usize, ZigError> {
        if out.is_empty() {
            let mut count: usize = 0;
            // SAFETY: `self.ptr` is valid; Zig ignores `out_buf` when `out_cap == 0`.
            let code = unsafe {
                raw::lan_danmaku_step(self.ptr.as_ptr(), playhead_ms, ptr::null_mut(), 0, &mut count)
            };
            check_status(code)?;
            return Ok(count);
        }

        if self.output_scratch.len() < out.len() {
            self.output_scratch
                .resize(out.len(), raw::LanDanmakuPlacement::default());
        }
        let mut count: usize = 0;
        // SAFETY: `self.ptr` is valid; `self.output_scratch` has capacity for `out.len()`
        // elements; `count` is a valid writable stack local.
        let code = unsafe {
            raw::lan_danmaku_step(
                self.ptr.as_ptr(),
                playhead_ms,
                self.output_scratch.as_mut_ptr(),
                out.len(),
                &mut count,
            )
        };
        check_status(code)?;
        let n = count.min(out.len());
        for (dst, src) in out[..n].iter_mut().zip(&self.output_scratch[..n]) {
            *dst = DanmakuPlacement::from(*src);
        }
        Ok(n)
    }

    pub fn step(&mut self, playhead_ms: u32) -> Result<Vec<DanmakuPlacement>, ZigError> {
        let mut count: usize = 0;
        // SAFETY: `self.ptr` is valid; `self.output_scratch` is writable for its length.
        let code = unsafe {
            raw::lan_danmaku_step(
                self.ptr.as_ptr(),
                playhead_ms,
                self.output_scratch.as_mut_ptr(),
                self.output_scratch.len(),
                &mut count,
            )
        };
        check_status(code)?;

        // Grow and re-emit deterministically at the same playhead if the buffer filled up.
        while count == self.output_scratch.len() && self.output_scratch.len() < 16_384 {
            let new_len = (self.output_scratch.len() * 2).min(16_384);
            self.output_scratch
                .resize(new_len, raw::LanDanmakuPlacement::default());
            // SAFETY: `self.ptr` is valid; `self.output_scratch` is writable for `new_len`.
            let retry_code = unsafe {
                raw::lan_danmaku_step(
                    self.ptr.as_ptr(),
                    playhead_ms,
                    self.output_scratch.as_mut_ptr(),
                    self.output_scratch.len(),
                    &mut count,
                )
            };
            check_status(retry_code)?;
        }

        let n = count.min(self.output_scratch.len());
        Ok(self.output_scratch[..n]
            .iter()
            .copied()
            .map(DanmakuPlacement::from)
            .collect())
    }
}

impl Drop for DanmakuEngine {
    fn drop(&mut self) {
        // SAFETY: `self.ptr` was allocated by `lan_danmaku_create` and is destroyed once here.
        unsafe { raw::lan_danmaku_destroy(self.ptr.as_ptr()) };
    }
}
