// SPDX-License-Identifier: GPL-3.0-only
// Reference design adapted under GPL-3.0 from jay3-yy/BiliPai (WebMaskParser.kt).

const std = @import("std");
const status = @import("status.zig");

pub const MAGIC: *const [4]u8 = "MASK";
pub const WEBMASK_MAX_CHUNKS: usize = 20_000;
pub const WEBMASK_MAX_CHUNK_DECOMPRESSED: usize = 16 * 1024 * 1024;
const MAX_PATH_VERTICES: usize = 500_000;
const DECOMPRESS_SCRATCH_BYTES: usize = 16 * 1024;
const BEZIER_SEGMENTS: usize = 8;
const DATA_URI_PREFIX: []const u8 = "data:image/svg+xml;base64,";

pub const LanMaskFormat = enum(u32) {
    webmask = 1,
    mobmask = 2,
};

const WebMaskChunk = struct {
    time_ms: u64,
    offset: usize,
};

const MobMaskHeader = struct {
    width: u16,
    height: u16,
    frame_count: usize,
    bitmap_bytes: usize,
    frame_stride: usize,
};

const Point = struct {
    x: f64,
    y: f64,
};

const Subpath = struct {
    start: usize,
    len: usize,
};

const ViewBox = struct {
    min_x: f64,
    min_y: f64,
    width: f64,
    height: f64,
};

