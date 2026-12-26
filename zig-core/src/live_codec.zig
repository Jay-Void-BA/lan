// SPDX-License-Identifier: GPL-3.0-only
// Reference design adapted under GPL-3.0 from jay3-yy/BiliPai (DanmakuProtocol.kt).

const std = @import("std");
const build_options = @import("build_options");
const status = @import("status.zig");

pub const HEADER_LEN: usize = 16;
pub const MAX_FRAME_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_DECOMPRESSED_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_PACKET_BODY_BYTES: usize = 256 * 1024;
pub const MAX_PACKETS_PER_FRAME: usize = 4096;
pub const MAX_COMPRESSION_DEPTH: usize = 2;

const DECOMPRESS_SCRATCH_BYTES: usize = 16 * 1024;

pub const LanLivePacket = extern struct {
    proto_ver: u16,
    _pad: u16 = 0,
    op: u32,
    seq: u32,
    body_len: u32,
    body_ptr: ?[*]const u8,
};

pub const LanLivePacketList = extern struct {
    packets: ?[*]LanLivePacket,
    count: usize,
    _arena_opaque: ?*anyopaque,
};

comptime {
    if (@offsetOf(LanLivePacket, "op") != 4) {
        @compileError("LanLivePacket op offset mismatch");
    }
    if (@offsetOf(LanLivePacket, "body_ptr") != 16) {
        @compileError("LanLivePacket body_ptr offset mismatch");
    }
}

const DecodeArena = struct {
    parent_allocator: std.mem.Allocator,
    arena: std.heap.ArenaAllocator,
    packets: std.ArrayList(LanLivePacket),

    fn create(parent: std.mem.Allocator) status.LanError!*DecodeArena {
        const self = parent.create(DecodeArena) catch return error.OutOfMemory;
        self.* = .{
            .parent_allocator = parent,
            .arena = std.heap.ArenaAllocator.init(parent),
            .packets = std.ArrayList(LanLivePacket).init(parent),
        };
        return self;
    }

    fn destroy(self: *DecodeArena) void {
        const parent = self.parent_allocator;
        self.packets.deinit();
        self.arena.deinit();
        parent.destroy(self);
    }
};

const brotli = if (build_options.has_brotli) struct {
    const DecoderState = opaque {};
    const AllocFunc = ?*const fn (?*anyopaque, usize) callconv(.c) ?*anyopaque;
    const FreeFunc = ?*const fn (?*anyopaque, ?*anyopaque) callconv(.c) void;

    const RESULT_SUCCESS: c_int = 1;
    const RESULT_NEEDS_MORE_INPUT: c_int = 2;
    const RESULT_NEEDS_MORE_OUTPUT: c_int = 3;

    extern fn BrotliDecoderCreateInstance(
        alloc_func: AllocFunc,
        free_func: FreeFunc,
        opaque_ptr: ?*anyopaque,
    ) callconv(.c) ?*DecoderState;

    extern fn BrotliDecoderDestroyInstance(state: ?*DecoderState) callconv(.c) void;

    extern fn BrotliDecoderDecompressStream(
        state: ?*DecoderState,
        available_in: *usize,
        next_in: *?[*]const u8,
        available_out: *usize,
        next_out: *?[*]u8,
        total_out: ?*usize,
    ) callconv(.c) c_int;

    fn decompressBounded(
        allocator: std.mem.Allocator,
        compressed: []const u8,
        budget_used: *usize,
        out_buf: *std.ArrayList(u8),
    ) status.LanError!void {
        const state = BrotliDecoderCreateInstance(null, null, null) orelse return error.OutOfMemory;
        defer BrotliDecoderDestroyInstance(state);

        const scratch = allocator.alloc(u8, DECOMPRESS_SCRATCH_BYTES) catch return error.OutOfMemory;
        defer allocator.free(scratch);

        var avail_in: usize = compressed.len;
        var next_in: ?[*]const u8 = if (compressed.len == 0) null else compressed.ptr;

        while (true) {
            var avail_out: usize = scratch.len;
            var next_out: ?[*]u8 = scratch.ptr;
            const res = BrotliDecoderDecompressStream(
                state,
                &avail_in,
                &next_in,
                &avail_out,
                &next_out,
                null,
            );
            const produced = scratch.len - avail_out;
            if (produced > 0) {
                budget_used.* = std.math.add(usize, budget_used.*, produced) catch return error.LimitExceeded;
                if (budget_used.* > MAX_DECOMPRESSED_BYTES) return error.LimitExceeded;
                out_buf.appendSlice(scratch[0..produced]) catch return error.OutOfMemory;
            }
            switch (res) {
                RESULT_SUCCESS => return,
                RESULT_NEEDS_MORE_OUTPUT => continue,
                RESULT_NEEDS_MORE_INPUT => return error.CorruptData,
                else => return error.CorruptData,
            }
        }
    }
} else struct {
    fn decompressBounded(
        _: std.mem.Allocator,
        _: []const u8,
        _: *usize,
        _: *std.ArrayList(u8),
    ) status.LanError!void {
        return error.CorruptData;
    }
};

