use std::ptr;
use std::slice;

use crate::error::{check_status, ZigError};
use crate::raw;

const HEADER_LEN: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LivePacket {
    pub proto_ver: u16,
    pub op: u32,
    pub seq: u32,
    pub body: Vec<u8>,
}

pub struct LivePacketCodec;

struct RawPacketListGuard(raw::LanLivePacketList);

impl Drop for RawPacketListGuard {
    fn drop(&mut self) {
        // SAFETY: `self.0` was populated by `lan_live_decode` and is freed once here.
        unsafe { raw::lan_live_packet_list_free(&mut self.0) };
    }
}

impl LivePacketCodec {
    pub fn encode(proto_ver: u16, op: u32, seq: u32, body: &[u8]) -> Result<Vec<u8>, ZigError> {
        let total = HEADER_LEN
            .checked_add(body.len())
            .ok_or(ZigError::LimitExceeded)?;
        let mut out = vec![0u8; total];
        let written = Self::encode_into(proto_ver, op, seq, body, &mut out)?;
        out.truncate(written);
        Ok(out)
    }

    pub fn encode_into(
        proto_ver: u16,
        op: u32,
        seq: u32,
        body: &[u8],
        out: &mut [u8],
    ) -> Result<usize, ZigError> {
        let body_ptr = if body.is_empty() {
            ptr::null()
        } else {
            body.as_ptr()
        };
        let out_ptr = if out.is_empty() {
            ptr::null_mut()
        } else {
            out.as_mut_ptr()
        };
        let mut out_len: usize = 0;
        // SAFETY: `body_ptr` is valid for `body.len()` bytes when non-empty; `out_ptr` is
        // writable for `out.len()` bytes when non-empty; `out_len` is a valid stack local.
        let code = unsafe {
            raw::lan_live_encode(
                proto_ver,
                op,
                seq,
                body_ptr,
                body.len(),
                out_ptr,
                out.len(),
                &mut out_len,
            )
        };
        check_status(code)?;
        Ok(out_len)
    }

    pub fn decode(frame: &[u8]) -> Result<Vec<LivePacket>, ZigError> {
        let frame_ptr = if frame.is_empty() {
            ptr::null()
        } else {
            frame.as_ptr()
        };
        let mut guard = RawPacketListGuard(raw::LanLivePacketList::default());
        // SAFETY: `frame_ptr` is valid for `frame.len()` bytes when non-empty; `guard.0`
        // is a valid writable stack local whose Drop frees any arena allocated by Zig.
        let code = unsafe { raw::lan_live_decode(frame_ptr, frame.len(), &mut guard.0) };
        check_status(code)?;

        if guard.0.count == 0 || guard.0.packets.is_null() {
            return Ok(Vec::new());
        }

        // SAFETY: Zig returned `guard.0.count` initialized `LanLivePacket` entries owned
        // by `guard.0`, which outlives this slice.
        let raw_packets = unsafe { slice::from_raw_parts(guard.0.packets, guard.0.count) };
        let mut out = Vec::with_capacity(raw_packets.len());
        for pkt in raw_packets {
            let body = if pkt.body_len == 0 || pkt.body_ptr.is_null() {
                Vec::new()
            } else {
                // SAFETY: Each non-empty packet body points into `guard.0`'s arena and is
                // valid for `pkt.body_len` bytes until `guard` drops.
                unsafe { slice::from_raw_parts(pkt.body_ptr, pkt.body_len as usize) }.to_vec()
            };
            out.push(LivePacket {
                proto_ver: pkt.proto_ver,
                op: pkt.op,
                seq: pkt.seq,
                body,
            });
        }
        Ok(out)
    }
}
