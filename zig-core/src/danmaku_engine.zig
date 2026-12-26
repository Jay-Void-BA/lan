const std = @import("std");
const status = @import("status.zig");

pub const MODE_ROLLING: u8 = 1;
pub const MODE_BOTTOM: u8 = 4;
pub const MODE_TOP: u8 = 5;

const ROLLING_TAIL_GAP: f64 = 16.0;
const MAX_TRACKS: usize = 1024;
const DEFAULT_ACTIVE_CAP: usize = 256;

pub const LanDanmakuInput = extern struct {
    id: u64,
    start_ms: u32,
    duration_ms: u32,
    mode: u8,
    weight: u8,
    _pad: u16 = 0,
    color_rgb: u32,
    font_px: f32,
    measured_width: f32,
};

pub const LanDanmakuViewport = extern struct {
    width: f32,
    height: f32,
    line_height: f32,
    top_margin: f32,
    area_ratio: f32,
    density_limit: u32,
    speed_scale: f32,
};

pub const LanDanmakuPlacement = extern struct {
    id: u64,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    color_rgb: u32,
    alpha: f32,
    mode: u8,
    _pad: [3]u8 = .{ 0, 0, 0 },
};

comptime {
    if (@sizeOf(LanDanmakuInput) != 32) {
        @compileError("LanDanmakuInput size mismatch");
    }
    if (@sizeOf(LanDanmakuViewport) != 28) {
        @compileError("LanDanmakuViewport size mismatch");
    }
    if (@offsetOf(LanDanmakuPlacement, "mode") != 32) {
        @compileError("LanDanmakuPlacement mode offset mismatch");
    }
}

const ActiveSlot = struct {
    id: u64,
    start_ms: f64,
    end_ms: f64,
    speed: f64,
    width: f64,
    track: usize,
    color_rgb: u32,
    weight: u8,
    mode: u8,
};

const LowestKind = enum {
    rolling,
    top,
    bottom,
};

const LowestRef = struct {
    kind: LowestKind,
    idx: usize,
    slot: ActiveSlot,
};

fn sanitizeNonNeg(v: f32) f32 {
    if (!std.math.isFinite(v) or v < 0.0) return 0.0;
    return v;
}

fn sanitizeFinite(v: f64, fallback: f32) f32 {
    if (!std.math.isFinite(v)) return fallback;
    const narrowed: f32 = @floatCast(v);
    if (!std.math.isFinite(narrowed)) return fallback;
    return narrowed;
}

fn compareInput(_: void, lhs: LanDanmakuInput, rhs: LanDanmakuInput) bool {
    if (lhs.start_ms != rhs.start_ms) return lhs.start_ms < rhs.start_ms;
    if (lhs.weight != rhs.weight) return lhs.weight > rhs.weight;
    return lhs.id < rhs.id;
}

fn isLowerPriority(candidate: ActiveSlot, current: ActiveSlot) bool {
    if (candidate.weight != current.weight) return candidate.weight < current.weight;
    if (candidate.end_ms != current.end_ms) return candidate.end_ms < current.end_ms;
    return candidate.id > current.id;
}

pub fn validateViewport(vp: LanDanmakuViewport) bool {
    if (!std.math.isFinite(vp.width) or vp.width <= 0.0) return false;
    if (!std.math.isFinite(vp.height) or vp.height <= 0.0) return false;
    if (!std.math.isFinite(vp.line_height) or vp.line_height <= 0.0) return false;
    if (!std.math.isFinite(vp.top_margin) or vp.top_margin < 0.0) return false;
    if (!std.math.isFinite(vp.area_ratio) or vp.area_ratio <= 0.0 or vp.area_ratio > 1.0) return false;
    if (!std.math.isFinite(vp.speed_scale) or vp.speed_scale <= 0.0) return false;
    return true;
}

fn computeTrackCount(vp: LanDanmakuViewport) usize {
    const area_bottom = @as(f64, vp.height) * @as(f64, vp.area_ratio);
    const usable = area_bottom - @as(f64, vp.top_margin);
    if (!std.math.isFinite(usable) or usable <= 0.0) return 0;
    const raw_tracks = @floor(usable / @as(f64, vp.line_height));
    if (!std.math.isFinite(raw_tracks) or raw_tracks <= 0.0) return 0;
    const capped = @min(raw_tracks, @as(f64, @floatFromInt(MAX_TRACKS)));
    return @intFromFloat(capped);
}

