//! The one module of starmap-resolve that reads the clock (BASE-5). The
//! rest of the crate takes the time from [`now`], such as the start of a
//! deadline, and compares it with the deadlines it is given.

use std::time::Instant;
#[cfg(all(feature = "agent", any(target_os = "macos", target_os = "linux")))]
use std::time::SystemTime;

/// Returns the monotonic clock's current instant.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-5: this module is starmap-resolve's one owner of the clock"
)]
pub(crate) fn now() -> Instant {
    Instant::now()
}

/// Returns the wall clock's current time.
#[cfg(all(feature = "agent", any(target_os = "macos", target_os = "linux")))]
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-5: this module is starmap-resolve's one owner of the clock"
)]
pub(crate) fn wall() -> SystemTime {
    SystemTime::now()
}
