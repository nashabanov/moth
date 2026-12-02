pub mod controller;
pub mod lifecycle;
pub mod observations;
pub mod tunnel;

/// Maximum byte length of a single opaque session input.
pub const INPUT_LIMIT: usize = 1024 * 1024;