pub fn encode(
    proto_ver: u16,
    op: u32,
    seq: u32,
    body: []const u8,
    out_buf: []u8,
) status.LanError!usize {
    if (body.len > MAX_PACKET_BODY_BYTES) return error.LimitExceeded;
    const total_len = std.math.add(usize, HEADER_LEN, body.len) catch return error.LimitExceeded;
    if (out_buf.len < total_len) return error.Capacity;

    std.mem.writeInt(u32, out_buf[0..4], @intCast(total_len), .big);
    std.mem.writeInt(u16, out_buf[4..6], @intCast(HEADER_LEN), .big);
    std.mem.writeInt(u16, out_buf[6..8], proto_ver, .big);
    std.mem.writeInt(u32, out_buf[8..12], op, .big);
    std.mem.writeInt(u32, out_buf[12..16], seq, .big);
    if (body.len > 0) {
        @memcpy(out_buf[HEADER_LEN..total_len], body);
    }
    return total_len;
}

pub fn decode(allocator: std.mem.Allocator, frame: []const u8) status.LanError!LanLivePacketList {
    if (frame.len > MAX_FRAME_BYTES) return error.LimitExceeded;
    if (frame.len < HEADER_LEN) return error.CorruptData;

    const ctx = try DecodeArena.create(allocator);
    errdefer ctx.destroy();

    var budget_used: usize = 0;
    try decodeFrame(allocator, frame, 0, &budget_used, ctx);

    return .{
        .packets = if (ctx.packets.items.len == 0) null else ctx.packets.items.ptr,
        .count = ctx.packets.items.len,
        ._arena_opaque = @ptrCast(ctx),
    };
}

pub fn freePacketList(list: *LanLivePacketList) void {
    if (list._arena_opaque) |opaque_ptr| {
        const ctx: *DecodeArena = @ptrCast(@alignCast(opaque_ptr));
        ctx.destroy();
    }
    list.* = .{
        .packets = null,
        .count = 0,
        ._arena_opaque = null,
    };
}

fn inflateZlibBounded(
    allocator: std.mem.Allocator,
    compressed: []const u8,
    budget_used: *usize,
    out_buf: *std.ArrayList(u8),
) status.LanError!void {
    if (compressed.len == 0) return error.CorruptData;

    var fbs = std.io.fixedBufferStream(compressed);
    const Decomp = @TypeOf(std.compress.zlib.decompressor(fbs.reader()));
    const decomp = allocator.create(Decomp) catch return error.OutOfMemory;
    defer allocator.destroy(decomp);
    decomp.* = std.compress.zlib.decompressor(fbs.reader());

    const scratch = allocator.alloc(u8, DECOMPRESS_SCRATCH_BYTES) catch return error.OutOfMemory;
    defer allocator.free(scratch);

    const reader = decomp.reader();
    while (true) {
        const n = reader.read(scratch) catch return error.CorruptData;
        if (n == 0) break;

        budget_used.* = std.math.add(usize, budget_used.*, n) catch return error.LimitExceeded;
        if (budget_used.* > MAX_DECOMPRESSED_BYTES) return error.LimitExceeded;
        out_buf.appendSlice(scratch[0..n]) catch return error.OutOfMemory;
    }
}