pub const DanmakuEngine = struct {
    allocator: std.mem.Allocator,
    viewport: LanDanmakuViewport,
    configured: bool,
    num_tracks: usize,

    items: std.ArrayList(LanDanmakuInput),
    rolling_last: std.ArrayList(?ActiveSlot),
    top_tracks: std.ArrayList(?ActiveSlot),
    bottom_tracks: std.ArrayList(?ActiveSlot),
    active_rolling: std.ArrayList(ActiveSlot),

    next_index: usize,
    last_playhead_ms: u32,
    has_stepped: bool,

    pub fn init(allocator: std.mem.Allocator) DanmakuEngine {
        return .{
            .allocator = allocator,
            .viewport = .{
                .width = 0.0,
                .height = 0.0,
                .line_height = 0.0,
                .top_margin = 0.0,
                .area_ratio = 0.0,
                .density_limit = 0,
                .speed_scale = 1.0,
            },
            .configured = false,
            .num_tracks = 0,
            .items = std.ArrayList(LanDanmakuInput).init(allocator),
            .rolling_last = std.ArrayList(?ActiveSlot).init(allocator),
            .top_tracks = std.ArrayList(?ActiveSlot).init(allocator),
            .bottom_tracks = std.ArrayList(?ActiveSlot).init(allocator),
            .active_rolling = std.ArrayList(ActiveSlot).init(allocator),
            .next_index = 0,
            .last_playhead_ms = 0,
            .has_stepped = false,
        };
    }

    pub fn deinit(self: *DanmakuEngine) void {
        self.items.deinit();
        self.rolling_last.deinit();
        self.top_tracks.deinit();
        self.bottom_tracks.deinit();
        self.active_rolling.deinit();
        self.* = undefined;
    }

    pub fn configure(self: *DanmakuEngine, vp: LanDanmakuViewport) status.LanError!void {
        if (!validateViewport(vp)) return error.InvalidArg;

        const tracks = computeTrackCount(vp);
        self.rolling_last.resize(tracks) catch return error.OutOfMemory;
        self.top_tracks.resize(tracks) catch return error.OutOfMemory;
        self.bottom_tracks.resize(tracks) catch return error.OutOfMemory;

        const target_cap = self.desiredActiveCap(vp, self.items.items.len);
        self.active_rolling.ensureTotalCapacity(target_cap) catch return error.OutOfMemory;

        self.viewport = vp;
        self.configured = true;
        self.num_tracks = tracks;
        self.resetActiveState();
    }

    pub fn load(self: *DanmakuEngine, input: []const LanDanmakuInput) status.LanError!void {
        self.items.clearRetainingCapacity();
        self.items.ensureTotalCapacity(input.len) catch return error.OutOfMemory;

        for (input) |item| {
            if (item.duration_ms == 0) continue;
            if (item.mode != MODE_ROLLING and item.mode != MODE_BOTTOM and item.mode != MODE_TOP) continue;

            var clean = item;
            clean.font_px = sanitizeNonNeg(item.font_px);
            clean.measured_width = sanitizeNonNeg(item.measured_width);
            self.items.appendAssumeCapacity(clean);
        }

        std.sort.block(LanDanmakuInput, self.items.items, {}, compareInput);

        if (self.configured) {
            const target_cap = self.desiredActiveCap(self.viewport, self.items.items.len);
            self.active_rolling.ensureTotalCapacity(target_cap) catch return error.OutOfMemory;
        }
        self.resetActiveState();
    }

    pub fn seek(self: *DanmakuEngine, playhead_ms: u32) status.LanError!void {
        if (!self.configured) return error.InvalidArg;
        self.resetActiveState();
        try self.advanceTo(playhead_ms);
    }

    pub fn step(
        self: *DanmakuEngine,
        playhead_ms: u32,
        out_buf: []LanDanmakuPlacement,
    ) status.LanError!usize {
        if (!self.configured) return error.InvalidArg;

        if (!self.has_stepped) {
            self.resetActiveState();
            try self.advanceTo(playhead_ms);
        } else if (playhead_ms < self.last_playhead_ms) {
            self.resetActiveState();
            try self.advanceTo(playhead_ms);
        } else if (playhead_ms > self.last_playhead_ms) {
            try self.advanceTo(playhead_ms);
        }

        return self.emitPlacements(playhead_ms, out_buf);
    }

    fn desiredActiveCap(self: *const DanmakuEngine, vp: LanDanmakuViewport, item_count: usize) usize {
        _ = self;
        if (vp.density_limit > 0) {
            return @min(@as(usize, vp.density_limit), 4096);
        }
        const bounded = @min(item_count, 4096);
        return @max(DEFAULT_ACTIVE_CAP, bounded);
    }

    fn resetActiveState(self: *DanmakuEngine) void {
        @memset(self.rolling_last.items, null);
        @memset(self.top_tracks.items, null);
        @memset(self.bottom_tracks.items, null);
        self.active_rolling.clearRetainingCapacity();
        self.next_index = 0;
        self.last_playhead_ms = 0;
        self.has_stepped = false;
    }

    fn advanceTo(self: *DanmakuEngine, target_ms: u32) status.LanError!void {
        while (self.next_index < self.items.items.len) {
            const item = self.items.items[self.next_index];
            if (item.start_ms > target_ms) break;
            self.next_index += 1;

            const spawn_t: f64 = @floatFromInt(item.start_ms);
            self.pruneExpired(spawn_t);
            try self.placeItem(item, spawn_t);
        }

        self.pruneExpired(@floatFromInt(target_ms));
        self.last_playhead_ms = target_ms;
        self.has_stepped = true;
    }

    fn pruneExpired(self: *DanmakuEngine, now_ms: f64) void {
        var write_idx: usize = 0;
        for (self.active_rolling.items) |slot| {
            if (slot.end_ms > now_ms) {
                self.active_rolling.items[write_idx] = slot;
                write_idx += 1;
            }
        }
        self.active_rolling.items.len = write_idx;

        for (self.rolling_last.items) |*maybe_slot| {
            if (maybe_slot.*) |slot| {
                if (slot.end_ms <= now_ms) {
                    maybe_slot.* = null;
                }
            }
        }
        for (self.top_tracks.items) |*maybe_slot| {
            if (maybe_slot.*) |slot| {
                if (slot.end_ms <= now_ms) {
                    maybe_slot.* = null;
                }
            }
        }
        for (self.bottom_tracks.items) |*maybe_slot| {
            if (maybe_slot.*) |slot| {
                if (slot.end_ms <= now_ms) {
                    maybe_slot.* = null;
                }
            }
        }
    }

    fn activeCount(self: *const DanmakuEngine) usize {
        var count = self.active_rolling.items.len;
        for (self.top_tracks.items) |s| {
            if (s != null) count += 1;
        }
        for (self.bottom_tracks.items) |s| {
            if (s != null) count += 1;
        }
        return count;
    }

    fn findLowestActive(self: *const DanmakuEngine) ?LowestRef {
        var best: ?LowestRef = null;

        for (self.active_rolling.items, 0..) |slot, i| {
            if (best == null or isLowerPriority(slot, best.?.slot)) {
                best = .{ .kind = .rolling, .idx = i, .slot = slot };
            }
        }
        for (self.top_tracks.items, 0..) |maybe_slot, i| {
            if (maybe_slot) |slot| {
                if (best == null or isLowerPriority(slot, best.?.slot)) {
                    best = .{ .kind = .top, .idx = i, .slot = slot };
                }
            }
        }
        for (self.bottom_tracks.items, 0..) |maybe_slot, i| {
            if (maybe_slot) |slot| {
                if (best == null or isLowerPriority(slot, best.?.slot)) {
                    best = .{ .kind = .bottom, .idx = i, .slot = slot };
                }
            }
        }
        return best;
    }

    fn recomputeRollingLast(self: *DanmakuEngine, track: usize) void {
        var latest: ?ActiveSlot = null;
        for (self.active_rolling.items) |slot| {
            if (slot.track != track) continue;
            if (latest == null or slot.end_ms >= latest.?.end_ms) {
                latest = slot;
            }
        }
        self.rolling_last.items[track] = latest;
    }

    fn evictLowest(self: *DanmakuEngine, target: LowestRef) void {
        switch (target.kind) {
            .rolling => {
                _ = self.active_rolling.orderedRemove(target.idx);
                self.recomputeRollingLast(target.slot.track);
            },
            .top => self.top_tracks.items[target.idx] = null,
            .bottom => self.bottom_tracks.items[target.idx] = null,
        }
    }

    fn restoreLowest(self: *DanmakuEngine, target: LowestRef) void {
        switch (target.kind) {
            .rolling => {
                self.active_rolling.insertAssumeCapacity(target.idx, target.slot);
                self.recomputeRollingLast(target.slot.track);
            },
            .top => self.top_tracks.items[target.idx] = target.slot,
            .bottom => self.bottom_tracks.items[target.idx] = target.slot,
        }
    }

    fn placeItem(self: *DanmakuEngine, item: LanDanmakuInput, spawn_t: f64) status.LanError!void {
        if (self.num_tracks == 0) return;

        const limit = self.viewport.density_limit;
        if (limit > 0 and self.activeCount() >= @as(usize, limit)) {
            const lowest = self.findLowestActive() orelse return;
            if (item.weight <= lowest.slot.weight) return;

            self.evictLowest(lowest);
            errdefer self.restoreLowest(lowest);
            const placed = try self.tryPlace(item, spawn_t);
            if (!placed) {
                self.restoreLowest(lowest);
            }
            return;
        }

        _ = try self.tryPlace(item, spawn_t);
    }

    fn tryPlace(self: *DanmakuEngine, item: LanDanmakuInput, spawn_t: f64) status.LanError!bool {
        const vw: f64 = @floatCast(self.viewport.width);
        const width: f64 = @floatCast(item.measured_width);
        const dur: f64 = @floatFromInt(item.duration_ms);
        const speed_scale: f64 = @floatCast(self.viewport.speed_scale);

        switch (item.mode) {
            MODE_ROLLING => {
                const new_speed = ((vw + width) / dur) * speed_scale;
                const eff_dur = dur / speed_scale;
                const end_ms = spawn_t + eff_dur;
                if (!std.math.isFinite(new_speed) or !std.math.isFinite(end_ms) or new_speed <= 0.0) {
                    return false;
                }
                const max_tail = vw - ROLLING_TAIL_GAP;

                for (self.rolling_last.items, 0..) |maybe_prev, track| {
                    if (maybe_prev) |prev| {
                        if (spawn_t < prev.end_ms) {
                            const prev_elapsed = spawn_t - prev.start_ms;
                            const prev_right_tail = vw + prev.width - prev.speed * prev_elapsed;
                            const prev_remaining_ms = prev.end_ms - spawn_t;

                            // (a) Previous occupant's right tail must clear viewport.width - 16.0.
                            if (prev_right_tail > max_tail) continue;
                            // (b) New item must not overtake previous occupant before it exits left.
                            if (new_speed * prev_remaining_ms > max_tail) continue;
                        }
                    }

                    const slot = ActiveSlot{
                        .id = item.id,
                        .start_ms = spawn_t,
                        .end_ms = end_ms,
                        .speed = new_speed,
                        .width = width,
                        .track = track,
                        .color_rgb = item.color_rgb,
                        .weight = item.weight,
                        .mode = MODE_ROLLING,
                    };
                    self.active_rolling.append(slot) catch return error.OutOfMemory;
                    self.rolling_last.items[track] = slot;
                    return true;
                }
                return false;
            },
            MODE_TOP => {
                const end_ms = spawn_t + dur;
                if (!std.math.isFinite(end_ms)) return false;
                for (self.top_tracks.items, 0..) |*maybe_slot, track| {
                    if (maybe_slot.* != null) continue;
                    maybe_slot.* = .{
                        .id = item.id,
                        .start_ms = spawn_t,
                        .end_ms = end_ms,
                        .speed = 0.0,
                        .width = width,
                        .track = track,
                        .color_rgb = item.color_rgb,
                        .weight = item.weight,
                        .mode = MODE_TOP,
                    };
                    return true;
                }
                return false;
            },
            MODE_BOTTOM => {
                const end_ms = spawn_t + dur;
                if (!std.math.isFinite(end_ms)) return false;
                for (self.bottom_tracks.items, 0..) |*maybe_slot, track| {
                    if (maybe_slot.* != null) continue;
                    maybe_slot.* = .{
                        .id = item.id,
                        .start_ms = spawn_t,
                        .end_ms = end_ms,
                        .speed = 0.0,
                        .width = width,
                        .track = track,
                        .color_rgb = item.color_rgb,
                        .weight = item.weight,
                        .mode = MODE_BOTTOM,
                    };
                    return true;
                }
                return false;
            },
            else => return false,
        }
    }

    fn emitPlacements(
        self: *const DanmakuEngine,
        playhead_ms: u32,
        out_buf: []LanDanmakuPlacement,
    ) usize {
        if (out_buf.len == 0) return 0;

        const now_ms: f64 = @floatFromInt(playhead_ms);
        const vw: f64 = @floatCast(self.viewport.width);
        const vh: f64 = @floatCast(self.viewport.height);
        const lh: f64 = @floatCast(self.viewport.line_height);
        const top_m: f64 = @floatCast(self.viewport.top_margin);
        const area_bottom = vh * @as(f64, @floatCast(self.viewport.area_ratio));
        const height_f32 = sanitizeFinite(lh, 0.0);

        var written: usize = 0;

        for (self.active_rolling.items) |slot| {
            if (written >= out_buf.len) return written;
            const elapsed = now_ms - slot.start_ms;
            const x = sanitizeFinite(vw - slot.speed * elapsed, 0.0);
            const y = sanitizeFinite(top_m + @as(f64, @floatFromInt(slot.track)) * lh, 0.0);
            out_buf[written] = .{
                .id = slot.id,
                .x = x,
                .y = y,
                .width = sanitizeFinite(slot.width, 0.0),
                .height = height_f32,
                .color_rgb = slot.color_rgb,
                .alpha = 1.0,
                .mode = slot.mode,
            };
            written += 1;
        }

        for (self.top_tracks.items) |maybe_slot| {
            if (written >= out_buf.len) return written;
            if (maybe_slot) |slot| {
                const x = sanitizeFinite((vw - slot.width) * 0.5, 0.0);
                const y = sanitizeFinite(top_m + @as(f64, @floatFromInt(slot.track)) * lh, 0.0);
                out_buf[written] = .{
                    .id = slot.id,
                    .x = x,
                    .y = y,
                    .width = sanitizeFinite(slot.width, 0.0),
                    .height = height_f32,
                    .color_rgb = slot.color_rgb,
                    .alpha = 1.0,
                    .mode = slot.mode,
                };
                written += 1;
            }
        }

        for (self.bottom_tracks.items) |maybe_slot| {
            if (written >= out_buf.len) return written;
            if (maybe_slot) |slot| {
                const x = sanitizeFinite((vw - slot.width) * 0.5, 0.0);
                const raw_y = area_bottom - @as(f64, @floatFromInt(slot.track + 1)) * lh;
                const y = sanitizeFinite(@max(top_m, raw_y), 0.0);
                out_buf[written] = .{
                    .id = slot.id,
                    .x = x,
                    .y = y,
                    .width = sanitizeFinite(slot.width, 0.0),
                    .height = height_f32,
                    .color_rgb = slot.color_rgb,
                    .alpha = 1.0,
                    .mode = slot.mode,
                };
                written += 1;
            }
        }

        return written;
    }
};

