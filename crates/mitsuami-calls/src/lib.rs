//! mitsuami's model over the C API.
//!
//! [`table`] says how each property crosses the C API, both ways: it's
//! what mitsuami-ffi's setters and getters read, and what a plug-in's views
//! are set through. This crate links no core: in a plug-in, the host's core
//! is the only one.

pub mod events;
pub mod l10n;
pub mod layout;
mod menus;
mod surface;
pub mod table;
pub mod ui;

pub use mitsuami_sys as sys;
pub use ui::Calls;
