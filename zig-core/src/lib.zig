const std = @import("std");
const c_alloc = @import("c_alloc.zig");
const danmaku_engine = @import("danmaku_engine.zig");
const live_codec = @import("live_codec.zig");
const mask_parser = @import("mask_parser.zig");
const ring_buffer = @import("ring_buffer.zig");
const status = @import("status.zig");

pub const panic = std.debug.FullPanic(trapPanic);

fn trapPanic(_: []const u8, _: ?usize) noreturn {
    @trap();
}

pub const LanRingBuffer = opaque {};
pub const LanRingStats = ring_buffer.RingStats;

pub const LanDanmakuEngine = opaque {};
pub const LanDanmakuInput = danmaku_engine.LanDanmakuInput;
pub const LanDanmakuViewport = danmaku_engine.LanDanmakuViewport;
pub const LanDanmakuPlacement = danmaku_engine.LanDanmakuPlacement;

pub const LanMaskDecoder = opaque {};
pub const LanMaskFormat = mask_parser.LanMaskFormat;

pub const LanLivePacket = live_codec.LanLivePacket;
pub const LanLivePacketList = live_codec.LanLivePacketList;

fn toRing(ptr: *LanRingBuffer) *ring_buffer.RingBuffer {
    return @ptrCast(@alignCast(ptr));
}

fn toConstRing(ptr: *const LanRingBuffer) *const ring_buffer.RingBuffer {
    return @ptrCast(@alignCast(ptr));
}

fn fromRing(ptr: *ring_buffer.RingBuffer) *LanRingBuffer {
    return @ptrCast(ptr);
}

fn toDanmaku(ptr: *LanDanmakuEngine) *danmaku_engine.DanmakuEngine {
    return @ptrCast(@alignCast(ptr));
}

fn fromDanmaku(ptr: *danmaku_engine.DanmakuEngine) *LanDanmakuEngine {
    return @ptrCast(ptr);
}

fn toMask(ptr: *LanMaskDecoder) *mask_parser.MaskDecoder {
    return @ptrCast(@alignCast(ptr));
}

fn fromMask(ptr: *mask_parser.MaskDecoder) *LanMaskDecoder {
    return @ptrCast(ptr);
}

// ---------- Ring Buffer C ABI ----------

pub export fn lan_ring_create(
    capacity: usize,
    initial_offset: u64,
    out_ring: ?*?*LanRingBuffer,
) i32 {
    const out = out_ring orelse return @intFromEnum(status.LanStatus.err_invalid_arg);
    out.* = null;
    if (capacity == 0) {
        return @intFromEnum(status.LanStatus.err_invalid_arg);
    }

    const allocator = c_alloc.allocator();
    const ring = allocator.create(ring_buffer.RingBuffer) catch {
        return @intFromEnum(status.LanStatus.err_out_of_memory);
    };
    ring.* = ring_buffer.RingBuffer.init(allocator, capacity, initial_offset) catch |err| {
        allocator.destroy(ring);
        return @intFromEnum(status.fromError(err));
    };

    out.* = fromRing(ring);
    return @intFromEnum(status.LanStatus.ok);
}

pub export fn lan_ring_destroy(ring_opt: ?*LanRingBuffer) void {
    const ring_opaque = ring_opt orelse return;
    const ring = toRing(ring_opaque);
    const allocator = ring.allocator;
    ring.deinit();
    allocator.destroy(ring);
}

pub export fn lan_ring_write(
    ring_opt: ?*LanRingBuffer,
    offset: u64,
    data_opt: ?[*]const u8,
    len: usize,
    out_written_opt: ?*usize,
) i32 {
    const ring_opaque = ring_opt orelse return @intFromEnum(status.LanStatus.err_invalid_arg);
    const out_written = out_written_opt orelse return @intFromEnum(status.LanStatus.err_invalid_arg);
    out_written.* = 0;

    if (len > 0 and data_opt == null) {
        return @intFromEnum(status.LanStatus.err_invalid_arg);
    }
    const slice: []const u8 = if (len == 0) &.{} else data_opt.?[0..len];

    const written = toRing(ring_opaque).write(offset, slice) catch |err| {
        return @intFromEnum(status.fromError(err));
    };
    out_written.* = written;
    return @intFromEnum(status.LanStatus.ok);
}

