//! Public crate entrypoint for `dobt`.
//!
//! Reusable package code lives under `src/dobt/`. The mock SQLite /
//! Postgres walkthrough lives separately under `examples/demo/`.

mod dobt;

pub use dobt::*;
pub use dobt_macros::{db_tx_adapter, runtime_adapter_for};
