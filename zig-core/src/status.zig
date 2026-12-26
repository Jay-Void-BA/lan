pub const LanStatus = enum(i32) {
    ok = 0,
    err_invalid_arg = -1,
    err_out_of_range = -2,
    err_corrupt_data = -3,
    err_limit_exceeded = -4,
    err_out_of_memory = -5,
    err_capacity = -6,
};

pub const LanError = error{
    InvalidArg,
    OutOfRange,
    CorruptData,
    LimitExceeded,
    OutOfMemory,
    Capacity,
};

pub fn fromError(err: LanError) LanStatus {
    return switch (err) {
        error.InvalidArg => .err_invalid_arg,
        error.OutOfRange => .err_out_of_range,
        error.CorruptData => .err_corrupt_data,
        error.LimitExceeded => .err_limit_exceeded,
        error.OutOfMemory => .err_out_of_memory,
        error.Capacity => .err_capacity,
    };
}