pub export fn lan_ring_read_at(
    ring_opt: ?*const LanRingBuffer,
    offset: u64,
    dst_opt: ?[*]u8,
    dst_len: usize,
    out_read_opt: ?*usize,
) i32 {
    const ring_opaque = ring_opt orelse return @intFromEnum(status.LanStatus.err_invalid_arg);
    const out_read = out_read_opt orelse return @intFromEnum(status.LanStatus.err_invalid_arg);
    out_read.* = 0;

    if (dst_len > 0 and dst_opt == null) {
        return @intFromEnum(status.LanStatus.err_invalid_arg);
    }
    var empty_dst = [_]u8{};
    const slice: []u8 = if (dst_len == 0) empty_dst[0..] else dst_opt.?[0..dst_len];

    const n = toConstRing(ring_opaque).readAt(offset, slice) catch |err| {
        return @intFromEnum(status.fromError(err));
    };
    out_read.* = n;
    return @intFromEnum(status.LanStatus.ok);
}

pub export fn lan_ring_seek_reset(
    ring_opt: ?*LanRingBuffer,
    new_offset: u64,
) i32 {
    const ring_opaque = ring_opt orelse return @intFromEnum(status.LanStatus.err_invalid_arg);
    toRing(ring_opaque).seekReset(new_offset);
    return @intFromEnum(status.LanStatus.ok);
}

pub export fn lan_ring_stats(
    ring_opt: ?*const LanRingBuffer,
    out_stats_opt: ?*LanRingStats,
) i32 {
    const ring_opaque = ring_opt orelse return @intFromEnum(status.LanStatus.err_invalid_arg);
    const out_stats = out_stats_opt orelse return @intFromEnum(status.LanStatus.err_invalid_arg);
    out_stats.* = toConstRing(ring_opaque).stats();
    return @intFromEnum(status.LanStatus.ok);
}

// ---------- Danmaku Track & Collision Engine C ABI ----------

pub export fn lan_danmaku_create(out_engine_opt: ?*?*LanDanmakuEngine) i32 {
    const out = out_engine_opt orelse return @intFromEnum(status.LanStatus.err_invalid_arg);
    out.* = null;

    const allocator = c_alloc.allocator();
    const engine = allocator.create(danmaku_engine.DanmakuEngine) catch {
        return @intFromEnum(status.LanStatus.err_out_of_memory);
    };
    engine.* = danmaku_engine.DanmakuEngine.init(allocator);
    out.* = fromDanmaku(engine);
    return @intFromEnum(status.LanStatus.ok);
}

pub export fn lan_danmaku_destroy(engine_opt: ?*LanDanmakuEngine) void {
    const engine_opaque = engine_opt orelse return;
    const engine = toDanmaku(engine_opaque);
    const allocator = engine.allocator;
    engine.deinit();
    allocator.destroy(engine);
}

pub export fn lan_danmaku_configure(
    engine_opt: ?*LanDanmakuEngine,
    viewport_opt: ?*const LanDanmakuViewport,
) i32 {
    const engine_opaque = engine_opt orelse return @intFromEnum(status.LanStatus.err_invalid_arg);
    const viewport = viewport_opt orelse return @intFromEnum(status.LanStatus.err_invalid_arg);
    toDanmaku(engine_opaque).configure(viewport.*) catch |err| {
        return @intFromEnum(status.fromError(err));
    };
    return @intFromEnum(status.LanStatus.ok);
}

