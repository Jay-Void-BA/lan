use thiserror::Error;

pub const LAN_OK: i32 = 0;
pub const LAN_ERR_INVALID_ARG: i32 = -1;
pub const LAN_ERR_OUT_OF_RANGE: i32 = -2;
pub const LAN_ERR_CORRUPT_DATA: i32 = -3;
pub const LAN_ERR_LIMIT_EXCEEDED: i32 = -4;
pub const LAN_ERR_OUT_OF_MEMORY: i32 = -5;
pub const LAN_ERR_CAPACITY: i32 = -6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum ZigError {
    #[error("invalid argument")]
    InvalidArg,
    #[error("offset or length out of range")]
    OutOfRange,
    #[error("corrupt data")]
    CorruptData,
    #[error("limit exceeded")]
    LimitExceeded,
    #[error("out of memory")]
    OutOfMemory,
    #[error("capacity exceeded")]
    Capacity,
    #[error("unknown zig core error code: {0}")]
    Unknown(i32),
}

pub fn check_status(code: i32) -> Result<(), ZigError> {
    match code {
        LAN_OK => Ok(()),
        LAN_ERR_INVALID_ARG => Err(ZigError::InvalidArg),
        LAN_ERR_OUT_OF_RANGE => Err(ZigError::OutOfRange),
        LAN_ERR_CORRUPT_DATA => Err(ZigError::CorruptData),
        LAN_ERR_LIMIT_EXCEEDED => Err(ZigError::LimitExceeded),
        LAN_ERR_OUT_OF_MEMORY => Err(ZigError::OutOfMemory),
        LAN_ERR_CAPACITY => Err(ZigError::Capacity),
        other => Err(ZigError::Unknown(other)),
    }
}