fn decodeFrame(
    scratch_allocator: std.mem.Allocator,
    data: []const u8,
    depth: usize,
    budget_used: *usize,
    ctx: *DecodeArena,
) status.LanError!void {
    if (depth > MAX_COMPRESSION_DEPTH) return error.LimitExceeded;

    var offset: usize = 0;
    var saw_any_valid = false;
    while (offset < data.len) {
        if (data.len - offset < HEADER_LEN) {
            if (depth == 0 and offset == 0) return error.CorruptData;
            break;
        }

        const total_len: usize = std.mem.readInt(u32, data[offset..][0..4], .big);
        const head_len: usize = std.mem.readInt(u16, data[offset + 4 ..][0..2], .big);
        const proto_ver: u16 = std.mem.readInt(u16, data[offset + 6 ..][0..2], .big);
        const op: u32 = std.mem.readInt(u32, data[offset + 8 ..][0..4], .big);
        const seq: u32 = std.mem.readInt(u32, data[offset + 12 ..][0..4], .big);

        if (total_len < HEADER_LEN or total_len > data.len - offset) {
            if (depth == 0 and !saw_any_valid) return error.CorruptData;
            break;
        }
        const next_offset = offset + total_len;

        // Corrupt sibling resilience: invalid head_len skips this sub-packet.
        if (head_len < HEADER_LEN or head_len > total_len) {
            offset = next_offset;
            continue;
        }

        const body_slice = data[offset + head_len .. next_offset];
        switch (proto_ver) {
            0, 1 => {
                // Corrupt sibling resilience: oversized packet body skips this sub-packet.
                if (body_slice.len > MAX_PACKET_BODY_BYTES) {
                    offset = next_offset;
                    continue;
                }
                if (ctx.packets.items.len >= MAX_PACKETS_PER_FRAME) {
                    return error.LimitExceeded;
                }

                const body_copy_ptr: ?[*]const u8 = if (body_slice.len == 0)
                    null
                else blk: {
                    const copy = ctx.arena.allocator().dupe(u8, body_slice) catch return error.OutOfMemory;
                    break :blk copy.ptr;
                };

                ctx.packets.append(.{
                    .proto_ver = proto_ver,
                    ._pad = 0,
                    .op = op,
                    .seq = seq,
                    .body_len = @intCast(body_slice.len),
                    .body_ptr = body_copy_ptr,
                }) catch return error.OutOfMemory;
                saw_any_valid = true;
            },
            2 => {
                var decompressed = std.ArrayList(u8).init(scratch_allocator);
                defer decompressed.deinit();
                try inflateZlibBounded(scratch_allocator, body_slice, budget_used, &decompressed);
                try decodeFrame(scratch_allocator, decompressed.items, depth + 1, budget_used, ctx);
                saw_any_valid = true;
            },
            3 => {
                var decompressed = std.ArrayList(u8).init(scratch_allocator);
                defer decompressed.deinit();
                try brotli.decompressBounded(scratch_allocator, body_slice, budget_used, &decompressed);
                try decodeFrame(scratch_allocator, decompressed.items, depth + 1, budget_used, ctx);
                saw_any_valid = true;
            },
            else => {
                offset = next_offset;
                continue;
            },
        }

        offset = next_offset;
    }
}

// ---------- Test helpers (RFC 1950/1951 ZLIB encoders without extra deps) ----------

fn testAdler32(bytes: []const u8) u32 {
    const mod_adler: u32 = 65521;
    var s1: u32 = 1;
    var s2: u32 = 0;
    for (bytes) |b| {
        s1 = (s1 + b) % mod_adler;
        s2 = (s2 + s1) % mod_adler;
    }
    return (s2 << 16) | s1;
}

fn testZlibStored(allocator: std.mem.Allocator, payload: []const u8) ![]u8 {
    var out = std.ArrayList(u8).init(allocator);
    errdefer out.deinit();

    try out.appendSlice(&.{ 0x78, 0x01 });

    var pos: usize = 0;
    while (true) {
        const rem = payload.len - pos;
        const chunk_len: u16 = @intCast(@min(rem, 65535));
        const is_final: u8 = if (pos + chunk_len >= payload.len) 1 else 0;
        try out.append(is_final);
        var hdr: [4]u8 = undefined;
        std.mem.writeInt(u16, hdr[0..2], chunk_len, .little);
        std.mem.writeInt(u16, hdr[2..4], ~chunk_len, .little);
        try out.appendSlice(&hdr);
        try out.appendSlice(payload[pos .. pos + chunk_len]);
        pos += chunk_len;
        if (is_final == 1) break;
    }

    var trailer: [4]u8 = undefined;
    std.mem.writeInt(u32, trailer[0..4], testAdler32(payload), .big);
    try out.appendSlice(&trailer);
    return out.toOwnedSlice();
}

