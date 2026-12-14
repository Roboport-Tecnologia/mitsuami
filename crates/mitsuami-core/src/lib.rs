//! mitsuami core: the retained node tree, layout, the turn and the backend
//! contract, which carry out the operations of the model's views.
//! Everything of the model (mitsuami-model) is here too, at the same paths.
//!
//! See [`docs/ARCHITECTURE.md`](https://github.com/Roboport-Tecnologia/mitsuami/blob/main/docs/ARCHITECTURE.md)
//! for the design.

pub mod backend;
pub mod command;
mod embedded;
mod engine;

pub use mitsuami_model::*;

pub use backend::{Backend, EventSink, TestHooks};
pub use command::Command;
pub use embedded::{Embedded, Pump};
pub use engine::{Core, NodeInfo, UiCore};
