use lan_zig_ffi::{
    DanmakuEngine, DanmakuInput, DanmakuPlacement, DanmakuViewport, LivePacketCodec, MaskDecoder,
    MaskFormat, MediaRingBuffer, ZigError,
};

fn assert_send<T: Send>() {}

// ---------- Ring Buffer Tests ----------

#[test]
fn roundtrip_write_read_and_stats() {
    assert_send::<MediaRingBuffer>();

    let mut ring = MediaRingBuffer::new(16, 100).expect("create ring buffer");
    assert_eq!(ring.write(100, b"hello ").expect("write first"), 6);
    assert_eq!(ring.write(106, b"world").expect("write second"), 5);

    let stats = ring.stats().expect("stats");
    assert_eq!(stats.start_offset, 100);
    assert_eq!(stats.end_offset, 111);
    assert_eq!(stats.buffered_bytes, 11);
    assert_eq!(stats.capacity_bytes, 16);
    assert!((stats.fill_ratio - (11.0_f32 / 16.0_f32)).abs() < 1e-6);

    let mut buf = [0u8; 16];
    let n = ring.read_at(100, &mut buf).expect("read all");
    assert_eq!(n, 11);
    assert_eq!(&buf[..n], b"hello world");

    let partial = ring.read_at(106, &mut buf[..5]).expect("read partial");
    assert_eq!(partial, 5);
    assert_eq!(&buf[..partial], b"world");

    let eof = ring.read_at(111, &mut buf).expect("read at end_offset");
    assert_eq!(eof, 0);

    assert_eq!(ring.write(111, b"").expect("empty write at end"), 0);
    assert_eq!(ring.read_at(105, &mut []).expect("empty read"), 0);
}

#[test]
fn wrap_around_eviction_and_oversize_write() {
    let mut ring = MediaRingBuffer::new(8, 0).expect("create ring buffer");

    assert_eq!(ring.write(0, b"abcde").expect("write 5"), 5);
    assert_eq!(ring.write(5, b"fghijk").expect("write 6 wrap"), 6);

    let stats = ring.stats().expect("stats after wrap");
    assert_eq!(stats.start_offset, 3);
    assert_eq!(stats.end_offset, 11);
    assert_eq!(stats.buffered_bytes, 8);
    assert!((stats.fill_ratio - 1.0_f32).abs() < 1e-6);

    let mut out = [0u8; 8];
    let n = ring.read_at(3, &mut out).expect("read retained");
    assert_eq!(n, 8);
    assert_eq!(&out[..n], b"defghijk");

    assert_eq!(ring.read_at(2, &mut out[..1]), Err(ZigError::OutOfRange));

    // Writing more than capacity keeps only the trailing `capacity` bytes.
    assert_eq!(ring.write(11, b"0123456789AB").expect("oversize write"), 12);
    let stats = ring.stats().expect("stats after oversize");
    assert_eq!(stats.start_offset, 15);
    assert_eq!(stats.end_offset, 23);
    assert_eq!(stats.buffered_bytes, 8);

    let n = ring.read_at(15, &mut out).expect("read trailing");
    assert_eq!(n, 8);
    assert_eq!(&out[..n], b"456789AB");
}

#[test]
fn seek_reset_clears_buffer_and_moves_offset() {
    let mut ring = MediaRingBuffer::new(8, 0).expect("create ring buffer");
    assert_eq!(ring.write(0, b"123456").expect("initial write"), 6);

    ring.seek_reset(2048).expect("seek reset");
    let stats = ring.stats().expect("stats after reset");
    assert_eq!(stats.start_offset, 2048);
    assert_eq!(stats.end_offset, 2048);
    assert_eq!(stats.buffered_bytes, 0);
    assert!((stats.fill_ratio - 0.0_f32).abs() < 1e-6);

    let mut out = [0u8; 8];
    assert_eq!(ring.read_at(0, &mut out[..1]), Err(ZigError::OutOfRange));
    assert_eq!(ring.write(2047, b"x"), Err(ZigError::OutOfRange));

    assert_eq!(ring.write(2048, b"seek").expect("write after reset"), 4);
    let n = ring.read_at(2048, &mut out).expect("read after reset");
    assert_eq!(n, 4);
    assert_eq!(&out[..n], b"seek");
}

