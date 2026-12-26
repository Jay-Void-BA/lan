const std = @import("std");

const brotli_candidates = [_][]const u8{
    "vendor/brotli-dec/c/common/constants.c",
    "vendor/brotli-dec/c/common/context.c",
    "vendor/brotli-dec/c/common/dictionary.c",
    "vendor/brotli-dec/c/common/platform.c",
    "vendor/brotli-dec/c/common/shared_dictionary.c",
    "vendor/brotli-dec/c/common/transform.c",
    "vendor/brotli-dec/c/dec/bit_reader.c",
    "vendor/brotli-dec/c/dec/decode.c",
    "vendor/brotli-dec/c/dec/huffman.c",
    "vendor/brotli-dec/c/dec/prefix.c",
    "vendor/brotli-dec/c/dec/state.c",
    "vendor/brotli-dec/c/dec/static_init.c",
};

fn fileExists(b: *std.Build, rel_path: []const u8) bool {
    b.build_root.handle.access(rel_path, .{}) catch return false;
    return true;
}

pub fn build(b: *std.Build) void {
    const target = b.standardTargetOptions(.{});
    const optimize = b.standardOptimizeOption(.{});

    const has_brotli = fileExists(b, "vendor/brotli-dec/c/dec/decode.c");
    const options = b.addOptions();
    options.addOption(bool, "has_brotli", has_brotli);

    var brotli_files = std.ArrayList([]const u8).init(b.allocator);
    if (has_brotli) {
        for (brotli_candidates) |path| {
            if (fileExists(b, path)) {
                brotli_files.append(path) catch @panic("OOM");
            }
        }
    }

    const lib_mod = b.createModule(.{
        .root_source_file = b.path("src/lib.zig"),
        .target = target,
        .optimize = optimize,
        .pic = true,
        .stack_check = false,
    });
    lib_mod.addOptions("build_options", options);
    if (has_brotli) {
        lib_mod.addIncludePath(b.path("vendor/brotli-dec/c/include"));
        lib_mod.addIncludePath(b.path("vendor/freestanding_inc"));
        lib_mod.addCSourceFiles(.{
            .files = brotli_files.items,
            .flags = &.{
                "-std=c99",
                "-O2",
                "-fPIC",
                "-fno-stack-protector",
                "-DNDEBUG",
                "-fvisibility=hidden",
            },
        });
    }

    const lib = b.addStaticLibrary(.{
        .name = "zig_core",
        .root_module = lib_mod,
    });
    // Intentionally do NOT call lib.linkLibC() so cross-compilation for
    // Android, iOS, and iOS Simulator works SDK-free on Linux hosts.
    b.installArtifact(lib);
    b.installFile("include/zig_core.h", "include/zig_core.h");

    const test_mod = b.createModule(.{
        .root_source_file = b.path("src/lib.zig"),
        .target = target,
        .optimize = optimize,
    });
    test_mod.addOptions("build_options", options);
    if (has_brotli) {
        test_mod.addIncludePath(b.path("vendor/brotli-dec/c/include"));
        test_mod.addCSourceFiles(.{
            .files = brotli_files.items,
            .flags = &.{
                "-std=c99",
                "-O2",
                "-DNDEBUG",
            },
        });
    }

    const unit_tests = b.addTest(.{
        .root_module = test_mod,
    });
    // Link host libc for unit tests so extern "c" malloc/free resolve.
    unit_tests.linkLibC();

    const run_unit_tests = b.addRunArtifact(unit_tests);
    const test_step = b.step("test", "Run zig-core unit tests");
    test_step.dependOn(&run_unit_tests.step);
}