pub const MaskDecoder = struct {
    allocator: std.mem.Allocator,
    format: ?LanMaskFormat,
    data: []u8,

    web_chunks: std.ArrayList(WebMaskChunk),
    mob_header: ?MobMaskHeader,

    cached_chunk_idx: ?usize,
    cached_chunk_bytes: std.ArrayList(u8),

    pts_scratch: std.ArrayList(Point),
    subpaths_scratch: std.ArrayList(Subpath),
    intersections_scratch: std.ArrayList(f64),

    pub fn init(allocator: std.mem.Allocator) MaskDecoder {
        return .{
            .allocator = allocator,
            .format = null,
            .data = &.{},
            .web_chunks = std.ArrayList(WebMaskChunk).init(allocator),
            .mob_header = null,
            .cached_chunk_idx = null,
            .cached_chunk_bytes = std.ArrayList(u8).init(allocator),
            .pts_scratch = std.ArrayList(Point).init(allocator),
            .subpaths_scratch = std.ArrayList(Subpath).init(allocator),
            .intersections_scratch = std.ArrayList(f64).init(allocator),
        };
    }

    pub fn deinit(self: *MaskDecoder) void {
        if (self.data.len > 0) {
            self.allocator.free(self.data);
        }
        self.web_chunks.deinit();
        self.cached_chunk_bytes.deinit();
        self.pts_scratch.deinit();
        self.subpaths_scratch.deinit();
        self.intersections_scratch.deinit();
        self.* = undefined;
    }

    pub fn load(self: *MaskDecoder, format_raw: u32, input: []const u8) status.LanError!void {
        const format: LanMaskFormat = switch (format_raw) {
            @intFromEnum(LanMaskFormat.webmask) => .webmask,
            @intFromEnum(LanMaskFormat.mobmask) => .mobmask,
            else => return error.InvalidArg,
        };

        var new_chunks = std.ArrayList(WebMaskChunk).init(self.allocator);
        errdefer new_chunks.deinit();
        var new_mob_header: ?MobMaskHeader = null;

        switch (format) {
            .webmask => try parseWebMaskIndex(input, &new_chunks),
            .mobmask => new_mob_header = try parseMobMaskHeader(input),
        }

        const copy: []u8 = if (input.len == 0)
            &[_]u8{}
        else
            self.allocator.dupe(u8, input) catch return error.OutOfMemory;

        if (self.data.len > 0) {
            self.allocator.free(self.data);
        }
        self.data = copy;
        self.format = format;

        self.web_chunks.deinit();
        self.web_chunks = new_chunks;
        self.mob_header = new_mob_header;
        self.cached_chunk_idx = null;
        self.cached_chunk_bytes.clearRetainingCapacity();
    }

    pub fn rasterizeAt(
        self: *MaskDecoder,
        playhead_ms: u32,
        out_width: u32,
        out_height: u32,
        out_alpha_r8: []u8,
    ) status.LanError!bool {
        if (out_width == 0 or out_height == 0) return error.InvalidArg;
        const needed = std.math.mul(usize, out_width, out_height) catch return error.LimitExceeded;
        if (out_alpha_r8.len < needed) return error.Capacity;

        const out_slice = out_alpha_r8[0..needed];
        const format = self.format orelse {
            @memset(out_slice, 0);
            return false;
        };

        return switch (format) {
            .webmask => self.rasterizeWebMask(playhead_ms, out_width, out_height, out_slice),
            .mobmask => self.rasterizeMobMask(playhead_ms, out_width, out_height, out_slice),
        };
    }

    fn rasterizeWebMask(
        self: *MaskDecoder,
        playhead_ms: u32,
        out_width: u32,
        out_height: u32,
        out_slice: []u8,
    ) status.LanError!bool {
        const chunk_idx = findWebChunk(self.web_chunks.items, playhead_ms) orelse {
            @memset(out_slice, 0);
            return false;
        };

        const chunk_bytes = try self.ensureChunkDecompressed(chunk_idx);
        const svg_raw = findWebFrameSvg(chunk_bytes, playhead_ms) catch |err| return err;
        const payload = svg_raw orelse {
            @memset(out_slice, 0);
            return false;
        };

        var decoded_b64: ?[]u8 = null;
        defer if (decoded_b64) |buf| self.allocator.free(buf);

        const trimmed = std.mem.trim(u8, payload, " \t\r\n");
        const svg_text = if (startsWithIgnoreCase(trimmed, DATA_URI_PREFIX)) blk: {
            const b64_part = trimmed[DATA_URI_PREFIX.len..];
            const decoded = try decodeBase64StripWhitespace(self.allocator, b64_part);
            decoded_b64 = decoded;
            break :blk decoded;
        } else trimmed;

        return self.rasterizeSvg(svg_text, out_width, out_height, out_slice);
    }

    fn ensureChunkDecompressed(self: *MaskDecoder, chunk_idx: usize) status.LanError![]const u8 {
        if (self.cached_chunk_idx) |cached| {
            if (cached == chunk_idx) {
                return self.cached_chunk_bytes.items;
            }
        }

        const start = self.web_chunks.items[chunk_idx].offset;
        const end = if (chunk_idx + 1 < self.web_chunks.items.len)
            self.web_chunks.items[chunk_idx + 1].offset
        else
            self.data.len;
        if (end < start or end > self.data.len) return error.CorruptData;

        self.cached_chunk_idx = null;
        self.cached_chunk_bytes.clearRetainingCapacity();

        try decompressGzipBounded(self.allocator, self.data[start..end], &self.cached_chunk_bytes);
        self.cached_chunk_idx = chunk_idx;
        return self.cached_chunk_bytes.items;
    }

    fn rasterizeSvg(
        self: *MaskDecoder,
        svg_text: []const u8,
        out_width: u32,
        out_height: u32,
        out_slice: []u8,
    ) status.LanError!bool {
        const svg_tag = findOpenTag(svg_text, "svg") orelse return error.CorruptData;
        const vb = try parseViewBox(svg_tag.attrs, out_width, out_height);
        const sx = @as(f64, @floatFromInt(out_width)) / vb.width;
        const sy = @as(f64, @floatFromInt(out_height)) / vb.height;

        self.pts_scratch.clearRetainingCapacity();
        self.subpaths_scratch.clearRetainingCapacity();

        var pos: usize = svg_tag.after;
        while (pos < svg_text.len) {
            const lt = std.mem.indexOfScalarPos(u8, svg_text, pos, '<') orelse break;
            if (lt + 1 >= svg_text.len) break;

            if (std.mem.startsWith(u8, svg_text[lt..], "<!--")) {
                const end_comment = std.mem.indexOfPos(u8, svg_text, lt + 4, "-->") orelse break;
                pos = end_comment + 3;
                continue;
            }
            if (svg_text[lt + 1] == '/' or svg_text[lt + 1] == '?' or svg_text[lt + 1] == '!') {
                const gt = findTagEnd(svg_text, lt + 1) orelse break;
                pos = gt + 1;
                continue;
            }

            const name_start = lt + 1;
            var name_end = name_start;
            while (name_end < svg_text.len and isTagNameChar(svg_text[name_end])) : (name_end += 1) {}
            const tag_name = svg_text[name_start..name_end];
            const gt = findTagEnd(svg_text, name_end) orelse break;
            var attrs_end = gt;
            if (attrs_end > name_end and svg_text[attrs_end - 1] == '/') {
                attrs_end -= 1;
            }
            const attrs = svg_text[name_end..attrs_end];
            pos = gt + 1;

            if (std.mem.eql(u8, tag_name, "path")) {
                if (findAttr(attrs, "d")) |d_attr| {
                    try parsePathData(d_attr, vb, sx, sy, &self.pts_scratch, &self.subpaths_scratch);
                }
            } else if (std.mem.eql(u8, tag_name, "rect")) {
                try parseRectElement(attrs, vb, sx, sy, &self.pts_scratch, &self.subpaths_scratch);
            } else if (std.mem.eql(u8, tag_name, "polygon")) {
                if (findAttr(attrs, "points")) |pts_attr| {
                    try parsePolygonPoints(pts_attr, vb, sx, sy, &self.pts_scratch, &self.subpaths_scratch);
                }
            }
        }

        if (self.subpaths_scratch.items.len == 0) {
            @memset(out_slice, 0);
            return false;
        }

        @memset(out_slice, 0);
        const w: usize = out_width;
        const h: usize = out_height;

        for (0..h) |y| {
            const cy = @as(f64, @floatFromInt(y)) + 0.5;
            self.intersections_scratch.clearRetainingCapacity();

            for (self.subpaths_scratch.items) |sp| {
                if (sp.len < 3) continue;
                const verts = self.pts_scratch.items[sp.start .. sp.start + sp.len];
                for (0..verts.len) |i| {
                    const p0 = verts[i];
                    const p1 = verts[(i + 1) % verts.len];
                    const crosses_down = p0.y <= cy and p1.y > cy;
                    const crosses_up = p1.y <= cy and p0.y > cy;
                    if (!crosses_down and !crosses_up) continue;

                    const dy = p1.y - p0.y;
                    if (dy == 0.0) continue;
                    const ix = p0.x + ((cy - p0.y) / dy) * (p1.x - p0.x);
                    if (!std.math.isFinite(ix)) continue;
                    self.intersections_scratch.append(ix) catch return error.OutOfMemory;
                }
            }

            if (self.intersections_scratch.items.len < 2) continue;
            std.mem.sort(f64, self.intersections_scratch.items, {}, std.sort.asc(f64));

            const row = out_slice[y * w .. (y + 1) * w];
            var pair: usize = 0;
            while (pair + 1 < self.intersections_scratch.items.len) : (pair += 2) {
                const xl = self.intersections_scratch.items[pair];
                const xr = self.intersections_scratch.items[pair + 1];
                const start_f = @ceil(xl - 0.5);
                const end_f = @ceil(xr - 0.5);
                if (end_f <= 0.0 or start_f >= @as(f64, @floatFromInt(w))) continue;

                const sx_clamped: usize = if (start_f <= 0.0) 0 else @intFromFloat(start_f);
                const ex_clamped: usize = if (end_f >= @as(f64, @floatFromInt(w))) w else @intFromFloat(end_f);
                if (sx_clamped < ex_clamped) {
                    @memset(row[sx_clamped..ex_clamped], 255);
                }
            }
        }

        // Invert even-odd SVG coverage so 0xFF represents person-occluded pixels.
        for (out_slice) |*px| {
            px.* = 255 - px.*;
        }
        return true;
    }

    fn rasterizeMobMask(
        self: *const MaskDecoder,
        playhead_ms: u32,
        out_width: u32,
        out_height: u32,
        out_slice: []u8,
    ) bool {
        const hdr = self.mob_header orelse {
            @memset(out_slice, 0);
            return false;
        };
        if (hdr.frame_count == 0) {
            @memset(out_slice, 0);
            return false;
        }

        const frame_idx = findMobFrame(self.data, hdr, playhead_ms) orelse {
            @memset(out_slice, 0);
            return false;
        };

        const bitmap_off = 16 + frame_idx * hdr.frame_stride + 4;
        const bitmap = self.data[bitmap_off .. bitmap_off + hdr.bitmap_bytes];
        const src_w: u64 = hdr.width;
        const src_h: u64 = hdr.height;
        const dst_w: u64 = out_width;
        const dst_h: u64 = out_height;

        for (0..out_height) |oy| {
            const sy = (@as(u64, oy) * src_h) / dst_h;
            const row_base = sy * src_w;
            const out_row = out_slice[oy * @as(usize, out_width) .. (oy + 1) * @as(usize, out_width)];
            for (0..out_width) |ox| {
                const sx = (@as(u64, ox) * src_w) / dst_w;
                const bit_idx: usize = @intCast(row_base + sx);
                const byte_idx = bit_idx >> 3;
                const bit_shift: u3 = @intCast(7 - (bit_idx & 7));
                const bit = (bitmap[byte_idx] >> bit_shift) & 1;
                out_row[ox] = if (bit == 1) 0xFF else 0x00;
            }
        }
        return true;
    }
};

