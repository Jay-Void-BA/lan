const std = @import("std");
const c_alloc = @import("c_alloc.zig");
const ring_buffer = @import("ring_buffer.zig");
const status = @import("status.zig");

pub const panic = std.debug.FullPanic(trapPanic);

fn trapPanic(_: []const u8, _: ?usize) noreturn {
    @trap();
}

pub const LanRingBuffer = opaque {};
pub const LanRingStats = ring_buffer.RingStats;

fn toRing(ptr: *LanRingBuffer) *ring_buffer.RingBuffer {
    return @ptrCast(@alignCast(ptr));
}

fn toConstRing(ptr: *const LanRingBuffer) *const ring_buffer.RingBuffer {
    return @ptrCast(@alignCast(ptr));
}

fn fromRing(ptr: *ring_buffer.RingBuffer) *LanRingBuffer {
    return @ptrCast(ptr);
}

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

test {
    _ = @import("c_alloc.zig");
    _ = @import("ring_buffer.zig");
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
