#![allow(clippy::double_must_use)]

pub mod aeda;
pub mod battery;
pub mod discovery;
pub mod error;
pub mod ffi;
pub mod identity;
pub mod integration;
pub mod merkle;
pub mod mesh;
pub mod message;
pub mod metrics;
pub mod node;
pub mod replay;
pub mod routing;
pub mod runtime;
pub mod security;
pub mod storage;
pub mod sybil;
pub mod transport;
pub mod ttl;
pub mod validation;
pub mod wasm;

uniffi::setup_scaffolding!("crci_core");
