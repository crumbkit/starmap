//! starmap-resolve turns the binds of an application's declared variables
//! into values, for the program that starts the application, such as a
//! host or `starmap run`.
//!
//! [`resolve`] takes each variable of a [`starmap::Spec`] from the
//! [`Context`] a host builds: the caller's own values, the [`Places`] that
//! fill a path template, each [`Provider`] of a provided kind, and each
//! [`Resolver`] of secrets. It returns a [`Resolution`] whose bindings
//! [`starmap::check`] then checks, with a [`ResolveFailure`] for each
//! variable that could not be resolved. [`check_binds`] asks each
//! [`Provider`] to check the binds of its kind without resolving a value,
//! and returns a [`BindFailure`] for each bind a provider refuses.
//! [`expand`] fills one path template.
//!
//! The `one-password` feature adds `OnePassword`, which reads secrets
//! through the 1Password CLI, and the `keychain` feature adds `Keychain`,
//! which keeps generated secrets in the macOS Keychain. Neither feature is
//! on by default. The `agent` feature, on macOS and Linux, adds the
//! `agent` module, which reads 1Password values from a per-user agent when
//! one is running. Each `agent::AgentError` has a failure code of the form
//! `starmap::<area>::<name>`, such as `starmap::agent::off`, which a host
//! prints as it is.

#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "BASE-5: test code"))]

#[cfg(all(feature = "agent", any(target_os = "macos", target_os = "linux")))]
pub mod agent;
#[cfg(feature = "keychain")]
mod keychain;
#[cfg(feature = "one-password")]
mod lock;
#[cfg(feature = "one-password")]
mod one_password;
mod places;
#[cfg(feature = "one-password")]
mod process;
mod resolve;
mod traits;

#[cfg(feature = "keychain")]
pub use keychain::Keychain;
#[cfg(feature = "one-password")]
pub use one_password::OnePassword;

pub use places::{AppName, LabelError, Places, WorkspaceName, expand};
pub use resolve::{
    BindFailure, Context, Resolution, ResolveFailure, ResolveProblem, check_binds, resolve,
};
pub use traits::{Cacheable, Lookup, Provider, ProviderError, Resolver, SecretError, Slot};
