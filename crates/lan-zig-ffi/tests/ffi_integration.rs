use lan_zig_ffi::{MediaRingBuffer, ZigError};

fn assert_send<T: Send>() {}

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