fn testViewport() LanDanmakuViewport {
    return .{
        .width = 800.0,
        .height = 400.0,
        .line_height = 40.0,
        .top_margin = 10.0,
        .area_ratio = 1.0,
        .density_limit = 0,
        .speed_scale = 1.0,
    };
}

fn findById(placements: []const LanDanmakuPlacement, id: u64) ?LanDanmakuPlacement {
    for (placements) |p| {
        if (p.id == id) return p;
    }
    return null;
}

test "danmaku rejects invalid viewport and degenerate zero duration" {
    var engine = DanmakuEngine.init(std.testing.allocator);
    defer engine.deinit();

    var bad = testViewport();
    bad.width = 0.0;
    try std.testing.expectError(error.InvalidArg, engine.configure(bad));

    bad = testViewport();
    bad.height = -10.0;
    try std.testing.expectError(error.InvalidArg, engine.configure(bad));

    bad = testViewport();
    bad.line_height = std.math.nan(f32);
    try std.testing.expectError(error.InvalidArg, engine.configure(bad));

    bad = testViewport();
    bad.speed_scale = std.math.inf(f32);
    try std.testing.expectError(error.InvalidArg, engine.configure(bad));

    bad = testViewport();
    bad.area_ratio = 0.0;
    try std.testing.expectError(error.InvalidArg, engine.configure(bad));

    bad = testViewport();
    bad.area_ratio = 1.5;
    try std.testing.expectError(error.InvalidArg, engine.configure(bad));

    try engine.configure(testViewport());
    const items = [_]LanDanmakuInput{
        .{ .id = 1, .start_ms = 0, .duration_ms = 0, .mode = MODE_ROLLING, .weight = 5, .color_rgb = 0xFFFFFF, .font_px = 24, .measured_width = 100 },
        .{ .id = 2, .start_ms = 0, .duration_ms = 4000, .mode = MODE_ROLLING, .weight = 5, .color_rgb = 0xFFFFFF, .font_px = 24, .measured_width = std.math.nan(f32) },
    };
    try engine.load(&items);

    var out: [8]LanDanmakuPlacement = undefined;
    const n = try engine.step(0, &out);
    try std.testing.expectEqual(@as(usize, 1), n);
    try std.testing.expectEqual(@as(u64, 2), out[0].id);
    try std.testing.expect(std.math.isFinite(out[0].x));
    try std.testing.expect(std.math.isFinite(out[0].y));
    try std.testing.expect(std.math.isFinite(out[0].width));
    try std.testing.expectEqual(@as(f32, 0.0), out[0].width);

    // Degenerate tiny viewport where top_margin > height * area_ratio emits zero items safely.
    var tiny = testViewport();
    tiny.height = 10.0;
    tiny.top_margin = 50.0;
    try engine.configure(tiny);
    try std.testing.expectEqual(@as(usize, 0), try engine.step(0, &out));
}

