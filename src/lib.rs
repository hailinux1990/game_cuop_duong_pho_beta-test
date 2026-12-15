//! LIBERTY STREET IV — an open-world third-person game written in pure Rust.
//!
//! The crate is split in two halves:
//!
//! * **Simulation** (`math`, `rng`, `texture`, `mesh`, `city`, `prefab`, `game`, `hud`)
//!   — deterministic, platform independent and fully testable on the host.
//! * **Rendering** (`gfx`) — a WebGL2 / GLES3 renderer written against a tiny
//!   graphics backend trait so the exact same code runs in the browser (wasm)
//!   and natively (headless screenshots / desktop).
//!
//! The look targets *Grand Theft Auto III*'s Liberty City: overcast grey light,
//! red-brick walk-ups with fire escapes, an elevated railway, harbour cranes,
//! sodium street lamps, and thick distance fog.

pub mod math;
pub mod rng;
pub mod texture;
pub mod mesh;

pub mod world;
pub mod prefab;
pub mod game;
pub mod hud;
pub mod gfx;

pub mod app;

#[cfg(target_arch = "wasm32")]
pub mod web;
