const std = @import("std");

extern fn malloc(size: usize) callconv(.c) ?*anyopaque;
extern fn free(ptr: ?*anyopaque) callconv(.c) void;

comptime {
    if (@sizeOf(usize) % @alignOf(usize) != 0) {
        @compileError("unsupported usize size/alignment layout");
    }
}

const vtable = std.mem.Allocator.VTable{
    .alloc = alloc,
    .resize = std.mem.Allocator.noResize,
    .remap = std.mem.Allocator.noRemap,
    .free = dealloc,
};

/// Returns an SDK-free allocator backed by libc `malloc` and `free`.
///
/// The raw pointer returned by `malloc` is stored in the `usize` word
/// immediately preceding the returned aligned address so arbitrary
/// power-of-two alignments can be freed safely.
pub fn allocator() std.mem.Allocator {
    return .{
        .ptr = undefined,
        .vtable = &vtable,
    };
}

fn alloc(
    _: *anyopaque,
    len: usize,
    alignment: std.mem.Alignment,
    _: usize,
) ?[*]u8 {
    if (len == 0) return null;

    const align_bytes = @max(alignment.toByteUnits(), @alignOf(usize));
    const header_size = @sizeOf(usize);
    const overhead = std.math.add(usize, align_bytes, header_size) catch return null;
    const total = std.math.add(usize, len, overhead) catch return null;

    const raw_ptr = malloc(total) orelse return null;
    const raw_addr = @intFromPtr(raw_ptr);
    const min_aligned = std.math.add(usize, raw_addr, header_size) catch {
        free(raw_ptr);
        return null;
    };
    const aligned_addr = std.mem.alignForward(usize, min_aligned, align_bytes);

    const slot: *usize = @ptrFromInt(aligned_addr - header_size);
    slot.* = raw_addr;

    return @ptrFromInt(aligned_addr);
}

fn dealloc(
    _: *anyopaque,
    memory: []u8,
    alignment: std.mem.Alignment,
    _: usize,
) void {
    if (memory.len == 0) return;
    _ = alignment;

    const aligned_addr = @intFromPtr(memory.ptr);
    const slot: *const usize = @ptrFromInt(aligned_addr - @sizeOf(usize));
    const raw_ptr: *anyopaque = @ptrFromInt(slot.*);
    free(raw_ptr);
}

test "c_alloc allocates and frees aligned memory" {
    const a = allocator();

    const ints = try a.alloc(u64, 32);
    defer a.free(ints);
    try std.testing.expectEqual(@as(usize, 0), @intFromPtr(ints.ptr) % @alignOf(u64));
    for (ints, 0..) |*item, i| {
        item.* = @as(u64, i) * 7 + 3;
    }
    for (ints, 0..) |item, i| {
        try std.testing.expectEqual(@as(u64, i) * 7 + 3, item);
    }

    const align_64 = std.mem.Alignment.fromByteUnits(64);
    const aligned_ptr = a.rawAlloc(128, align_64, @returnAddress()) orelse return error.OutOfMemory;
    defer a.rawFree(aligned_ptr[0..128], align_64, @returnAddress());
    try std.testing.expectEqual(@as(usize, 0), @intFromPtr(aligned_ptr) % 64);
    @memset(aligned_ptr[0..128], 0xA5);
    try std.testing.expectEqual(@as(u8, 0xA5), aligned_ptr[0]);
    try std.testing.expectEqual(@as(u8, 0xA5), aligned_ptr[127]);

    const align_1 = std.mem.Alignment.fromByteUnits(1);
    const tiny_ptr = a.rawAlloc(3, align_1, @returnAddress()) orelse return error.OutOfMemory;
    defer a.rawFree(tiny_ptr[0..3], align_1, @returnAddress());
    tiny_ptr[0] = 1;
    tiny_ptr[1] = 2;
    tiny_ptr[2] = 3;
    try std.testing.expectEqualSlices(u8, &[_]u8{ 1, 2, 3 }, tiny_ptr[0..3]);
}