#[test]
fn zero_capacity_returns_invalid_arg() {
    let err = MediaRingBuffer::new(0, 0).err();
    assert_eq!(err, Some(ZigError::InvalidArg));
}

#[test]
fn out_of_range_errors_for_gaps_and_evicted_offsets() {
    let mut ring = MediaRingBuffer::new(8, 10).expect("create ring buffer");
    assert_eq!(ring.write(10, b"abcd").expect("write 4"), 4);

    // Non-contiguous future gap write is rejected.
    assert_eq!(ring.write(15, b"z"), Err(ZigError::OutOfRange));

    let mut out = [0u8; 4];
    // Future read past end_offset and read before start_offset are rejected.
    assert_eq!(ring.read_at(15, &mut out[..1]), Err(ZigError::OutOfRange));
    assert_eq!(ring.read_at(9, &mut out[..1]), Err(ZigError::OutOfRange));

    // Advance past capacity to evict bytes [10, 14).
    assert_eq!(ring.write(14, b"efghijkl").expect("write 8"), 8);
    assert_eq!(ring.read_at(10, &mut out[..1]), Err(ZigError::OutOfRange));
    assert_eq!(ring.write(10, b"abcd"), Err(ZigError::OutOfRange));
}

// ---------- Danmaku Engine Tests ----------

fn default_viewport() -> DanmakuViewport {
    DanmakuViewport {
        width: 800.0,
        height: 400.0,
        line_height: 40.0,
        top_margin: 10.0,
        area_ratio: 1.0,
        density_limit: 0,
        speed_scale: 1.0,
    }
}

fn find_placement(items: &[DanmakuPlacement], id: u64) -> Option<DanmakuPlacement> {
    items.iter().copied().find(|p| p.id == id)
}

#[test]
fn danmaku_engine_validation_collision_density_and_seek() {
    assert_send::<DanmakuEngine>();

    let mut engine = DanmakuEngine::new().expect("create danmaku engine");
    let mut bad_vp = default_viewport();
    bad_vp.area_ratio = 1.2;
    assert_eq!(engine.configure(bad_vp), Err(ZigError::InvalidArg));

    bad_vp = default_viewport();
    bad_vp.speed_scale = f32::NAN;
    assert_eq!(engine.configure(bad_vp), Err(ZigError::InvalidArg));

    engine
        .configure(default_viewport())
        .expect("configure viewport");

    let items = [
        DanmakuInput {
            id: 1,
            start_ms: 0,
            duration_ms: 4000,
            mode: 1,
            weight: 5,
            color_rgb: 0xFF_FF_FF,
            font_px: 24.0,
            measured_width: 100.0,
        },
        DanmakuInput {
            id: 2,
            start_ms: 200,
            duration_ms: 4000,
            mode: 1,
            weight: 5,
            color_rgb: 0xFF_FF_FF,
            font_px: 24.0,
            measured_width: 100.0,
        },
        DanmakuInput {
            id: 3,
            start_ms: 1000,
            duration_ms: 4000,
            mode: 1,
            weight: 6,
            color_rgb: 0xFF_FF_FF,
            font_px: 24.0,
            measured_width: 400.0,
        },
        DanmakuInput {
            id: 4,
            start_ms: 1000,
            duration_ms: 4000,
            mode: 1,
            weight: 5,
            color_rgb: 0xFF_FF_FF,
            font_px: 24.0,
            measured_width: 40.0,
        },
        DanmakuInput {
            id: 10,
            start_ms: 500,
            duration_ms: 2000,
            mode: 5,
            weight: 7,
            color_rgb: 0xFF_00_00,
            font_px: 24.0,
            measured_width: 200.0,
        },
        DanmakuInput {
            id: 20,
            start_ms: 500,
            duration_ms: 2000,
            mode: 4,
            weight: 4,
            color_rgb: 0x00_FF_00,
            font_px: 24.0,
            measured_width: 160.0,
        },
    ];
    engine.load(&items).expect("load danmaku");

    let first_pass = engine.step(1000).expect("step at 1000");
    assert_eq!(first_pass.len(), 6);
    assert!((find_placement(&first_pass, 1).unwrap().y - 10.0).abs() < 1e-4);
    assert!((find_placement(&first_pass, 2).unwrap().y - 50.0).abs() < 1e-4);
    assert!((find_placement(&first_pass, 3).unwrap().y - 90.0).abs() < 1e-4);
    assert!((find_placement(&first_pass, 4).unwrap().y - 10.0).abs() < 1e-4);
    assert!((find_placement(&first_pass, 10).unwrap().x - 300.0).abs() < 1e-4);
    assert!((find_placement(&first_pass, 20).unwrap().x - 320.0).abs() < 1e-4);
    assert!((find_placement(&first_pass, 20).unwrap().y - 360.0).abs() < 1e-4);

    // Advance then seek back via step and explicit seek; both must match first_pass.
    let _ = engine.step(4000).expect("step forward");
    let implicit_back = engine.step(1000).expect("implicit back seek");
    assert_eq!(implicit_back, first_pass);

    engine.seek(1000).expect("explicit seek");
    let mut explicit_buf = [DanmakuPlacement {
        id: 0,
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
        color_rgb: 0,
        alpha: 0.0,
        mode: 0,
    }; 8];
    let n = engine
        .step_into(1000, &mut explicit_buf)
        .expect("step_into after seek");
    assert_eq!(&explicit_buf[..n], first_pass.as_slice());

    // Density limit keeps higher weights.
    let mut capped = default_viewport();
    capped.density_limit = 2;
    engine.configure(capped).expect("configure capped");
    engine.load(&items).expect("reload capped");
    let limited = engine.step(1000).expect("step capped");
    assert_eq!(limited.len(), 2);
    assert!(find_placement(&limited, 10).is_some());
    assert!(find_placement(&limited, 3).is_some());
}