test "danmaku rolling checks tail clearance and catch-up overtake" {
    var engine = DanmakuEngine.init(std.testing.allocator);
    defer engine.deinit();
    try engine.configure(testViewport());

    // Item 1: vw=800, w=100, dur=4000 -> speed=0.225 px/ms.
    // At t=200: right_tail = 800 + 100 - 45 = 855 > 784 -> fails tail clearance (a), so item 2 moves to track 1.
    // At t=1000: right_tail = 800 + 100 - 225 = 675 <= 784 (a passes), remaining = 3000ms.
    // Item 3 (fast): w=400, dur=4000 -> speed=0.3 px/ms; 0.3 * 3000 = 900 > 784 -> fails overtake (b), moves to track 1/2.
    // Item 4 (slow): w=40, dur=4000 -> speed=0.21 px/ms; 0.21 * 3000 = 630 <= 784 -> passes (a) & (b), reuses track 0!
    const items = [_]LanDanmakuInput{
        .{ .id = 1, .start_ms = 0, .duration_ms = 4000, .mode = MODE_ROLLING, .weight = 5, .color_rgb = 0xFFFFFF, .font_px = 24, .measured_width = 100 },
        .{ .id = 2, .start_ms = 200, .duration_ms = 4000, .mode = MODE_ROLLING, .weight = 5, .color_rgb = 0xFFFFFF, .font_px = 24, .measured_width = 100 },
        .{ .id = 3, .start_ms = 1000, .duration_ms = 4000, .mode = MODE_ROLLING, .weight = 6, .color_rgb = 0xFFFFFF, .font_px = 24, .measured_width = 400 },
        .{ .id = 4, .start_ms = 1000, .duration_ms = 4000, .mode = MODE_ROLLING, .weight = 5, .color_rgb = 0xFFFFFF, .font_px = 24, .measured_width = 40 },
    };
    try engine.load(&items);

    var out: [8]LanDanmakuPlacement = undefined;
    const n = try engine.step(1000, &out);
    try std.testing.expectEqual(@as(usize, 4), n);

    const p1 = findById(out[0..n], 1).?;
    const p2 = findById(out[0..n], 2).?;
    const p3 = findById(out[0..n], 3).?;
    const p4 = findById(out[0..n], 4).?;

    try std.testing.expectApproxEqAbs(@as(f32, 10.0), p1.y, 1e-4);
    try std.testing.expectApproxEqAbs(@as(f32, 50.0), p2.y, 1e-4);
    try std.testing.expectApproxEqAbs(@as(f32, 90.0), p3.y, 1e-4); // failed overtake on track 0 and tail/overtake on track 1
    try std.testing.expectApproxEqAbs(@as(f32, 10.0), p4.y, 1e-4); // reused track 0!
}