fn parseWebMaskIndex(input: []const u8, out_chunks: *std.ArrayList(WebMaskChunk)) status.LanError!void {
    if (input.len < 16) return error.CorruptData;
    if (!std.mem.eql(u8, input[0..4], MAGIC)) return error.CorruptData;

    const version = std.mem.readInt(u32, input[4..8], .big);
    if (version != 1) return error.CorruptData;

    const count: usize = std.mem.readInt(u32, input[12..16], .big);
    if (count > WEBMASK_MAX_CHUNKS) return error.LimitExceeded;

    const table_bytes = std.math.mul(usize, count, 16) catch return error.LimitExceeded;
    const header_end = std.math.add(usize, 16, table_bytes) catch return error.LimitExceeded;
    if (header_end > input.len) return error.CorruptData;

    out_chunks.ensureTotalCapacity(count) catch return error.OutOfMemory;
    var prev_offset: usize = header_end;
    for (0..count) |i| {
        const op = 16 + i * 16;
        const time_ms = std.mem.readInt(u64, input[op..][0..8], .big);
        const raw_offset = std.mem.readInt(u64, input[op + 8 ..][0..8], .big);
        const offset: usize = std.math.cast(usize, raw_offset) orelse return error.CorruptData;
        if (offset < prev_offset or offset > input.len) return error.CorruptData;
        prev_offset = offset;
        out_chunks.appendAssumeCapacity(.{ .time_ms = time_ms, .offset = offset });
    }
}

fn parseMobMaskHeader(input: []const u8) status.LanError!MobMaskHeader {
    if (input.len < 16) return error.CorruptData;
    if (!std.mem.eql(u8, input[0..4], MAGIC)) return error.CorruptData;

    const version = std.mem.readInt(u32, input[4..8], .big);
    if (version != 1) return error.CorruptData;

    const width = std.mem.readInt(u16, input[8..10], .big);
    const height = std.mem.readInt(u16, input[10..12], .big);
    const frame_count: usize = std.mem.readInt(u32, input[12..16], .big);

    if (width == 0 or height == 0) return error.CorruptData;
    if (frame_count > WEBMASK_MAX_CHUNKS) return error.LimitExceeded;

    const pixel_bits = std.math.mul(usize, width, height) catch return error.LimitExceeded;
    const bitmap_bytes = (std.math.add(usize, pixel_bits, 7) catch return error.LimitExceeded) / 8;
    const frame_stride = std.math.add(usize, 4, bitmap_bytes) catch return error.LimitExceeded;
    const frames_bytes = std.math.mul(usize, frame_count, frame_stride) catch return error.LimitExceeded;
    const total_needed = std.math.add(usize, 16, frames_bytes) catch return error.LimitExceeded;
    if (total_needed > input.len) return error.CorruptData;

    return .{
        .width = width,
        .height = height,
        .frame_count = frame_count,
        .bitmap_bytes = bitmap_bytes,
        .frame_stride = frame_stride,
    };
}

