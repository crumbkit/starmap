//! The one module of the `starmap` command that reads the clock (BASE-5).
//! The rest of the command takes the time from [`now`] to start each
//! deadline.

use std::time::Instant;

/// Returns the monotonic clock's current instant.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-5: this module is the starmap command's one owner of the clock"
)]
pub(crate) fn now() -> Instant {
    Instant::now()
}