const BitWriter = struct {
    out: *std.ArrayList(u8),
    cur: u8 = 0,
    nbits: u3 = 0,

    fn writeBit(self: *BitWriter, bit: u1) !void {
        if (bit == 1) {
            self.cur |= (@as(u8, 1) << self.nbits);
        }
        if (self.nbits == 7) {
            try self.out.append(self.cur);
            self.cur = 0;
            self.nbits = 0;
        } else {
            self.nbits += 1;
        }
    }

    fn writeBitsMsb(self: *BitWriter, val: u32, count: u6) !void {
        var i: u6 = count;
        while (i > 0) {
            i -= 1;
            const shift: u5 = @intCast(i);
            const bit: u1 = @intCast((val >> shift) & 1);
            try self.writeBit(bit);
        }
    }

    fn flush(self: *BitWriter) !void {
        if (self.nbits > 0) {
            try self.out.append(self.cur);
            self.cur = 0;
            self.nbits = 0;
        }
    }
};

fn testZlibZeroBomb(allocator: std.mem.Allocator, match_repeats: usize) ![]u8 {
    var out = std.ArrayList(u8).init(allocator);
    errdefer out.deinit();

    try out.appendSlice(&.{ 0x78, 0x01 });

    var bw = BitWriter{ .out = &out };
    try bw.writeBit(1);
    try bw.writeBit(1);
    try bw.writeBit(0);
    try bw.writeBitsMsb(0b00110000, 8); // literal 0
    for (0..match_repeats) |_| {
        try bw.writeBitsMsb(0b11000101, 8); // length 258
        try bw.writeBitsMsb(0b00000, 5); // distance 1
    }
    try bw.writeBitsMsb(0b0000000, 7); // EOB
    try bw.flush();

    const total_len = 1 + match_repeats * 258;
    const s2: u32 = @intCast(total_len % 65521);
    var trailer: [4]u8 = undefined;
    std.mem.writeInt(u32, trailer[0..4], (s2 << 16) | 1, .big);
    try out.appendSlice(&trailer);
    return out.toOwnedSlice();
}

test "live codec encode and decode json and heartbeat" {
    const body = "{\"cmd\":\"DANMU_MSG\"}";
    var buf: [128]u8 = undefined;
    const n = try encode(0, 5, 42, body, &buf);

    var list = try decode(std.testing.allocator, buf[0..n]);
    defer freePacketList(&list);

    try std.testing.expectEqual(@as(usize, 1), list.count);
    const pkt = list.packets.?[0];
    try std.testing.expectEqual(@as(u16, 0), pkt.proto_ver);
    try std.testing.expectEqual(@as(u32, 5), pkt.op);
    try std.testing.expectEqual(@as(u32, 42), pkt.seq);
    try std.testing.expectEqualStrings(body, pkt.body_ptr.?[0..pkt.body_len]);

    // Heartbeat popularity (proto_ver = 1, op = 3, 4-byte BE body).
    const pop = [_]u8{ 0x00, 0x01, 0x02, 0x03 };
    const hb_n = try encode(1, 3, 1, &pop, &buf);
    var hb_list = try decode(std.testing.allocator, buf[0..hb_n]);
    defer freePacketList(&hb_list);
    try std.testing.expectEqual(@as(usize, 1), hb_list.count);
    try std.testing.expectEqual(@as(u16, 1), hb_list.packets.?[0].proto_ver);
    try std.testing.expectEqualSlices(u8, &pop, hb_list.packets.?[0].body_ptr.?[0..4]);
}