test "danmaku top and bottom fixed allocation and release" {
    var engine = DanmakuEngine.init(std.testing.allocator);
    defer engine.deinit();
    try engine.configure(testViewport());

    const items = [_]LanDanmakuInput{
        .{ .id = 10, .start_ms = 0, .duration_ms = 1000, .mode = MODE_TOP, .weight = 5, .color_rgb = 0xFF0000, .font_px = 24, .measured_width = 200 },
        .{ .id = 11, .start_ms = 100, .duration_ms = 1000, .mode = MODE_TOP, .weight = 5, .color_rgb = 0xFF0000, .font_px = 24, .measured_width = 100 },
        .{ .id = 12, .start_ms = 1000, .duration_ms = 1000, .mode = MODE_TOP, .weight = 5, .color_rgb = 0xFF0000, .font_px = 24, .measured_width = 100 },
        .{ .id = 20, .start_ms = 0, .duration_ms = 1000, .mode = MODE_BOTTOM, .weight = 5, .color_rgb = 0x00FF00, .font_px = 24, .measured_width = 160 },
        .{ .id = 21, .start_ms = 100, .duration_ms = 1000, .mode = MODE_BOTTOM, .weight = 5, .color_rgb = 0x00FF00, .font_px = 24, .measured_width = 120 },
    };
    try engine.load(&items);

    var out: [8]LanDanmakuPlacement = undefined;
    var n = try engine.step(500, &out);
    try std.testing.expectEqual(@as(usize, 4), n);

    const p10 = findById(out[0..n], 10).?;
    const p11 = findById(out[0..n], 11).?;
    const p20 = findById(out[0..n], 20).?;
    const p21 = findById(out[0..n], 21).?;

    // Centered horizontally: (800 - width) * 0.5
    try std.testing.expectApproxEqAbs(@as(f32, 300.0), p10.x, 1e-4);
    try std.testing.expectApproxEqAbs(@as(f32, 10.0), p10.y, 1e-4);
    try std.testing.expectApproxEqAbs(@as(f32, 350.0), p11.x, 1e-4);
    try std.testing.expectApproxEqAbs(@as(f32, 50.0), p11.y, 1e-4);

    // Bottom stacks bottom-up: area_bottom = 400.
    try std.testing.expectApproxEqAbs(@as(f32, 320.0), p20.x, 1e-4);
    try std.testing.expectApproxEqAbs(@as(f32, 360.0), p20.y, 1e-4);
    try std.testing.expectApproxEqAbs(@as(f32, 340.0), p21.x, 1e-4);
    try std.testing.expectApproxEqAbs(@as(f32, 320.0), p21.y, 1e-4);

    // At t=1000, item 10 expired so item 12 reclaims top track 0.
    n = try engine.step(1000, &out);
    try std.testing.expectEqual(@as(usize, 3), n);
    const p12 = findById(out[0..n], 12).?;
    try std.testing.expectApproxEqAbs(@as(f32, 10.0), p12.y, 1e-4);
}

