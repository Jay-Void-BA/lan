const std = @import("std");
const status = @import("status.zig");

pub const RingStats = extern struct {
    start_offset: u64,
    end_offset: u64,
    buffered_bytes: usize,
    capacity_bytes: usize,
    fill_ratio: f32,
};

pub const RingBuffer = struct {
    allocator: std.mem.Allocator,
    buf: []u8,
    start_offset: u64,
    end_offset: u64,
    head: usize,

    pub fn init(
        allocator: std.mem.Allocator,
        capacity: usize,
        initial_offset: u64,
    ) status.LanError!RingBuffer {
        if (capacity == 0) return error.InvalidArg;
        const buf = allocator.alloc(u8, capacity) catch return error.OutOfMemory;
        return .{
            .allocator = allocator,
            .buf = buf,
            .start_offset = initial_offset,
            .end_offset = initial_offset,
            .head = 0,
        };
    }

    pub fn deinit(self: *RingBuffer) void {
        self.allocator.free(self.buf);
        self.* = undefined;
    }

    pub fn write(self: *RingBuffer, offset: u64, data: []const u8) status.LanError!usize {
        const write_end = std.math.add(u64, offset, data.len) catch return error.OutOfRange;

        if (offset > self.end_offset) {
            return error.OutOfRange;
        }

        if (data.len == 0) {
            if (offset < self.start_offset) {
                return error.OutOfRange;
            }
            return 0;
        }

        if (write_end <= self.start_offset) {
            return error.OutOfRange;
        }

        if (write_end <= self.end_offset) {
            return 0;
        }

        const skip: usize = if (offset < self.end_offset)
            @intCast(self.end_offset - offset)
        else
            0;
        const tail = data[skip..];
        const new_end = std.math.add(u64, self.end_offset, tail.len) catch return error.OutOfRange;

        if (tail.len >= self.buf.len) {
            const keep = tail[tail.len - self.buf.len ..];
            @memcpy(self.buf, keep);
            self.head = 0;
            self.end_offset = new_end;
            self.start_offset = new_end - self.buf.len;
            return tail.len;
        }

        const buffered: usize = @intCast(self.end_offset - self.start_offset);
        const rem_from_head = self.buf.len - self.head;
        const write_pos = if (buffered < rem_from_head)
            self.head + buffered
        else
            buffered - rem_from_head;

        const first_part = @min(tail.len, self.buf.len - write_pos);
        @memcpy(self.buf[write_pos .. write_pos + first_part], tail[0..first_part]);
        const second_part = tail.len - first_part;
        if (second_part > 0) {
            @memcpy(self.buf[0..second_part], tail[first_part..]);
        }

        const total = buffered + tail.len;
        if (total > self.buf.len) {
            const evicted = total - self.buf.len;
            const head_rem = self.buf.len - self.head;
            self.head = if (evicted < head_rem)
                self.head + evicted
            else
                evicted - head_rem;
            self.start_offset += evicted;
        }
        self.end_offset = new_end;
        return tail.len;
    }

    pub fn readAt(self: *const RingBuffer, stream_offset: u64, dst: []u8) status.LanError!usize {
        if (stream_offset < self.start_offset or stream_offset > self.end_offset) {
            return error.OutOfRange;
        }
        if (dst.len == 0) return 0;

        const avail_u64 = self.end_offset - stream_offset;
        if (avail_u64 == 0) return 0;

        const avail: usize = @intCast(avail_u64);
        const to_read = @min(dst.len, avail);

        const rel: usize = @intCast(stream_offset - self.start_offset);
        const rem_from_head = self.buf.len - self.head;
        const read_pos = if (rel < rem_from_head)
            self.head + rel
        else
            rel - rem_from_head;

        const first_part = @min(to_read, self.buf.len - read_pos);
        @memcpy(dst[0..first_part], self.buf[read_pos .. read_pos + first_part]);
        const second_part = to_read - first_part;
        if (second_part > 0) {
            @memcpy(dst[first_part..to_read], self.buf[0..second_part]);
        }
        return to_read;
    }

    pub fn seekReset(self: *RingBuffer, new_stream_offset: u64) void {
        self.start_offset = new_stream_offset;
        self.end_offset = new_stream_offset;
        self.head = 0;
    }

    pub fn stats(self: *const RingBuffer) RingStats {
        const buffered: usize = @intCast(self.end_offset - self.start_offset);
        const cap = self.buf.len;
        const fill: f32 = if (cap == 0)
            0.0
        else
            @as(f32, @floatFromInt(buffered)) / @as(f32, @floatFromInt(cap));
        return .{
            .start_offset = self.start_offset,
            .end_offset = self.end_offset,
            .buffered_bytes = buffered,
            .capacity_bytes = cap,
            .fill_ratio = fill,
        };
    }
};

test "ring buffer rejects zero capacity" {
    try std.testing.expectError(error.InvalidArg, RingBuffer.init(std.testing.allocator, 0, 0));
}