test "live codec decodes zlib multi-packet batch" {
    var inner = std.ArrayList(u8).init(std.testing.allocator);
    defer inner.deinit();

    var tmp: [128]u8 = undefined;
    const n1 = try encode(0, 5, 1, "{\"msg\":\"one\"}", &tmp);
    try inner.appendSlice(tmp[0..n1]);
    const n2 = try encode(0, 5, 2, "{\"msg\":\"two\"}", &tmp);
    try inner.appendSlice(tmp[0..n2]);

    const z = try testZlibStored(std.testing.allocator, inner.items);
    defer std.testing.allocator.free(z);

    const frame_buf = try std.testing.allocator.alloc(u8, HEADER_LEN + z.len);
    defer std.testing.allocator.free(frame_buf);
    const fn_len = try encode(2, 5, 9, z, frame_buf);

    var list = try decode(std.testing.allocator, frame_buf[0..fn_len]);
    defer freePacketList(&list);

    try std.testing.expectEqual(@as(usize, 2), list.count);
    try std.testing.expectEqualStrings("{\"msg\":\"one\"}", list.packets.?[0].body_ptr.?[0..list.packets.?[0].body_len]);
    try std.testing.expectEqualStrings("{\"msg\":\"two\"}", list.packets.?[1].body_ptr.?[0..list.packets.?[1].body_len]);
}

test "live codec rejects oversized frame and zlib bomb" {
    const huge = try std.testing.allocator.alloc(u8, MAX_FRAME_BYTES + 1);
    defer std.testing.allocator.free(huge);
    @memset(huge, 0);
    try std.testing.expectError(error.LimitExceeded, decode(std.testing.allocator, huge));

    // 1 + 35000 * 258 = 9,030,001 bytes (> 8 MiB).
    const bomb = try testZlibZeroBomb(std.testing.allocator, 35000);
    defer std.testing.allocator.free(bomb);
    const frame = try std.testing.allocator.alloc(u8, HEADER_LEN + bomb.len);
    defer std.testing.allocator.free(frame);
    const fn_len = try encode(2, 5, 1, bomb, frame);
    try std.testing.expectError(error.LimitExceeded, decode(std.testing.allocator, frame[0..fn_len]));
}

test "live codec rejects compression nesting deeper than 2" {
    var payload = std.ArrayList(u8).init(std.testing.allocator);
    defer payload.deinit();

    var base: [64]u8 = undefined;
    const base_len = try encode(0, 5, 1, "{}", &base);
    try payload.appendSlice(base[0..base_len]);

    // Wrap 3 times (depth 0 -> 1 -> 2 -> 3 exceeds MAX_COMPRESSION_DEPTH = 2).
    for (0..3) |_| {
        const z = try testZlibStored(std.testing.allocator, payload.items);
        defer std.testing.allocator.free(z);
        payload.clearRetainingCapacity();
        var hdr: [HEADER_LEN]u8 = undefined;
        std.mem.writeInt(u32, hdr[0..4], @intCast(HEADER_LEN + z.len), .big);
        std.mem.writeInt(u16, hdr[4..6], @intCast(HEADER_LEN), .big);
        std.mem.writeInt(u16, hdr[6..8], 2, .big);
        std.mem.writeInt(u32, hdr[8..12], 5, .big);
        std.mem.writeInt(u32, hdr[12..16], 1, .big);
        try payload.appendSlice(&hdr);
        try payload.appendSlice(z);
    }

    try std.testing.expectError(error.LimitExceeded, decode(std.testing.allocator, payload.items));
}

