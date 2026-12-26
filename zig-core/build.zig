const std = @import("std");

pub fn build(b: *std.Build) void {
    const target = b.standardTargetOptions(.{});
    const optimize = b.standardOptimizeOption(.{});

    const lib_mod = b.createModule(.{
        .root_source_file = b.path("src/lib.zig"),
        .target = target,
        .optimize = optimize,
        .pic = true,
        .stack_check = false,
    });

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

    const unit_tests = b.addTest(.{
        .root_module = test_mod,
    });
    // Link host libc for unit tests so extern "c" malloc/free resolve.
    unit_tests.linkLibC();

    const run_unit_tests = b.addRunArtifact(unit_tests);
    const test_step = b.step("test", "Run zig-core unit tests");
    test_step.dependOn(&run_unit_tests.step);
}
