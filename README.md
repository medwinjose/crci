# CRCI — Crisis Response Communication Infrastructure

[![CI](https://github.com/medwinjose/crci/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/medwinjose/crci/actions/workflows/ci.yml) [![License](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](https://opensource.org/licenses/Apache-2.0) [![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org/) [![DOI](https://zenodo.org/badge/DOI/10.5281/zenodo.23033990.svg)](https://doi.org/10.5281/zenodo.23033990)

**A peer-to-peer mesh protocol, written in Rust, in which every node detects and isolates misbehaving
neighbours on its own — no central server, no voting rounds, no global consensus.**

---

## The Problem

When a disaster strikes, cellular towers and internet links are often the first things to fail, at the
moment coordination matters most. Ad-hoc mesh networks of phones and radios can restore reachability,
but an open mesh has no gatekeeper. Any participant can replay old alerts to trigger false alarms,
forward tampered messages, or flood its neighbours.

The classical answer, Byzantine fault-tolerant consensus such as PBFT, assumes a stable, known membership
and exchanges O(n²) messages per agreement round. Neither assumption holds on intermittently connected,
low-bandwidth links (LoRa runs at a few kbit/s), where nodes join, leave and partition constantly.

## The Solution

CRCI moves misbehaviour isolation **into the gossip layer itself** and makes it **purely local**:

- **Every message is signed.** Each node has an Ed25519 key pair, and its node ID is derived from the
  public key; messages carry the author's public key, a signature and a sequence number. A message whose
  origin is not the ID of the key that signed it is rejected like a forgery.
- **Each node keeps its own reputation score for each neighbour.** Only violations a receiver can verify
  by itself count against a neighbour: replaying a message it already sent or forwarding an invalid
  signature. On TCP a neighbour is identified by the node ID of the key it proves in a challenge-response
  handshake, so one peer cannot get another struck by claiming its ID.
- **Three strikes isolate.** A neighbour starts at 0.5 and loses 0.15 per strike; below 0.1 it is banned
  locally. The same message arriving through a *different* neighbour is ordinary gossip redundancy and is
  never penalised.
- **Reordering is tolerated.** A sliding-window replay filter (W = 64) accepts late packets inside the
  window; packets older than the window are dropped without a strike, since an honest neighbour can
  deliver old messages after a partition.
- **Partitions heal without penalties.** After a partition a node asks its neighbours for what it missed
  with a signed digest; their answers never count against them, while unsolicited repeats still do.
- **No coordination.** No voting, no membership protocol, no global state: dissemination stays O(n) per
  message, and every node keeps working while partitioned.

| Design decision | Instead of | Why | Record |
|---|---|---|---|
| Local reputation and isolation | PBFT-style consensus | No membership requirement; O(n) instead of O(n²) traffic | [ADR 002](docs/adr/002-reputation-over-pbft.md) |
| Custom transport behind a `Transport` trait | A general-purpose P2P framework | Small, auditable networking layer; another medium would plug in behind the same trait | [ADR 001](docs/adr/001-custom-tcp-transport.md) |
| Hash-chained local state | CRDTs | Ordered, tamper-evident record of what a node has seen | [ADR 003](docs/adr/003-merkle-over-crdt.md) |

## Architecture

[![CRCI node architecture: neighbour nodes and the Android app enter through crci-core, where NodeRuntime applies six checks in order; failed duplicate, signature and replay checks cost the neighbour a strike in the local reputation](docs/architecture/crci-architecture.svg)](docs/architecture/crci-architecture.svg)

Every incoming message, in-process or over TCP, passes through the same checks in `NodeRuntime`. A violation
the node can verify by itself costs the sending neighbour 0.15 reputation; over-budget and stale messages are
only dropped. Details: [docs/architecture.md](docs/architecture.md).

## Results

Main results, from real `crci-node` processes emulated on one host (up to 100 nodes, up to 20 % packet loss
per hop; settings and further sets in the table below):

- **Replay isolation:** a replaying node was banned by all its neighbours in 162 of 162 runs (median 2.0–2.2 s),
  and no honest node was banned.
- **Many replayers:** with 10–45 % of the nodes replaying, all 3 958 honest neighbour links banned their replayer.
- **Baselines:** a static token bucket and plain gossip isolated no replayer.
- **Reordering:** late or stale packets never count against a neighbour; packets more than W behind
  are dropped instead of delivered.
- **Paced replays:** reputation recovers with elapsed time only (one strike forgiven per 300 s, never
  above the initial score) and two strikes within 300 s damp recovery. In a 6-hour simulated sweep an
  adversary replaying more often than every 300 s is banned; one pacing at 300 s or slower is never banned
  but gets at most 12 replays per hour past admission, each detected and dropped. Proved for any network
  size: no identity that stays unbanned takes more than 14 strikes in any hour, three strikes within 100 s
  always ban, and a ban lasts 300–500 s ([analytical bounds](docs/formal-verification.md#analytical-bounds)).
  Before this change, an adversary replaying every 20 s was never banned.

**Emulation testbed** (real `crci-node` processes over TCP in Linux network namespaces with `tc netem`,
emulated on one host; three seeds per configuration, every run within the testbed's fidelity checks):

| Setting | Result |
|---|---|
| 20–500 nodes, random geometric and 4-regular topologies, a relay replaying every message | Banned by all its neighbours in every run (≈ 2 s at 1 msg/s); 0 honest nodes banned; every honest message delivered after the ban, also to nodes that relied on the evicted relay |
| Packet loss 0–20 %, delay 40 ± 15 ms, reordering up to 15 % (162 runs) | 0 honest nodes banned at any loss level; median eviction 2.0–2.2 s; with 60 s to recover, every message reached every honest node at 20 % loss (final build, 18 runs at 20 % loss: slowest delivery 20.8 s, p99 3.8 s; over earlier sets the worst case ranged 17.5–55.8 s and the p99 2.4–9 s, see [the repeat sets](docs/benchmarks.md#the-latency-tail-at-20--loss-over-repeat-sets)) |
| A replayer that keeps its rate budget empty | Banned by all 10 neighbours, median 12–16 ms per run, slowest 161 ms (before: never banned, honest delivery 32–49 %) |
| A node flooding fresh, validly signed messages at 40 msg/s | Honest delivery 100 % (before the per-origin budget: 82–98 %) |
| Offered load | No honest message dropped at 16 msg/s network-wide; one node can sustain at most 5 msg/s |
| 20 % or 50 % of the links going down and up every 5–10 s, with and without a replayer (102 runs) | 0 honest nodes banned or struck; every message delivered to every node; the replayer banned by all neighbours within 8.1 s |
| One adversary host with any number of keys: forged signatures from 8 connections per target with a new key after each ban, a flood of fresh messages from new origins, idle connections to every node (24 runs, limits per address on and off) | 0 honest nodes banned. Per target, 819 forged signatures checked in 130 s with the limits (3 per handshake the host may open) against 3 477 without; 2 607 flood messages accepted (bound 2 620) against 10 053, honest delivery 1.00 against 0.957 ([details](docs/benchmarks.md#an-adversary-host-with-free-identities)) |
| 10–45 % of the nodes replaying, N = 20/50/100 (90 runs) | Every honest neighbour of every replayer bans it (3 958 of 3 958), median ≈ 2 s, 0 honest nodes banned; honest delivery inside the connected part 100 %. Removing up to 45 % of the nodes can cut honest nodes off: 27 of 72 runs, see the [partition probabilities](docs/benchmarks.md#share-of-replaying-nodes) |

Every number above links back to a raw data file and the exact command in
[docs/benchmarks.md](docs/benchmarks.md). Four summary figures, each marked emulation or simulation, are in
[docs/figures](docs/figures) ([how they are made](docs/benchmarks.md#figures)).

## Engineering

- **Rust workspace:** `crci-core` (protocol library, also built as a shared library) and `crci-node`
  (CLI node, HTTP API, integration tests, benchmark harnesses).
- **Security:** Ed25519 signatures (`ed25519-dalek`), AES-256-GCM encrypted local storage with an
  Argon2id-derived key, rate limits and connection admission charged per network address.
- **Interfaces:** HTTP + WebSocket API on the local machine ([OpenAPI](docs/openapi.json)), Prometheus
  metrics, and an Android app that calls the Rust core directly through UniFFI-generated Kotlin bindings.
- **Verification:** unit and integration test suite, property-based tests (proptest) showing that honest
  reordering within the replay window never costs a relay reputation or loses a message, TLA+ models of the isolation protocol, exhaustively model-checked on small instances for safety and delivery and tied to the code by replaying TLC's transitions and behaviours through the real runtime,
  analytical bounds on the reputation and strike rules with written proofs, each reputation bound also checked against the code
  ([docs/formal-verification.md](docs/formal-verification.md)), and a Linux network-namespace test with
  `tc netem` delay and loss in CI.
- **CI:** formatting, Clippy with warnings denied, the full test suite on Ubuntu and Windows,
  cross-compilation for ARMv7 and AArch64 (Raspberry Pi), a documentation check, and model checking of the
  TLA+ specifications (the quick configurations) with a check that the replayed exports are current.

## Quick start

Requires a stable Rust toolchain.

```bash
git clone https://github.com/medwinjose/crci.git
cd crci
cargo build --workspace
cargo test --workspace
```

Run a node (HTTP API on 127.0.0.1:8080), then send it a message from a second terminal:

```bash
cargo run -p crci-node --bin crci-node -- --listen 127.0.0.1:7001 --label node-a
cargo run -p crci-node --bin crci-node -- --send "hello" --to 127.0.0.1:7001 --label node-b
```

Reproduce the benchmarks:

```bash
cargo bench -p crci-node --bench byzantine_bench
cargo bench -p crci-node --bench ablation_bench
cargo bench -p crci-node --bench recovery_bench
```

Re-run every experiment from a clean checkout (Linux, root for the network namespaces; about 20 h and
30-40 GB of run logs; see [scripts/testbed/README.md](scripts/testbed/README.md)):

```bash
make reproduce OUT=/tmp/crci-testbed
```

Re-run every model-checking configuration (needs Java 11+; about 85 min on 12 cores):

```bash
make tla
```

## Research status and roadmap

CRCI is an active research project. The isolation pipeline runs in the node runtime used by both the
networked TCP node and the test suite. Done: a network-emulation testbed of real processes (20–500
nodes, loss, delay, jitter, reordering, attacker variants, invalid-signature floods, link flapping, defence baselines and ablations, and a sweep of the share of replaying nodes up to 45 %) and an in-process simulation of up to 5 000
nodes, cross-checked against the testbed ([results](docs/benchmarks.md#in-process-simulation-up-to-5-000-nodes)).
Node IDs are derived from public keys, so no node can claim another's ID, and a node started with
`--key-file` keeps its ID across restarts. Every measurement in the final data set, including the limits per address and the floors for forgotten origins,
comes from one node build ([final data set](docs/benchmarks.md#final-build-every-data-set-on-one-binary),
[adversary-host results](docs/benchmarks.md#an-adversary-host-with-free-identities)).

Keys are free, so a TCP node charges its connection, handshake, frame and message limits to each sender's
network address rather than its key: one machine gains nothing from more keys
([proof](docs/formal-verification.md#analytical-bounds), Theorem 6).
Out of scope: omission (a neighbour that drops or withholds messages is not isolated), adversaries with many
network addresses, colluding adversaries, and radio links (TCP is the only transport). A replayer slower than one
replay per 300 s is not isolated. Known gaps are tracked in [docs/threat-model.md](docs/threat-model.md).

## Repository layout

| Path | Contents |
|---|---|
| `crates/crci-core` | Protocol library: runtime, reputation, replay filter, cryptography, storage, transports |
| `crates/crci-node` | CLI node, HTTP API, integration tests, benchmark harnesses, simulator |
| `crci-android` | Android app using the Rust core through UniFFI |
| `docs` | Architecture, threat model, benchmarks, ADRs, TLA+ model, raw evidence ([index](docs/README.md)) |
| `scripts` | Testbed, simulation, figure, build and documentation-check scripts |

## Paper and citation

**CRCI: Local Reputation-Based Fault Isolation for Ad-Hoc Gossip Communication** — Medwin Jose,
Vellore Institute of Technology, Bhopal.

- Preprint: [doi.org/10.5281/zenodo.23032042](https://doi.org/10.5281/zenodo.23032042)
  (single-process evaluation; the results above replace its figures)
- Software archive (all versions): [doi.org/10.5281/zenodo.23033990](https://doi.org/10.5281/zenodo.23033990)

Citation metadata is in [CITATION.cff](CITATION.cff).

## License

Apache License 2.0. See [LICENSE](LICENSE).
