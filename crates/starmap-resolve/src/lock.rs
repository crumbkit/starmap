//! The one module of starmap-resolve that takes a `std::sync` lock
//! (BASE-50), so the decision about a poisoned lock has one home.
//!
//! A lock is poisoned when a thread panicked while it held the lock. Each
//! lock that starmap-resolve takes guards data whose every write is one
//! step, so a panic cannot leave the data half-changed:
//!
//! - process.rs keeps a run's standard output in a buffer that one
//!   `extend_from_slice` fills and one `take` empties.
//! - one_password.rs and agent/resolver.rs keep, per thread, the values
//!   that `Resolver::prepare` readied and the warnings of the agent. Each
//!   write is one insert, remove, push or pop of a whole entry.
//!
//! [`lock`] therefore recovers a poisoned lock with
//! `PoisonError::into_inner`. A lock whose data holds an invariant across
//! several steps must not use it; it turns poisoning into a typed error
//! instead (BASE-7).

use std::sync::{Mutex, MutexGuard, PoisonError};

/// Takes `mutex`'s lock. Every lock that starmap-resolve takes guards data
/// that each write changes in one step, as the module comment lists, so a
/// poisoned lock still holds whole data and is taken anyway.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-50: this module is starmap-resolve's one owner of std::sync locks and of their poison recovery"
)]
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
