//! Desktop-only parts of the node: the HTTP API, the command-line demos and the
//! in-process stress, chaos and benchmark scenarios. The protocol lives in `crci-core`.

pub mod api;
pub mod api_types;
pub mod bench;
pub mod bench_extended;
pub mod byzantine_behavior;
pub mod chaos;
pub mod crisis;
pub mod stress;