// ---------- Mask Decoder & Live Codec Helpers ----------

fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = if (crc & 1) != 0 { 0xEDB8_8320 } else { 0 };
            crc = (crc >> 1) ^ mask;
        }
    }
    !crc
}

fn adler32(bytes: &[u8]) -> u32 {
    const MOD: u32 = 65521;
    let mut s1: u32 = 1;
    let mut s2: u32 = 0;
    for &b in bytes {
        s1 = (s1 + u32::from(b)) % MOD;
        s2 = (s2 + s1) % MOD;
    }
    (s2 << 16) | s1
}

fn write_stored_deflate(payload: &[u8], out: &mut Vec<u8>) {
    if payload.is_empty() {
        out.extend_from_slice(&[0x01, 0x00, 0x00, 0xFF, 0xFF]);
        return;
    }
    let chunks: Vec<&[u8]> = payload.chunks(65535).collect();
    for (idx, chunk) in chunks.iter().enumerate() {
        let is_final = u8::from(idx + 1 == chunks.len());
        let len = chunk.len() as u16;
        out.push(is_final);
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(chunk);
    }
}

fn gzip_stored(payload: &[u8]) -> Vec<u8> {
    let mut out = vec![0x1F, 0x8B, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF];
    write_stored_deflate(payload, &mut out);
    out.extend_from_slice(&crc32_ieee(payload).to_le_bytes());
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out
}