test "danmaku density limit retains higher weight items" {
    var engine = DanmakuEngine.init(std.testing.allocator);
    defer engine.deinit();

    var vp = testViewport();
    vp.density_limit = 2;
    try engine.configure(vp);

    const items = [_]LanDanmakuInput{
        .{ .id = 1, .start_ms = 0, .duration_ms = 5000, .mode = MODE_ROLLING, .weight = 2, .color_rgb = 0xFFFFFF, .font_px = 24, .measured_width = 100 },
        .{ .id = 2, .start_ms = 0, .duration_ms = 5000, .mode = MODE_ROLLING, .weight = 9, .color_rgb = 0xFFFFFF, .font_px = 24, .measured_width = 100 },
        .{ .id = 3, .start_ms = 0, .duration_ms = 5000, .mode = MODE_ROLLING, .weight = 5, .color_rgb = 0xFFFFFF, .font_px = 24, .measured_width = 100 },
        .{ .id = 4, .start_ms = 500, .duration_ms = 5000, .mode = MODE_ROLLING, .weight = 8, .color_rgb = 0xFFFFFF, .font_px = 24, .measured_width = 100 },
    };
    try engine.load(&items);

    var out: [8]LanDanmakuPlacement = undefined;
    var n = try engine.step(100, &out);
    try std.testing.expectEqual(@as(usize, 2), n);
    try std.testing.expect(findById(out[0..n], 2) != null);
    try std.testing.expect(findById(out[0..n], 3) != null);
    try std.testing.expect(findById(out[0..n], 1) == null);

    // At t=500, weight 8 evicts weight 5.
    n = try engine.step(500, &out);
    try std.testing.expectEqual(@as(usize, 2), n);
    try std.testing.expect(findById(out[0..n], 2) != null);
    try std.testing.expect(findById(out[0..n], 4) != null);
    try std.testing.expect(findById(out[0..n], 3) == null);
}