test "ring buffer sequential write read and stats" {
    var ring = try RingBuffer.init(std.testing.allocator, 8, 10);
    defer ring.deinit();

    try std.testing.expectEqual(@as(usize, 5), try ring.write(10, "abcde"));
    const st = ring.stats();
    try std.testing.expectEqual(@as(u64, 10), st.start_offset);
    try std.testing.expectEqual(@as(u64, 15), st.end_offset);
    try std.testing.expectEqual(@as(usize, 5), st.buffered_bytes);
    try std.testing.expectEqual(@as(usize, 8), st.capacity_bytes);
    try std.testing.expectApproxEqAbs(@as(f32, 0.625), st.fill_ratio, 1e-6);

    var out: [8]u8 = undefined;
    const n = try ring.readAt(11, out[0..3]);
    try std.testing.expectEqual(@as(usize, 3), n);
    try std.testing.expectEqualStrings("bcd", out[0..n]);

    const eof_n = try ring.readAt(15, out[0..4]);
    try std.testing.expectEqual(@as(usize, 0), eof_n);
}

test "ring buffer wrap-around evicts oldest bytes" {
    var ring = try RingBuffer.init(std.testing.allocator, 8, 0);
    defer ring.deinit();

    try std.testing.expectEqual(@as(usize, 5), try ring.write(0, "abcde"));
    try std.testing.expectEqual(@as(usize, 6), try ring.write(5, "fghijk"));

    const st = ring.stats();
    try std.testing.expectEqual(@as(u64, 3), st.start_offset);
    try std.testing.expectEqual(@as(u64, 11), st.end_offset);
    try std.testing.expectEqual(@as(usize, 8), st.buffered_bytes);
    try std.testing.expectApproxEqAbs(@as(f32, 1.0), st.fill_ratio, 1e-6);

    var out: [8]u8 = undefined;
    const n = try ring.readAt(3, out[0..]);
    try std.testing.expectEqual(@as(usize, 8), n);
    try std.testing.expectEqualStrings("defghijk", out[0..n]);

    try std.testing.expectError(error.OutOfRange, ring.readAt(2, out[0..1]));
    try std.testing.expectError(error.OutOfRange, ring.readAt(12, out[0..1]));
}

test "ring buffer oversize write retains trailing capacity bytes" {
    var ring = try RingBuffer.init(std.testing.allocator, 8, 20);
    defer ring.deinit();

    try std.testing.expectEqual(@as(usize, 12), try ring.write(20, "0123456789AB"));

    const st = ring.stats();
    try std.testing.expectEqual(@as(u64, 24), st.start_offset);
    try std.testing.expectEqual(@as(u64, 32), st.end_offset);
    try std.testing.expectEqual(@as(usize, 8), st.buffered_bytes);

    var out: [8]u8 = undefined;
    const n = try ring.readAt(24, out[0..]);
    try std.testing.expectEqual(@as(usize, 8), n);
    try std.testing.expectEqualStrings("456789AB", out[0..n]);
}

test "ring buffer rejects non-contiguous future gap and handles overlap" {
    var ring = try RingBuffer.init(std.testing.allocator, 8, 0);
    defer ring.deinit();

    try std.testing.expectEqual(@as(usize, 6), try ring.write(0, "abcdef"));
    try std.testing.expectError(error.OutOfRange, ring.write(7, "z"));

    // Fully covered replay write is a no-op returning 0.
    try std.testing.expectEqual(@as(usize, 0), try ring.write(2, "cd"));

    // Partially overlapping write appends only the new tail bytes.
    try std.testing.expectEqual(@as(usize, 4), try ring.write(4, "efghij"));

    var out: [8]u8 = undefined;
    const n = try ring.readAt(2, out[0..]);
    try std.testing.expectEqual(@as(usize, 8), n);
    try std.testing.expectEqualStrings("cdefghij", out[0..n]);

    // Entirely evicted range write is rejected.
    try std.testing.expectError(error.OutOfRange, ring.write(0, "ab"));
}

test "ring buffer seek reset clears data and moves base offset" {
    var ring = try RingBuffer.init(std.testing.allocator, 8, 0);
    defer ring.deinit();

    try std.testing.expectEqual(@as(usize, 6), try ring.write(0, "123456"));
    ring.seekReset(500);

    const st = ring.stats();
    try std.testing.expectEqual(@as(u64, 500), st.start_offset);
    try std.testing.expectEqual(@as(u64, 500), st.end_offset);
    try std.testing.expectEqual(@as(usize, 0), st.buffered_bytes);
    try std.testing.expectApproxEqAbs(@as(f32, 0.0), st.fill_ratio, 1e-6);

    var out: [4]u8 = undefined;
    try std.testing.expectError(error.OutOfRange, ring.readAt(0, out[0..1]));
    try std.testing.expectError(error.OutOfRange, ring.write(499, "x"));

    try std.testing.expectEqual(@as(usize, 4), try ring.write(500, "wxyz"));
    const n = try ring.readAt(500, out[0..]);
    try std.testing.expectEqual(@as(usize, 4), n);
    try std.testing.expectEqualStrings("wxyz", out[0..n]);
}