test "live codec skips corrupt sibling packets while preserving valid siblings" {
    var frame = std.ArrayList(u8).init(std.testing.allocator);
    defer frame.deinit();

    // 1. Corrupt sibling with invalid head_len = 8 (must skip).
    var bad_hdr: [24]u8 = undefined;
    @memset(&bad_hdr, 0);
    std.mem.writeInt(u32, bad_hdr[0..4], 24, .big);
    std.mem.writeInt(u16, bad_hdr[4..6], 8, .big);
    try frame.appendSlice(&bad_hdr);

    // 2. Valid sibling.
    var valid_buf: [64]u8 = undefined;
    const valid_len = try encode(0, 5, 7, "{\"ok\":1}", &valid_buf);
    try frame.appendSlice(valid_buf[0..valid_len]);

    // 3. Corrupt sibling with body_len > MAX_PACKET_BODY_BYTES (must skip).
    const big_body_len = MAX_PACKET_BODY_BYTES + 1;
    var big_hdr: [HEADER_LEN]u8 = undefined;
    std.mem.writeInt(u32, big_hdr[0..4], @intCast(HEADER_LEN + big_body_len), .big);
    std.mem.writeInt(u16, big_hdr[4..6], @intCast(HEADER_LEN), .big);
    std.mem.writeInt(u16, big_hdr[6..8], 0, .big);
    std.mem.writeInt(u32, big_hdr[8..12], 5, .big);
    std.mem.writeInt(u32, big_hdr[12..16], 8, .big);
    try frame.appendSlice(&big_hdr);
    try frame.appendNTimes(0x41, big_body_len);

    // 4. Another valid sibling after the oversized corrupt one.
    const valid2_len = try encode(0, 5, 9, "{\"ok\":2}", &valid_buf);
    try frame.appendSlice(valid_buf[0..valid2_len]);

    var list = try decode(std.testing.allocator, frame.items);
    defer freePacketList(&list);

    try std.testing.expectEqual(@as(usize, 2), list.count);
    try std.testing.expectEqualStrings("{\"ok\":1}", list.packets.?[0].body_ptr.?[0..list.packets.?[0].body_len]);
    try std.testing.expectEqualStrings("{\"ok\":2}", list.packets.?[1].body_ptr.?[0..list.packets.?[1].body_len]);
}

/// Builds a valid RFC 7932 Section 9.2 uncompressed Brotli stream for unit testing.
fn testBrotliUncompressed(allocator: std.mem.Allocator, raw: []const u8) ![]u8 {
    std.debug.assert(raw.len > 0 and raw.len <= 65536);
    var out = std.ArrayList(u8).init(allocator);
    errdefer out.deinit();

    const mlen_m1: u16 = @intCast(raw.len - 1);
    // WBITS=0 (1b), ISLAST=0 (1b), MNIBBLES=00 (2b), MLEN-1 (16b), ISUNCOMPRESSED=1 (1b), pad 000 (3b).
    const b0: u8 = @intCast((mlen_m1 & 0x0F) << 4);
    const b1: u8 = @intCast((mlen_m1 >> 4) & 0xFF);
    const b2: u8 = @intCast(((mlen_m1 >> 12) & 0x0F) | 0x10);
    try out.appendSlice(&[_]u8{ b0, b1, b2 });
    try out.appendSlice(raw);
    // Final empty meta-block: ISLAST=1, ISLASTEMPTY=1, 6 zero bits.
    try out.append(0x03);
    return out.toOwnedSlice();
}

test "live codec decodes brotli proto_ver=3 multi-packet batch" {
    try std.testing.expect(build_options.has_brotli);

    var inner = std.ArrayList(u8).init(std.testing.allocator);
    defer inner.deinit();

    var tmp: [128]u8 = undefined;
    const n1 = try encode(0, 5, 11, "{\"cmd\":\"DANMU_MSG\",\"v\":1}", &tmp);
    try inner.appendSlice(tmp[0..n1]);
    const n2 = try encode(0, 5, 12, "{\"cmd\":\"SEND_GIFT\",\"v\":2}", &tmp);
    try inner.appendSlice(tmp[0..n2]);

    const br = try testBrotliUncompressed(std.testing.allocator, inner.items);
    defer std.testing.allocator.free(br);

    const frame_buf = try std.testing.allocator.alloc(u8, HEADER_LEN + br.len);
    defer std.testing.allocator.free(frame_buf);
    const fn_len = try encode(3, 5, 99, br, frame_buf);

    var list = try decode(std.testing.allocator, frame_buf[0..fn_len]);
    defer freePacketList(&list);

    try std.testing.expectEqual(@as(usize, 2), list.count);
    try std.testing.expectEqualStrings("{\"cmd\":\"DANMU_MSG\",\"v\":1}", list.packets.?[0].body_ptr.?[0..list.packets.?[0].body_len]);
    try std.testing.expectEqualStrings("{\"cmd\":\"SEND_GIFT\",\"v\":2}", list.packets.?[1].body_ptr.?[0..list.packets.?[1].body_len]);
}
