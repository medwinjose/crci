# ADR 005: Cargo Workspace Split (`crci-core` / `crci-node`)

- **Date:** 2026-09-12
- **Status:** Accepted

## Context

The code started as one crate holding the protocol, the CLI, the HTTP API, demos and tests. The Android
app links the protocol as a shared library and should not carry desktop-only dependencies.

## Decision

Split into a Cargo workspace:

- `crates/crci-core`: library (`lib` + `cdylib`) with the protocol logic and the UniFFI exports.
- `crates/crci-node`: the CLI binary, helper binaries, integration tests and benchmark harnesses.

## Consequences

- Tests and benchmarks live in `crci-node` and depend on `crci-core` only through its public API.
- The HTTP API (`api.rs`, `api_types.rs`) and the demo, stress, chaos and benchmark code
  (`bench.rs`, `bench_extended.rs`, `stress.rs`, `chaos.rs`, `crisis.rs`, `byzantine_behavior.rs`) live in the
  library target of `crci-node`, so `axum`, `tower` and `uuid` are no longer dependencies of `crci-core` and the
  Android library does not carry a web server. `clap` is reached only through the `bindgen` feature (the
  Kotlin binding generator), which is off by default. `tokio` stays because the runtime and the TCP transport
  use it; its feature set is still `full`.
- The in-process simulator (`mesh.rs`) and the application pipeline (`integration.rs`) stay in `crci-core`:
  the node and many tests use them and they have no heavy dependencies.