pub export fn lan_danmaku_load(
    engine_opt: ?*LanDanmakuEngine,
    items_opt: ?[*]const LanDanmakuInput,
    count: usize,
) i32 {
    const engine_opaque = engine_opt orelse return @intFromEnum(status.LanStatus.err_invalid_arg);
    if (count > 0 and items_opt == null) {
        return @intFromEnum(status.LanStatus.err_invalid_arg);
    }
    const slice: []const LanDanmakuInput = if (count == 0) &.{} else items_opt.?[0..count];
    toDanmaku(engine_opaque).load(slice) catch |err| {
        return @intFromEnum(status.fromError(err));
    };
    return @intFromEnum(status.LanStatus.ok);
}

pub export fn lan_danmaku_seek(
    engine_opt: ?*LanDanmakuEngine,
    playhead_ms: u32,
) i32 {
    const engine_opaque = engine_opt orelse return @intFromEnum(status.LanStatus.err_invalid_arg);
    toDanmaku(engine_opaque).seek(playhead_ms) catch |err| {
        return @intFromEnum(status.fromError(err));
    };
    return @intFromEnum(status.LanStatus.ok);
}

pub export fn lan_danmaku_step(
    engine_opt: ?*LanDanmakuEngine,
    playhead_ms: u32,
    out_buf_opt: ?[*]LanDanmakuPlacement,
    out_cap: usize,
    out_count_opt: ?*usize,
) i32 {
    const engine_opaque = engine_opt orelse return @intFromEnum(status.LanStatus.err_invalid_arg);
    const out_count = out_count_opt orelse return @intFromEnum(status.LanStatus.err_invalid_arg);
    out_count.* = 0;

    if (out_cap > 0 and out_buf_opt == null) {
        return @intFromEnum(status.LanStatus.err_invalid_arg);
    }
    var empty_buf = [_]LanDanmakuPlacement{};
    const slice: []LanDanmakuPlacement = if (out_cap == 0) empty_buf[0..] else out_buf_opt.?[0..out_cap];

    const written = toDanmaku(engine_opaque).step(playhead_ms, slice) catch |err| {
        return @intFromEnum(status.fromError(err));
    };
    out_count.* = written;
    return @intFromEnum(status.LanStatus.ok);
}

// ---------- Mask Parser & Rasterizer C ABI ----------

pub export fn lan_mask_create(out_decoder_opt: ?*?*LanMaskDecoder) i32 {
    const out = out_decoder_opt orelse return @intFromEnum(status.LanStatus.err_invalid_arg);
    out.* = null;

    const allocator = c_alloc.allocator();
    const decoder = allocator.create(mask_parser.MaskDecoder) catch {
        return @intFromEnum(status.LanStatus.err_out_of_memory);
    };
    decoder.* = mask_parser.MaskDecoder.init(allocator);
    out.* = fromMask(decoder);
    return @intFromEnum(status.LanStatus.ok);
}

pub export fn lan_mask_destroy(decoder_opt: ?*LanMaskDecoder) void {
    const decoder_opaque = decoder_opt orelse return;
    const decoder = toMask(decoder_opaque);
    const allocator = decoder.allocator;
    decoder.deinit();
    allocator.destroy(decoder);
}

pub export fn lan_mask_load(
    decoder_opt: ?*LanMaskDecoder,
    format: u32,
    data_opt: ?[*]const u8,
    len: usize,
) i32 {
    const decoder_opaque = decoder_opt orelse return @intFromEnum(status.LanStatus.err_invalid_arg);
    if (len > 0 and data_opt == null) {
        return @intFromEnum(status.LanStatus.err_invalid_arg);
    }
    const slice: []const u8 = if (len == 0) &.{} else data_opt.?[0..len];
    toMask(decoder_opaque).load(format, slice) catch |err| {
        return @intFromEnum(status.fromError(err));
    };
    return @intFromEnum(status.LanStatus.ok);
}