test "danmaku backwards seek matches fresh step deterministically" {
    const items = [_]LanDanmakuInput{
        .{ .id = 1, .start_ms = 0, .duration_ms = 4000, .mode = MODE_ROLLING, .weight = 5, .color_rgb = 0x111111, .font_px = 24, .measured_width = 120 },
        .{ .id = 2, .start_ms = 300, .duration_ms = 3000, .mode = MODE_TOP, .weight = 7, .color_rgb = 0x222222, .font_px = 24, .measured_width = 150 },
        .{ .id = 3, .start_ms = 800, .duration_ms = 2500, .mode = MODE_BOTTOM, .weight = 4, .color_rgb = 0x333333, .font_px = 24, .measured_width = 180 },
        .{ .id = 4, .start_ms = 1200, .duration_ms = 4000, .mode = MODE_ROLLING, .weight = 6, .color_rgb = 0x444444, .font_px = 24, .measured_width = 90 },
    };

    var eng_a = DanmakuEngine.init(std.testing.allocator);
    defer eng_a.deinit();
    try eng_a.configure(testViewport());
    try eng_a.load(&items);

    var tmp: [8]LanDanmakuPlacement = undefined;
    _ = try eng_a.step(500, &tmp);
    _ = try eng_a.step(2000, &tmp);
    _ = try eng_a.step(4500, &tmp);

    // Implicit backwards seek via step(1500).
    var buf_a: [8]LanDanmakuPlacement = undefined;
    const count_a = try eng_a.step(1500, &buf_a);

    // Explicit seek(1500).
    try eng_a.seek(1500);
    var buf_seek: [8]LanDanmakuPlacement = undefined;
    const count_seek = try eng_a.step(1500, &buf_seek);

    // Fresh engine stepping directly to 1500.
    var eng_fresh = DanmakuEngine.init(std.testing.allocator);
    defer eng_fresh.deinit();
    try eng_fresh.configure(testViewport());
    try eng_fresh.load(&items);
    var buf_fresh: [8]LanDanmakuPlacement = undefined;
    const count_fresh = try eng_fresh.step(1500, &buf_fresh);

    try std.testing.expectEqual(count_fresh, count_a);
    try std.testing.expectEqual(count_fresh, count_seek);
    for (0..count_fresh) |i| {
        try std.testing.expectEqual(buf_fresh[i].id, buf_a[i].id);
        try std.testing.expectEqual(buf_fresh[i].x, buf_a[i].x);
        try std.testing.expectEqual(buf_fresh[i].y, buf_a[i].y);
        try std.testing.expectEqual(buf_fresh[i].id, buf_seek[i].id);
        try std.testing.expectEqual(buf_fresh[i].x, buf_seek[i].x);
        try std.testing.expectEqual(buf_fresh[i].y, buf_seek[i].y);
    }
}