fn findWebChunk(chunks: []const WebMaskChunk, playhead_ms: u32) ?usize {
    if (chunks.len == 0) return null;
    const target: u64 = playhead_ms;
    if (chunks[0].time_ms > target) return null;

    var lo: usize = 0;
    var hi: usize = chunks.len;
    while (lo + 1 < hi) {
        const mid = lo + (hi - lo) / 2;
        if (chunks[mid].time_ms <= target) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    return lo;
}

fn findMobFrame(data: []const u8, hdr: MobMaskHeader, playhead_ms: u32) ?usize {
    const first_t = std.mem.readInt(u32, data[16..20], .big);
    if (first_t > playhead_ms) return null;

    var lo: usize = 0;
    var hi: usize = hdr.frame_count;
    while (lo + 1 < hi) {
        const mid = lo + (hi - lo) / 2;
        const off = 16 + mid * hdr.frame_stride;
        const t = std.mem.readInt(u32, data[off..][0..4], .big);
        if (t <= playhead_ms) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    return lo;
}

fn decompressGzipBounded(
    allocator: std.mem.Allocator,
    compressed: []const u8,
    out_buf: *std.ArrayList(u8),
) status.LanError!void {
    if (compressed.len == 0) return error.CorruptData;

    var fbs = std.io.fixedBufferStream(compressed);
    const Decomp = @TypeOf(std.compress.gzip.decompressor(fbs.reader()));
    const decomp = allocator.create(Decomp) catch return error.OutOfMemory;
    defer allocator.destroy(decomp);
    decomp.* = std.compress.gzip.decompressor(fbs.reader());

    const scratch = allocator.alloc(u8, DECOMPRESS_SCRATCH_BYTES) catch return error.OutOfMemory;
    defer allocator.free(scratch);

    const reader = decomp.reader();
    var total: usize = 0;
    while (true) {
        const n = reader.read(scratch) catch return error.CorruptData;
        if (n == 0) break;

        total = std.math.add(usize, total, n) catch return error.LimitExceeded;
        if (total > WEBMASK_MAX_CHUNK_DECOMPRESSED) {
            return error.LimitExceeded;
        }
        out_buf.appendSlice(scratch[0..n]) catch return error.OutOfMemory;
    }
}

fn findWebFrameSvg(chunk: []const u8, playhead_ms: u32) status.LanError!?[]const u8 {
    var pos: usize = 0;
    var best_svg: ?[]const u8 = null;

    while (pos < chunk.len) {
        if (chunk.len - pos < 12) {
            if (pos == 0) return error.CorruptData;
            break;
        }
        const data_len: usize = std.mem.readInt(u32, chunk[pos..][0..4], .big);
        _ = std.mem.readInt(u32, chunk[pos + 4 ..][0..4], .big); // reserved
        const time_ms = std.mem.readInt(u32, chunk[pos + 8 ..][0..4], .big);

        const payload_start = pos + 12;
        const payload_end = std.math.add(usize, payload_start, data_len) catch return error.CorruptData;
        if (payload_end > chunk.len) return error.CorruptData;

        if (time_ms <= playhead_ms) {
            best_svg = chunk[payload_start..payload_end];
        }
        pos = payload_end;
    }

    return best_svg;
}

fn startsWithIgnoreCase(haystack: []const u8, prefix: []const u8) bool {
    if (haystack.len < prefix.len) return false;
    for (haystack[0..prefix.len], prefix) |a, b| {
        if (std.ascii.toLower(a) != std.ascii.toLower(b)) return false;
    }
    return true;
}

fn decodeBase64StripWhitespace(allocator: std.mem.Allocator, input: []const u8) status.LanError![]u8 {
    var clean = std.ArrayList(u8).init(allocator);
    defer clean.deinit();
    clean.ensureTotalCapacity(input.len) catch return error.OutOfMemory;

    for (input) |ch| {
        if (ch == ' ' or ch == '\t' or ch == '\r' or ch == '\n') continue;
        clean.appendAssumeCapacity(ch);
    }

    const decoded_len = std.base64.standard.Decoder.calcSizeForSlice(clean.items) catch {
        return error.CorruptData;
    };
    const out = allocator.alloc(u8, decoded_len) catch return error.OutOfMemory;
    errdefer allocator.free(out);
    std.base64.standard.Decoder.decode(out, clean.items) catch {
        return error.CorruptData;
    };
    return out;
}

const OpenTag = struct {
    attrs: []const u8,
    after: usize,
};

fn isTagNameChar(ch: u8) bool {
    return std.ascii.isAlphanumeric(ch) or ch == ':' or ch == '_' or ch == '-';
}

fn findTagEnd(s: []const u8, start: usize) ?usize {
    var i = start;
    var quote: u8 = 0;
    while (i < s.len) : (i += 1) {
        const ch = s[i];
        if (quote != 0) {
            if (ch == quote) quote = 0;
            continue;
        }
        if (ch == '"' or ch == '\'') {
            quote = ch;
            continue;
        }
        if (ch == '>') return i;
    }
    return null;
}

fn findOpenTag(svg: []const u8, name: []const u8) ?OpenTag {
    var pos: usize = 0;
    while (pos < svg.len) {
        const lt = std.mem.indexOfScalarPos(u8, svg, pos, '<') orelse return null;
        if (lt + 1 + name.len > svg.len) return null;
        if (std.mem.startsWith(u8, svg[lt + 1 ..], name)) {
            const after_name = lt + 1 + name.len;
            const sep = if (after_name < svg.len) svg[after_name] else 0;
            if (sep == ' ' or sep == '\t' or sep == '\r' or sep == '\n' or sep == '>' or sep == '/') {
                const gt = findTagEnd(svg, after_name) orelse return null;
                var attrs_end = gt;
                if (attrs_end > after_name and svg[attrs_end - 1] == '/') {
                    attrs_end -= 1;
                }
                return .{
                    .attrs = svg[after_name..attrs_end],
                    .after = gt + 1,
                };
            }
        }
        pos = lt + 1;
    }
    return null;
}

fn isXmlWs(ch: u8) bool {
    return ch == ' ' or ch == '\t' or ch == '\r' or ch == '\n';
}

fn findAttr(attrs: []const u8, name: []const u8) ?[]const u8 {
    var i: usize = 0;
    while (i < attrs.len) {
        while (i < attrs.len and isXmlWs(attrs[i])) : (i += 1) {}
        const key_start = i;
        while (i < attrs.len and !isXmlWs(attrs[i]) and attrs[i] != '=') : (i += 1) {}
        const key = attrs[key_start..i];
        while (i < attrs.len and isXmlWs(attrs[i])) : (i += 1) {}
        if (i >= attrs.len or attrs[i] != '=') continue;
        i += 1;
        while (i < attrs.len and isXmlWs(attrs[i])) : (i += 1) {}
        if (i >= attrs.len) return null;
        const quote = attrs[i];
        if (quote != '"' and quote != '\'') continue;
        i += 1;
        const val_start = i;
        while (i < attrs.len and attrs[i] != quote) : (i += 1) {}
        if (i >= attrs.len) return null;
        const val = attrs[val_start..i];
        i += 1;
        if (std.mem.eql(u8, key, name)) return val;
    }
    return null;
}

const NumParser = struct {
    s: []const u8,
    pos: usize = 0,

    fn skipSep(self: *NumParser) void {
        while (self.pos < self.s.len) {
            const ch = self.s[self.pos];
            if (isXmlWs(ch) or ch == ',') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peekNonSep(self: *NumParser) ?u8 {
        self.skipSep();
        if (self.pos >= self.s.len) return null;
        return self.s[self.pos];
    }

    fn nextNumber(self: *NumParser) ?f64 {
        self.skipSep();
        if (self.pos >= self.s.len) return null;

        const start = self.pos;
        if (self.s[self.pos] == '+' or self.s[self.pos] == '-') {
            self.pos += 1;
        }
        var saw_digit = false;
        while (self.pos < self.s.len and std.ascii.isDigit(self.s[self.pos])) : (self.pos += 1) {
            saw_digit = true;
        }
        if (self.pos < self.s.len and self.s[self.pos] == '.') {
            self.pos += 1;
            while (self.pos < self.s.len and std.ascii.isDigit(self.s[self.pos])) : (self.pos += 1) {
                saw_digit = true;
            }
        }
        if (!saw_digit) {
            self.pos = start;
            return null;
        }
        if (self.pos < self.s.len and (self.s[self.pos] == 'e' or self.s[self.pos] == 'E')) {
            const exp_save = self.pos;
            self.pos += 1;
            if (self.pos < self.s.len and (self.s[self.pos] == '+' or self.s[self.pos] == '-')) {
                self.pos += 1;
            }
            var saw_exp_digit = false;
            while (self.pos < self.s.len and std.ascii.isDigit(self.s[self.pos])) : (self.pos += 1) {
                saw_exp_digit = true;
            }
            if (!saw_exp_digit) {
                self.pos = exp_save;
            }
        }

        const val = std.fmt.parseFloat(f64, self.s[start..self.pos]) catch {
            self.pos = start;
            return null;
        };
        if (!std.math.isFinite(val)) return null;
        return val;
    }
};

fn parseViewBox(attrs: []const u8, out_width: u32, out_height: u32) status.LanError!ViewBox {
    if (findAttr(attrs, "viewBox")) |vb_str| {
        var np = NumParser{ .s = vb_str };
        const min_x = np.nextNumber() orelse return error.CorruptData;
        const min_y = np.nextNumber() orelse return error.CorruptData;
        const w = np.nextNumber() orelse return error.CorruptData;
        const h = np.nextNumber() orelse return error.CorruptData;
        if (w <= 0.0 or h <= 0.0) return error.CorruptData;
        return .{ .min_x = min_x, .min_y = min_y, .width = w, .height = h };
    }

    var w: f64 = @floatFromInt(out_width);
    var h: f64 = @floatFromInt(out_height);
    if (findAttr(attrs, "width")) |ws| {
        var np = NumParser{ .s = ws };
        if (np.nextNumber()) |val| {
            if (val <= 0.0) return error.CorruptData;
            w = val;
        }
    }
    if (findAttr(attrs, "height")) |hs| {
        var np = NumParser{ .s = hs };
        if (np.nextNumber()) |val| {
            if (val <= 0.0) return error.CorruptData;
            h = val;
        }
    }
    return .{ .min_x = 0.0, .min_y = 0.0, .width = w, .height = h };
}

fn pushPoint(
    pts: *std.ArrayList(Point),
    vb: ViewBox,
    sx: f64,
    sy: f64,
    x: f64,
    y: f64,
) status.LanError!void {
    if (pts.items.len >= MAX_PATH_VERTICES) return error.LimitExceeded;
    const px = (x - vb.min_x) * sx;
    const py = (y - vb.min_y) * sy;
    if (!std.math.isFinite(px) or !std.math.isFinite(py)) return;
    pts.append(.{ .x = px, .y = py }) catch return error.OutOfMemory;
}

fn finishSubpath(
    subpaths: *std.ArrayList(Subpath),
    start_opt: *?usize,
    pts_len: usize,
) status.LanError!void {
    if (start_opt.*) |start| {
        if (pts_len > start) {
            subpaths.append(.{ .start = start, .len = pts_len - start }) catch return error.OutOfMemory;
        }
        start_opt.* = null;
    }
}

fn parsePathData(
    d: []const u8,
    vb: ViewBox,
    sx: f64,
    sy: f64,
    pts: *std.ArrayList(Point),
    subpaths: *std.ArrayList(Subpath),
) status.LanError!void {
    var np = NumParser{ .s = d };
    var cmd: u8 = 0;
    var cur_x: f64 = 0.0;
    var cur_y: f64 = 0.0;
    var start_x: f64 = 0.0;
    var start_y: f64 = 0.0;
    var cur_subpath_start: ?usize = null;

    while (true) {
        const ch = np.peekNonSep() orelse break;
        if (std.ascii.isAlphabetic(ch)) {
            cmd = ch;
            np.pos += 1;
        } else if (cmd == 0) {
            return error.CorruptData;
        }

        switch (cmd) {
            'M', 'm' => {
                const x_raw = np.nextNumber() orelse break;
                const y_raw = np.nextNumber() orelse break;
                try finishSubpath(subpaths, &cur_subpath_start, pts.items.len);

                const is_rel = (cmd == 'm' and subpaths.items.len > 0);
                cur_x = if (is_rel) cur_x + x_raw else x_raw;
                cur_y = if (is_rel) cur_y + y_raw else y_raw;
                start_x = cur_x;
                start_y = cur_y;
                cur_subpath_start = pts.items.len;
                try pushPoint(pts, vb, sx, sy, cur_x, cur_y);

                // Subsequent coordinate pairs after M/m behave as L/l per SVG spec.
                cmd = if (cmd == 'M') 'L' else 'l';
            },
            'L', 'l' => {
                const x_raw = np.nextNumber() orelse break;
                const y_raw = np.nextNumber() orelse break;
                cur_x = if (cmd == 'l') cur_x + x_raw else x_raw;
                cur_y = if (cmd == 'l') cur_y + y_raw else y_raw;
                if (cur_subpath_start == null) {
                    cur_subpath_start = pts.items.len;
                }
                try pushPoint(pts, vb, sx, sy, cur_x, cur_y);
            },
            'H', 'h' => {
                const x_raw = np.nextNumber() orelse break;
                cur_x = if (cmd == 'h') cur_x + x_raw else x_raw;
                if (cur_subpath_start == null) {
                    cur_subpath_start = pts.items.len;
                }
                try pushPoint(pts, vb, sx, sy, cur_x, cur_y);
            },
            'V', 'v' => {
                const y_raw = np.nextNumber() orelse break;
                cur_y = if (cmd == 'v') cur_y + y_raw else y_raw;
                if (cur_subpath_start == null) {
                    cur_subpath_start = pts.items.len;
                }
                try pushPoint(pts, vb, sx, sy, cur_x, cur_y);
            },
            'C', 'c' => {
                const x1_raw = np.nextNumber() orelse break;
                const y1_raw = np.nextNumber() orelse break;
                const x2_raw = np.nextNumber() orelse break;
                const y2_raw = np.nextNumber() orelse break;
                const x_raw = np.nextNumber() orelse break;
                const y_raw = np.nextNumber() orelse break;
                const p0x = cur_x;
                const p0y = cur_y;
                const p1x = if (cmd == 'c') p0x + x1_raw else x1_raw;
                const p1y = if (cmd == 'c') p0y + y1_raw else y1_raw;
                const p2x = if (cmd == 'c') p0x + x2_raw else x2_raw;
                const p2y = if (cmd == 'c') p0y + y2_raw else y2_raw;
                const p3x = if (cmd == 'c') p0x + x_raw else x_raw;
                const p3y = if (cmd == 'c') p0y + y_raw else y_raw;
                if (cur_subpath_start == null) {
                    cur_subpath_start = pts.items.len;
                }
                for (1..BEZIER_SEGMENTS + 1) |step| {
                    const t = @as(f64, @floatFromInt(step)) / @as(f64, @floatFromInt(BEZIER_SEGMENTS));
                    const mt = 1.0 - t;
                    const x = mt * mt * mt * p0x + 3.0 * mt * mt * t * p1x + 3.0 * mt * t * t * p2x + t * t * t * p3x;
                    const y = mt * mt * mt * p0y + 3.0 * mt * mt * t * p1y + 3.0 * mt * t * t * p2y + t * t * t * p3y;
                    try pushPoint(pts, vb, sx, sy, x, y);
                }
                cur_x = p3x;
                cur_y = p3y;
            },
            'Q', 'q' => {
                const x1_raw = np.nextNumber() orelse break;
                const y1_raw = np.nextNumber() orelse break;
                const x_raw = np.nextNumber() orelse break;
                const y_raw = np.nextNumber() orelse break;
                const p0x = cur_x;
                const p0y = cur_y;
                const p1x = if (cmd == 'q') p0x + x1_raw else x1_raw;
                const p1y = if (cmd == 'q') p0y + y1_raw else y1_raw;
                const p2x = if (cmd == 'q') p0x + x_raw else x_raw;
                const p2y = if (cmd == 'q') p0y + y_raw else y_raw;
                if (cur_subpath_start == null) {
                    cur_subpath_start = pts.items.len;
                }
                for (1..BEZIER_SEGMENTS + 1) |step| {
                    const t = @as(f64, @floatFromInt(step)) / @as(f64, @floatFromInt(BEZIER_SEGMENTS));
                    const mt = 1.0 - t;
                    const x = mt * mt * p0x + 2.0 * mt * t * p1x + t * t * p2x;
                    const y = mt * mt * p0y + 2.0 * mt * t * p1y + t * t * p2y;
                    try pushPoint(pts, vb, sx, sy, x, y);
                }
                cur_x = p2x;
                cur_y = p2y;
            },
            'Z', 'z' => {
                try finishSubpath(subpaths, &cur_subpath_start, pts.items.len);
                cur_x = start_x;
                cur_y = start_y;
                cmd = 0;
            },
            else => return error.CorruptData,
        }
    }

    try finishSubpath(subpaths, &cur_subpath_start, pts.items.len);
}

fn parseRectElement(
    attrs: []const u8,
    vb: ViewBox,
    sx: f64,
    sy: f64,
    pts: *std.ArrayList(Point),
    subpaths: *std.ArrayList(Subpath),
) status.LanError!void {
    const w_str = findAttr(attrs, "width") orelse return;
    const h_str = findAttr(attrs, "height") orelse return;
    var wp = NumParser{ .s = w_str };
    var hp = NumParser{ .s = h_str };
    const w = wp.nextNumber() orelse return;
    const h = hp.nextNumber() orelse return;
    if (w <= 0.0 or h <= 0.0) return;

    var x: f64 = 0.0;
    var y: f64 = 0.0;
    if (findAttr(attrs, "x")) |xs| {
        var xp = NumParser{ .s = xs };
        if (xp.nextNumber()) |v| x = v;
    }
    if (findAttr(attrs, "y")) |ys| {
        var yp = NumParser{ .s = ys };
        if (yp.nextNumber()) |v| y = v;
    }

    const start = pts.items.len;
    try pushPoint(pts, vb, sx, sy, x, y);
    try pushPoint(pts, vb, sx, sy, x + w, y);
    try pushPoint(pts, vb, sx, sy, x + w, y + h);
    try pushPoint(pts, vb, sx, sy, x, y + h);
    subpaths.append(.{ .start = start, .len = pts.items.len - start }) catch return error.OutOfMemory;
}

fn parsePolygonPoints(
    points_attr: []const u8,
    vb: ViewBox,
    sx: f64,
    sy: f64,
    pts: *std.ArrayList(Point),
    subpaths: *std.ArrayList(Subpath),
) status.LanError!void {
    var np = NumParser{ .s = points_attr };
    const start = pts.items.len;
    while (true) {
        const x = np.nextNumber() orelse break;
        const y = np.nextNumber() orelse break;
        try pushPoint(pts, vb, sx, sy, x, y);
    }
    if (pts.items.len - start >= 3) {
        subpaths.append(.{ .start = start, .len = pts.items.len - start }) catch return error.OutOfMemory;
    } else {
        pts.items.len = start;
    }
}

// ---------- Test helpers (RFC 1951/1952 GZIP encoders without extra deps) ----------

fn testCrc32(bytes: []const u8) u32 {
    var crc: u32 = 0xFFFFFFFF;
    for (bytes) |b| {
        crc ^= b;
        for (0..8) |_| {
            const mask: u32 = if ((crc & 1) != 0) 0xEDB88320 else 0;
            crc = (crc >> 1) ^ mask;
        }
    }
    return ~crc;
}

fn testGzipStored(allocator: std.mem.Allocator, payload: []const u8) ![]u8 {
    var out = std.ArrayList(u8).init(allocator);
    errdefer out.deinit();

    try out.appendSlice(&.{ 0x1F, 0x8B, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF });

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

    var trailer: [8]u8 = undefined;
    std.mem.writeInt(u32, trailer[0..4], testCrc32(payload), .little);
    std.mem.writeInt(u32, trailer[4..8], @truncate(payload.len), .little);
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

fn testGzipZeroBomb(allocator: std.mem.Allocator, match_repeats: usize) ![]u8 {
    var out = std.ArrayList(u8).init(allocator);
    errdefer out.deinit();

    try out.appendSlice(&.{ 0x1F, 0x8B, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF });

    var bw = BitWriter{ .out = &out };
    try bw.writeBit(1); // BFINAL = 1
    try bw.writeBit(1); // BTYPE = 01 (fixed Huffman), LSB first
    try bw.writeBit(0);
    try bw.writeBitsMsb(0b00110000, 8); // literal 0
    for (0..match_repeats) |_| {
        try bw.writeBitsMsb(0b11000101, 8); // symbol 285 (length 258)
        try bw.writeBitsMsb(0b00000, 5); // distance code 0 (distance 1)
    }
    try bw.writeBitsMsb(0b0000000, 7); // symbol 256 (EOB)
    try bw.flush();

    // Trailer placeholder (decoder aborts on > 16 MiB before verifying trailer).
    var trailer = [_]u8{0} ** 8;
    const total_len = 1 + match_repeats * 258;
    std.mem.writeInt(u32, trailer[4..8], @truncate(total_len), .little);
    try out.appendSlice(&trailer);
    return out.toOwnedSlice();
}

fn testBuildWebMask(allocator: std.mem.Allocator, svg_payload: []const u8, time_ms: u32) ![]u8 {
    var chunk_raw = std.ArrayList(u8).init(allocator);
    defer chunk_raw.deinit();

    var fhdr: [12]u8 = undefined;
    std.mem.writeInt(u32, fhdr[0..4], @intCast(svg_payload.len), .big);
    std.mem.writeInt(u32, fhdr[4..8], 0, .big);
    std.mem.writeInt(u32, fhdr[8..12], time_ms, .big);
    try chunk_raw.appendSlice(&fhdr);
    try chunk_raw.appendSlice(svg_payload);

    const gz = try testGzipStored(allocator, chunk_raw.items);
    defer allocator.free(gz);

    var file = std.ArrayList(u8).init(allocator);
    errdefer file.deinit();

    try file.appendSlice(MAGIC);
    var hdr: [12]u8 = undefined;
    std.mem.writeInt(u32, hdr[0..4], 1, .big); // version = 1
    std.mem.writeInt(u32, hdr[4..8], 0, .big); // reserved
    std.mem.writeInt(u32, hdr[8..12], 1, .big); // count = 1
    try file.appendSlice(&hdr);

    var idx: [16]u8 = undefined;
    std.mem.writeInt(u64, idx[0..8], time_ms, .big);
    std.mem.writeInt(u64, idx[8..16], 32, .big); // 16B header + 16B index
    try file.appendSlice(&idx);
    try file.appendSlice(gz);
    return file.toOwnedSlice();
}

test "webmask SVG cutout inversion marks outer clear and hole occluded" {
    const svg =
        \\<svg viewBox="0 0 100 100"><path fill-rule="evenodd" d="M0,0 H100 V100 H0 Z M30,30 H70 V70 H30 Z"/></svg>
    ;
    const webmask = try testBuildWebMask(std.testing.allocator, svg, 100);
    defer std.testing.allocator.free(webmask);

    var decoder = MaskDecoder.init(std.testing.allocator);
    defer decoder.deinit();
    try decoder.load(@intFromEnum(LanMaskFormat.webmask), webmask);

    var out: [100]u8 = undefined;
    // Before first frame -> no mask.
    try std.testing.expectEqual(false, try decoder.rasterizeAt(50, 10, 10, &out));
    try std.testing.expectEqual(@as(u8, 0x00), out[55]);

    try std.testing.expectEqual(true, try decoder.rasterizeAt(100, 10, 10, &out));
    try std.testing.expectEqual(@as(u8, 0x00), out[0 * 10 + 0]); // outer clear
    try std.testing.expectEqual(@as(u8, 0x00), out[5 * 10 + 1]); // outer clear
    try std.testing.expectEqual(@as(u8, 0xFF), out[5 * 10 + 5]); // inner hole occluded
    try std.testing.expectEqual(@as(u8, 0xFF), out[3 * 10 + 3]); // inner hole corner occluded
    try std.testing.expectEqual(@as(u8, 0x00), out[9 * 10 + 9]); // outer clear
}

test "webmask supports base64 data uri SVG with bezier and rect" {
    const svg =
        \\<svg viewBox="0 0 10 10"><rect x="0" y="0" width="10" height="10"/><path d="M2,2 C8,2 8,2 8,2 Q8,8 8,8 L2,8 Z"/></svg>
    ;
    const b64_len = std.base64.standard.Encoder.calcSize(svg.len);
    const b64_buf = try std.testing.allocator.alloc(u8, b64_len);
    defer std.testing.allocator.free(b64_buf);
    _ = std.base64.standard.Encoder.encode(b64_buf, svg);

    const uri = try std.fmt.allocPrint(std.testing.allocator, "{s}{s}", .{ DATA_URI_PREFIX, b64_buf });
    defer std.testing.allocator.free(uri);

    const webmask = try testBuildWebMask(std.testing.allocator, uri, 0);
    defer std.testing.allocator.free(webmask);

    var decoder = MaskDecoder.init(std.testing.allocator);
    defer decoder.deinit();
    try decoder.load(@intFromEnum(LanMaskFormat.webmask), webmask);

    var out: [100]u8 = undefined;
    try std.testing.expectEqual(true, try decoder.rasterizeAt(0, 10, 10, &out));
    try std.testing.expectEqual(@as(u8, 0x00), out[0 * 10 + 0]); // outer clear
    try std.testing.expectEqual(@as(u8, 0xFF), out[5 * 10 + 5]); // inner hole occluded
}

test "mobmask unpacks 1bpp MSB-first bitmap with nearest-neighbor scaling" {
    var file = std.ArrayList(u8).init(std.testing.allocator);
    defer file.deinit();

    try file.appendSlice(MAGIC);
    var hdr: [12]u8 = undefined;
    std.mem.writeInt(u32, hdr[0..4], 1, .big); // version = 1
    std.mem.writeInt(u16, hdr[4..6], 4, .big); // width = 4
    std.mem.writeInt(u16, hdr[6..8], 2, .big); // height = 2
    std.mem.writeInt(u32, hdr[8..12], 1, .big); // frame_count = 1
    try file.appendSlice(&hdr);

    var t_bytes: [4]u8 = undefined;
    std.mem.writeInt(u32, t_bytes[0..4], 250, .big);
    try file.appendSlice(&t_bytes);
    // 4x2 = 8 bits MSB-first: row0 = 1010, row1 = 0101 -> 0b1010_0101 = 0xA5
    try file.append(0xA5);

    var decoder = MaskDecoder.init(std.testing.allocator);
    defer decoder.deinit();
    try decoder.load(@intFromEnum(LanMaskFormat.mobmask), file.items);

    var out: [32]u8 = undefined; // 8x4 (2x scale)
    try std.testing.expectEqual(true, try decoder.rasterizeAt(250, 8, 4, &out));
    try std.testing.expectEqual(@as(u8, 0xFF), out[0 * 8 + 0]);
    try std.testing.expectEqual(@as(u8, 0xFF), out[0 * 8 + 1]);
    try std.testing.expectEqual(@as(u8, 0x00), out[0 * 8 + 2]);
    try std.testing.expectEqual(@as(u8, 0xFF), out[0 * 8 + 4]);
    try std.testing.expectEqual(@as(u8, 0x00), out[2 * 8 + 0]);
    try std.testing.expectEqual(@as(u8, 0xFF), out[2 * 8 + 2]);
    try std.testing.expectEqual(@as(u8, 0xFF), out[3 * 8 + 7]);
}

test "mask rejects invalid magic and chunk count overflow" {
    var decoder = MaskDecoder.init(std.testing.allocator);
    defer decoder.deinit();

    var bad_magic = [_]u8{ 'N', 'O', 'P', 'E', 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0 };
    try std.testing.expectError(error.CorruptData, decoder.load(@intFromEnum(LanMaskFormat.webmask), &bad_magic));

    var too_many: [16]u8 = undefined;
    @memcpy(too_many[0..4], MAGIC);
    std.mem.writeInt(u32, too_many[4..8], 1, .big);
    std.mem.writeInt(u32, too_many[8..12], 0, .big);
    std.mem.writeInt(u32, too_many[12..16], @intCast(WEBMASK_MAX_CHUNKS + 1), .big);
    try std.testing.expectError(error.LimitExceeded, decoder.load(@intFromEnum(LanMaskFormat.webmask), &too_many));
}

test "webmask rejects gzip bomb exceeding 16 MiB" {
    // 1 + 65536 * 258 = 16,908,289 bytes (> 16 MiB).
    const bomb = try testGzipZeroBomb(std.testing.allocator, 65536);
    defer std.testing.allocator.free(bomb);

    var file = std.ArrayList(u8).init(std.testing.allocator);
    defer file.deinit();
    try file.appendSlice(MAGIC);
    var hdr: [12]u8 = undefined;
    std.mem.writeInt(u32, hdr[0..4], 1, .big);
    std.mem.writeInt(u32, hdr[4..8], 0, .big);
    std.mem.writeInt(u32, hdr[8..12], 1, .big);
    try file.appendSlice(&hdr);
    var idx: [16]u8 = undefined;
    std.mem.writeInt(u64, idx[0..8], 0, .big);
    std.mem.writeInt(u64, idx[8..16], 32, .big);
    try file.appendSlice(&idx);
    try file.appendSlice(bomb);

    var decoder = MaskDecoder.init(std.testing.allocator);
    defer decoder.deinit();
    try decoder.load(@intFromEnum(LanMaskFormat.webmask), file.items);

    var out: [4]u8 = undefined;
    try std.testing.expectError(error.LimitExceeded, decoder.rasterizeAt(0, 2, 2, &out));
}