pub export fn lan_mask_rasterize_at(
    decoder_opt: ?*LanMaskDecoder,
    playhead_ms: u32,
    out_width: u32,
    out_height: u32,
    out_alpha_opt: ?[*]u8,
    out_len: usize,
    out_has_mask_opt: ?*u8,
) i32 {
    const decoder_opaque = decoder_opt orelse return @intFromEnum(status.LanStatus.err_invalid_arg);
    const out_has_mask = out_has_mask_opt orelse return @intFromEnum(status.LanStatus.err_invalid_arg);
    out_has_mask.* = 0;

    const out_alpha = out_alpha_opt orelse return @intFromEnum(status.LanStatus.err_invalid_arg);
    const slice: []u8 = out_alpha[0..out_len];
    const has_mask = toMask(decoder_opaque).rasterizeAt(playhead_ms, out_width, out_height, slice) catch |err| {
        return @intFromEnum(status.fromError(err));
    };
    out_has_mask.* = if (has_mask) 1 else 0;
    return @intFromEnum(status.LanStatus.ok);
}

// ---------- Live WebSocket Binary Codec C ABI ----------

pub export fn lan_live_encode(
    proto_ver: u16,
    op: u32,
    seq: u32,
    body_opt: ?[*]const u8,
    body_len: usize,
    out_buf_opt: ?[*]u8,
    out_cap: usize,
    out_len_opt: ?*usize,
) i32 {
    const out_len = out_len_opt orelse return @intFromEnum(status.LanStatus.err_invalid_arg);
    out_len.* = 0;
    if (body_len > 0 and body_opt == null) {
        return @intFromEnum(status.LanStatus.err_invalid_arg);
    }
    if (out_cap > 0 and out_buf_opt == null) {
        return @intFromEnum(status.LanStatus.err_invalid_arg);
    }
    const body: []const u8 = if (body_len == 0) &.{} else body_opt.?[0..body_len];
    var empty_out = [_]u8{};
    const out_buf: []u8 = if (out_cap == 0) empty_out[0..] else out_buf_opt.?[0..out_cap];

    const written = live_codec.encode(proto_ver, op, seq, body, out_buf) catch |err| {
        return @intFromEnum(status.fromError(err));
    };
    out_len.* = written;
    return @intFromEnum(status.LanStatus.ok);
}

pub export fn lan_live_decode(
    frame_opt: ?[*]const u8,
    frame_len: usize,
    out_list_opt: ?*LanLivePacketList,
) i32 {
    const out_list = out_list_opt orelse return @intFromEnum(status.LanStatus.err_invalid_arg);
    out_list.* = .{
        .packets = null,
        .count = 0,
        ._arena_opaque = null,
    };
    if (frame_len > 0 and frame_opt == null) {
        return @intFromEnum(status.LanStatus.err_invalid_arg);
    }
    const frame: []const u8 = if (frame_len == 0) &.{} else frame_opt.?[0..frame_len];
    out_list.* = live_codec.decode(c_alloc.allocator(), frame) catch |err| {
        return @intFromEnum(status.fromError(err));
    };
    return @intFromEnum(status.LanStatus.ok);
}

pub export fn lan_live_packet_list_free(list_opt: ?*LanLivePacketList) void {
    const list = list_opt orelse return;
    live_codec.freePacketList(list);
}

test {
    _ = @import("c_alloc.zig");
    _ = @import("ring_buffer.zig");
    _ = @import("danmaku_engine.zig");
    _ = @import("mask_parser.zig");
    _ = @import("live_codec.zig");
}