fn zlib_stored(payload: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    write_stored_deflate(payload, &mut out);
    out.extend_from_slice(&adler32(payload).to_be_bytes());
    out
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = if chunk.len() > 1 {
            u32::from(chunk[1])
        } else {
            0
        };
        let b2 = if chunk.len() > 2 {
            u32::from(chunk[2])
        } else {
            0
        };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn build_webmask(svg_payload: &[u8], time_ms: u32) -> Vec<u8> {
    let mut chunk = Vec::with_capacity(12 + svg_payload.len());
    chunk.extend_from_slice(&(svg_payload.len() as u32).to_be_bytes());
    chunk.extend_from_slice(&0u32.to_be_bytes());
    chunk.extend_from_slice(&time_ms.to_be_bytes());
    chunk.extend_from_slice(svg_payload);
    let gz = gzip_stored(&chunk);

    let mut file = Vec::with_capacity(32 + gz.len());
    file.extend_from_slice(b"MASK");
    file.extend_from_slice(&1u32.to_be_bytes());
    file.extend_from_slice(&0u32.to_be_bytes());
    file.extend_from_slice(&1u32.to_be_bytes());
    file.extend_from_slice(&u64::from(time_ms).to_be_bytes());
    file.extend_from_slice(&32u64.to_be_bytes());
    file.extend_from_slice(&gz);
    file
}

// ---------- Mask Decoder Tests ----------

#[test]
fn mask_decoder_webmask_svg_base64_mobmask_and_errors() {
    assert_send::<MaskDecoder>();

    let mut decoder = MaskDecoder::new().expect("create mask decoder");

    // Raw SVG webmask with even-odd cutout inversion.
    let svg = br#"<svg viewBox="0 0 100 100"><path fill-rule="evenodd" d="M0,0 H100 V100 H0 Z M30,30 H70 V70 H30 Z"/></svg>"#;
    let webmask = build_webmask(svg, 100);
    decoder
        .load(MaskFormat::WebMask, &webmask)
        .expect("load webmask");

    let mut out = [0u8; 100];
    assert!(!decoder
        .rasterize_at(50, 10, 10, &mut out)
        .expect("before first frame"));
    assert!(decoder
        .rasterize_at(100, 10, 10, &mut out)
        .expect("at first frame"));
    assert_eq!(out[0], 0x00); // outer clear
    assert_eq!(out[5 * 10 + 5], 0xFF); // inner hole occluded

    // data:image/svg+xml;base64, payload.
    let uri = format!("data:image/svg+xml;base64,{}", base64_encode(svg));
    let b64_mask = build_webmask(uri.as_bytes(), 0);
    decoder
        .load(MaskFormat::WebMask, &b64_mask)
        .expect("load base64 webmask");
    assert!(decoder
        .rasterize_at(0, 10, 10, &mut out)
        .expect("rasterize base64"));
    assert_eq!(out[0], 0x00);
    assert_eq!(out[5 * 10 + 5], 0xFF);

    // .mobmask 1bpp MSB-first unpack with nearest-neighbor scaling.
    let mut mob = Vec::new();
    mob.extend_from_slice(b"MASK");
    mob.extend_from_slice(&1u32.to_be_bytes());
    mob.extend_from_slice(&4u16.to_be_bytes());
    mob.extend_from_slice(&2u16.to_be_bytes());
    mob.extend_from_slice(&1u32.to_be_bytes());
    mob.extend_from_slice(&200u32.to_be_bytes());
    mob.push(0xA5); // 1010 / 0101
    decoder
        .load(MaskFormat::MobMask, &mob)
        .expect("load mobmask");

    let mut mob_out = [0u8; 32];
    assert!(decoder
        .rasterize_at(200, 8, 4, &mut mob_out)
        .expect("rasterize mobmask"));
    assert_eq!(mob_out[0], 0xFF);
    assert_eq!(mob_out[2], 0x00);
    assert_eq!(mob_out[2 * 8], 0x00);
    assert_eq!(mob_out[2 * 8 + 2], 0xFF);

    // Invalid magic and chunk count overflow.
    let bad_magic = b"NOPE\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00\x00";
    assert_eq!(
        decoder.load(MaskFormat::WebMask, bad_magic),
        Err(ZigError::CorruptData)
    );

    let mut too_many = Vec::new();
    too_many.extend_from_slice(b"MASK");
    too_many.extend_from_slice(&1u32.to_be_bytes());
    too_many.extend_from_slice(&0u32.to_be_bytes());
    too_many.extend_from_slice(&20_001u32.to_be_bytes());
    assert_eq!(
        decoder.load(MaskFormat::WebMask, &too_many),
        Err(ZigError::LimitExceeded)
    );
}

// ---------- Live WebSocket Binary Codec Tests ----------

#[test]
fn live_codec_roundtrip_zlib_batch_limits_and_corrupt_sibling() {
    let payload = br#"{"cmd":"DANMU_MSG"}"#;
    let encoded = LivePacketCodec::encode(0, 5, 42, payload).expect("encode json");
    let decoded = LivePacketCodec::decode(&encoded).expect("decode json");
    assert_eq!(decoded.len(), 1);
    assert_eq!(decoded[0].proto_ver, 0);
    assert_eq!(decoded[0].op, 5);
    assert_eq!(decoded[0].seq, 42);
    assert_eq!(decoded[0].body, payload);

    // proto_ver = 2 Zlib multi-packet batch.
    let mut batch = Vec::new();
    batch.extend_from_slice(&LivePacketCodec::encode(0, 5, 1, b"{\"n\":1}").expect("p1"));
    batch.extend_from_slice(&LivePacketCodec::encode(0, 5, 2, b"{\"n\":2}").expect("p2"));
    let compressed = zlib_stored(&batch);
    let zframe = LivePacketCodec::encode(2, 5, 9, &compressed).expect("encode zlib");
    let zdecoded = LivePacketCodec::decode(&zframe).expect("decode zlib");
    assert_eq!(zdecoded.len(), 2);
    assert_eq!(zdecoded[0].body, b"{\"n\":1}");
    assert_eq!(zdecoded[1].body, b"{\"n\":2}");

    // Oversized frame (> 2 MiB) rejection.
    let huge = vec![0u8; 2 * 1024 * 1024 + 1];
    assert_eq!(LivePacketCodec::decode(&huge), Err(ZigError::LimitExceeded));

    // Nesting depth > 2 rejection.
    let mut nested = LivePacketCodec::encode(0, 5, 1, b"{}").expect("base");
    for _ in 0..3 {
        let z = zlib_stored(&nested);
        let mut hdr = Vec::with_capacity(16 + z.len());
        hdr.extend_from_slice(&((16 + z.len()) as u32).to_be_bytes());
        hdr.extend_from_slice(&16u16.to_be_bytes());
        hdr.extend_from_slice(&2u16.to_be_bytes());
        hdr.extend_from_slice(&5u32.to_be_bytes());
        hdr.extend_from_slice(&1u32.to_be_bytes());
        hdr.extend_from_slice(&z);
        nested = hdr;
    }
    assert_eq!(
        LivePacketCodec::decode(&nested),
        Err(ZigError::LimitExceeded)
    );

    // Corrupt sibling packet (invalid head_len) is skipped while valid siblings survive.
    let mut mixed = Vec::new();
    let mut bad = [0u8; 20];
    bad[0..4].copy_from_slice(&20u32.to_be_bytes());
    bad[4..6].copy_from_slice(&8u16.to_be_bytes()); // invalid head_len
    mixed.extend_from_slice(&bad);
    mixed.extend_from_slice(&LivePacketCodec::encode(0, 5, 7, b"ok").expect("valid"));
    let mixed_decoded = LivePacketCodec::decode(&mixed).expect("decode mixed");
    assert_eq!(mixed_decoded.len(), 1);
    assert_eq!(mixed_decoded[0].body, b"ok");
}

#[test]
fn live_codec_decodes_brotli_proto_ver_3_batch() {
    let mut batch = Vec::new();
    batch.extend_from_slice(
        &LivePacketCodec::encode(0, 5, 11, br#"{"cmd":"DANMU_MSG","br":1}"#).expect("p1"),
    );
    batch.extend_from_slice(
        &LivePacketCodec::encode(0, 5, 12, br#"{"cmd":"INTERACT_WORD","br":2}"#).expect("p2"),
    );

    // Valid RFC 7932 Section 9.2 uncompressed Brotli stream.
    let mlen_m1 = (batch.len() - 1) as u16;
    let mut br = Vec::with_capacity(4 + batch.len());
    br.push(((mlen_m1 & 0x0F) << 4) as u8);
    br.push(((mlen_m1 >> 4) & 0xFF) as u8);
    br.push((((mlen_m1 >> 12) & 0x0F) | 0x10) as u8);
    br.extend_from_slice(&batch);
    br.push(0x03);

    let frame = LivePacketCodec::encode(3, 5, 99, &br).expect("encode brotli");
    let decoded = LivePacketCodec::decode(&frame).expect("decode brotli proto_ver=3");
    assert_eq!(decoded.len(), 2);
    assert_eq!(decoded[0].body, br#"{"cmd":"DANMU_MSG","br":1}"#);
    assert_eq!(decoded[1].body, br#"{"cmd":"INTERACT_WORD","br":2}"#);
}