test "c abi null checks and roundtrip" {
    var ring: ?*LanRingBuffer = null;
    try std.testing.expectEqual(@intFromEnum(status.LanStatus.err_invalid_arg), lan_ring_create(0, 0, &ring));
    try std.testing.expectEqual(@intFromEnum(status.LanStatus.err_invalid_arg), lan_ring_create(8, 0, null));
    try std.testing.expectEqual(@intFromEnum(status.LanStatus.ok), lan_ring_create(8, 100, &ring));
    defer lan_ring_destroy(ring);
    lan_ring_destroy(null);

    const payload: []const u8 = "hello";
    var written: usize = 0;
    try std.testing.expectEqual(
        @intFromEnum(status.LanStatus.ok),
        lan_ring_write(ring, 100, payload.ptr, payload.len, &written),
    );
    try std.testing.expectEqual(@as(usize, 5), written);

    var out: [5]u8 = undefined;
    var read: usize = 0;
    try std.testing.expectEqual(
        @intFromEnum(status.LanStatus.ok),
        lan_ring_read_at(ring, 100, out[0..].ptr, out.len, &read),
    );
    try std.testing.expectEqual(@as(usize, 5), read);
    try std.testing.expectEqualStrings("hello", out[0..]);

    var st: LanRingStats = undefined;
    try std.testing.expectEqual(@intFromEnum(status.LanStatus.ok), lan_ring_stats(ring, &st));
    try std.testing.expectEqual(@as(u64, 100), st.start_offset);
    try std.testing.expectEqual(@as(u64, 105), st.end_offset);
    try std.testing.expectEqual(@as(usize, 5), st.buffered_bytes);
    try std.testing.expectEqual(@as(usize, 8), st.capacity_bytes);

    try std.testing.expectEqual(@intFromEnum(status.LanStatus.err_invalid_arg), lan_ring_write(ring, 105, null, 4, &written));
    try std.testing.expectEqual(@intFromEnum(status.LanStatus.err_invalid_arg), lan_ring_read_at(ring, 100, null, 4, &read));
    try std.testing.expectEqual(@intFromEnum(status.LanStatus.err_invalid_arg), lan_ring_seek_reset(null, 0));
    try std.testing.expectEqual(@intFromEnum(status.LanStatus.err_invalid_arg), lan_ring_stats(ring, null));
}

test "c abi null checks for danmaku mask and live codec" {
    try std.testing.expectEqual(@intFromEnum(status.LanStatus.err_invalid_arg), lan_danmaku_create(null));
    var dm: ?*LanDanmakuEngine = null;
    try std.testing.expectEqual(@intFromEnum(status.LanStatus.ok), lan_danmaku_create(&dm));
    defer lan_danmaku_destroy(dm);
    lan_danmaku_destroy(null);
    try std.testing.expectEqual(@intFromEnum(status.LanStatus.err_invalid_arg), lan_danmaku_configure(dm, null));
    try std.testing.expectEqual(@intFromEnum(status.LanStatus.err_invalid_arg), lan_danmaku_load(dm, null, 1));
    var dm_count: usize = 0;
    try std.testing.expectEqual(@intFromEnum(status.LanStatus.err_invalid_arg), lan_danmaku_step(dm, 0, null, 1, &dm_count));

    try std.testing.expectEqual(@intFromEnum(status.LanStatus.err_invalid_arg), lan_mask_create(null));
    var mask: ?*LanMaskDecoder = null;
    try std.testing.expectEqual(@intFromEnum(status.LanStatus.ok), lan_mask_create(&mask));
    defer lan_mask_destroy(mask);
    lan_mask_destroy(null);
    try std.testing.expectEqual(@intFromEnum(status.LanStatus.err_invalid_arg), lan_mask_load(mask, 99, null, 0));
    var has_mask: u8 = 0;
    try std.testing.expectEqual(@intFromEnum(status.LanStatus.err_invalid_arg), lan_mask_rasterize_at(mask, 0, 2, 2, null, 4, &has_mask));

    var out_len: usize = 0;
    try std.testing.expectEqual(@intFromEnum(status.LanStatus.err_invalid_arg), lan_live_encode(0, 5, 1, null, 4, null, 0, &out_len));
    try std.testing.expectEqual(@intFromEnum(status.LanStatus.err_invalid_arg), lan_live_decode(null, 0, null));
    lan_live_packet_list_free(null);
}
