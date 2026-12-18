# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Entries before v2.1.0 are reconstructed from the
git history; `git log` is the complete record.

## [Unreleased]

### Removed
- The web dashboard (`web/dashboard`), the Docker image, `docker-compose.yml` and the demo and chaos scripts that
  drove them (`scripts/demo.*`, `scripts/test_demo.*`, `scripts/chaos.sh`). The dashboard could not read the
  node's API from a browser (no CORS headers), showed no alert when the node banned a peer, and its build failed;
  the image pinned a Rust version older than the dependencies need.
- The scripted demonstration that `crci-node` ran with no arguments (it now prints its options), and the modules
  only it used: `bench`, `bench_extended`, `stress`, `chaos`, `crisis` (crci-node) and `wasm`, `discovery`
  (crci-core), plus the demo-only parts of `security` (audit log, payload audit, priority queue, weighted rescue
  counter).
- The BLE and LoRa transport stubs and the transport multiplexer: none carried a message. TCP is the only
  transport; the `Transport` trait stays.
- The stand-alone `byzantine_agent` (the same adversary is `crci-node --byzantine`) and `adv_client` binaries.
- The HTTP endpoints `/simulate/panic` and `/api/v1/inject`: both answered as if a message had been queued and
  queued nothing.
- Two tests of toy models rather than of CRCI (`chaos_wan_100_tests`, which simulated its own nodes, and
  `spawn_panic_isolation_tests`, which tested the async runtime), and the tests of the removed code.
- Unused dependencies (`tower-http`, `tokio-util`, `async-trait`, `futures`, `thiserror`, `argon2`, `bincode` in
  `crci-node`; `futures` in `crci-core`).

### Changed
- The HTTP API listens on `127.0.0.1:8080` instead of every interface, and reports the crate version (it said
  0.1.0).
- `crci-core` no longer contains the HTTP API or the demo, stress, chaos and benchmark code: they moved to the
  library target of `crci-node`, and `axum`, `tower`, `tower-http`, `clap` and `uuid` are no longer
  dependencies of the protocol library that the Android app links. The Kotlin binding generator is built with
  `--features bindgen` (`bindings/kotlin/generate.sh` does this). Module paths change from `crci_core::api` etc.
  to `crci_node::api` etc.; the protocol and the wire format are unchanged.

### Security
- Anti-entropy keeps recovering lost messages when a node tracks more than 256 origins. Before, a digest listed the
  256 origins with the highest sequence numbers, which a signer chooses, and an answer carried the first 16
  missing messages by origin ID, so repeats of what the digest left out filled every answer and lost messages of
  later origins were not recovered; 300 signed messages under 300 keys were enough to cause it. A digest now
  lists the most active origins and a changing choice of the others, an answer gives every origin a turn in a changing order, and
  a node asks again early only after a full answer that brought something new. The TLA+ model's digest counts
  what a kept floor covers, as the code's does, and replayed behaviours now forget origins.
- A sync answer is sent only to a listener that authenticates as the requester. Before, a request could name a
  third node's address: the answerer sent that node messages it already had from it, and was struck and banned
  for them. One signed request from any peer was enough. A request whose ID does not name its author is not
  answered.
- Gossip leaves to each authenticated node at one address only. Before, a peer that forwarded its connections to
  another peer, or a node listed under two addresses, made the sender deliver every message twice and get banned.
- With `--key-file` a node keeps, encrypted in `FILE.relayed`, the highest sequence number accepted per origin, and
  after a restart does not relay messages its last run may have relayed. Before, a restarted relay caught up, relayed
  old messages again and was banned by its neighbours. SIGTERM now stops a node cleanly.
- A repeat is judged on authenticated fields only: a replay whose origin or type had been changed could look stale
  and was not struck.
- Message fields have size limits in `NodeRuntime` (`WireMessage::within_limits`); before, a validly signed message
  could carry up to 1 MiB in an ID or type, which the seen cache, the recent store and the log kept. Field checks run
  before any line prints a message's strings, which can no longer contain control characters. Lines about stale and
  rejected messages are limited per sender, and the node's sets of banned peers are bounded.
- The TCP listener keeps accepting after any accept error (it stopped for good on errors Linux reports for a pending
  connection, such as an unreachable host).
- The TCP listener and the message budget charge each source host (an IPv4 address or an IPv6 /64), not
  each key. Keys are free, so before one machine could take a fresh budget with every new identity, and
  one key could lock honest neighbours out of a node: the listener refused every connection once 100 were
  open, and authenticated connections may idle for 10 minutes, so 100 idle connections blocked every
  reconnect, sync request and sync answer to that node with no strike. Now a host holds at most 8
  connections (an identity 4) and opens 16, then 2 per second; frame pacing is shared by a host's
  connections; every identity of a host shares one message budget (20, then 20 per second); and a full
  listener admits a connection from a host with fewer connections than the largest host by closing that
  host's least recently active one, so a host with no connection is never refused. An honest node, one
  address with one key, never reaches these limits. Proved in `docs/formal-verification.md` (Lemma 3,
  Theorem 6) and measured on the testbed (`make host-attack`). `crci-node --per-host-limits off` keeps
  the old behaviour for experiments; `DialedConnection::connect_from` dials from a chosen address, and
  `examples/tcp_flood --sources N` spreads its connections over N loopback addresses.
- A node that forgets an origin (above 896 tracked origins) keeps its floor, the highest sequence number
  it accepted, in a table of 3 584 floors (oldest first out); every message of that origin at or below the
  floor is stale: dropped without a strike, never accepted, delivered or relayed again. Before, a forgotten
  origin's old message was accepted again and relayed, and a neighbour that still remembered the origin
  struck the relay for the repeat: on the testbed one host flooding fresh messages from new origins, inside
  its budget, got 9 honest nodes banned. Out-of-window messages are now dropped before they are charged to
  the per-origin budget. The filter of control messages (sync requests, chain-head announcements) keeps no
  floors: no honest node relays them. The TLA+ model keeps the floor too (new checks `floor-forgotten-delivery` and
  `floor-forgotten-framing` show what losing it costs; `origin-forgotten-*` now pass).
- Node IDs are derived from public keys: the first 16 bytes of SHA-256 over a domain tag and the Ed25519
  key, as 32 hex characters. A message is authentic only if its origin is the ID derived from the key that
  signed it, and the TCP handshake refuses a peer whose declared ID is not derived from the key it proved.
  Before, an origin ID was a free string pinned to the first key seen, so an adversary that announced an
  honest node's ID first made receivers drop that node's messages. Such a claim is now a forgery: dropped,
  and its sender struck like the sender of a bad signature. Key pinning is removed.

- Every record of the encrypted store is bound to its ID (associated data in AES-GCM), so a record cannot
  be copied under another ID; records written before this change are still read, and the next write of an
  ID replaces them. The Argon2id cost (19 MiB, 2 passes, 1 lane) is written out in the code instead of
  taken from the library's defaults, so a library upgrade cannot make existing key files unreadable.
  Rollback of the whole file to an older authentic copy is not detected (threat model, gap 13).

### Changed
- The charts have a print layout (`make_figures.py --compact`): one panel per topology for the latency
  chart, a legend above each panel, a marker per series, round axis ticks.
- The process tests find the node binary through `CARGO_BIN_EXE_crci-node` instead of guessing the target
  folder; a newer clippy's `needless_bool` and `irrefutable_let_patterns` findings are fixed (no behaviour
  change).
- Every data set in `docs/benchmarks.md` and the four figures are regenerated on one node binary built from
  the current source; the results are in `docs/evidence/final-2026-12-03/`, produced by one `make reproduce`
  from a fresh clone (20.8 h; 441 tests passed first), now including the adversary-host set. The earlier sets
  (`final-2026-11-12/`, `final-2026-11-09/`) predate the per-address limits, the framing fixes and the digest
  change above; all meet the same criteria and the safety outcomes are the same.
- `make reproduce` also runs the contact-trace replay and the benches (`make benches`: in-process eviction,
  Ed25519, recovery, message size, proof-of-work cost) and draws the figures from its own runs
  (`make run-figures`, `make_figures.py --data`); `make tla` stays a separate step (Java).

### Fixed
- `validate_node_config` (Android FFI) rejected every IPv6 listen address; it now accepts `host:port` with a
  numeric port and bracketed IPv6 (`[::1]:9000`).
- A node more than one sync answer behind a peer (16 messages) caught up only 16 messages per 30 s
  round: at 20 % packet loss a node with a single neighbour received its last messages 55.8 s late. A
  node now asks that peer again 8 s after an answer that filled a whole batch (once per such answer),
  in `crci-node` and in the simulation; the excuse rules are unchanged.
- The Ed25519 benchmark's invalid signature flipped a bit of R, which fails point decompression for
  about half of all keys and so measured a cheap early rejection in some runs (6.8 µs instead of
  about 35 µs); it now flips a bit of S, so verification always runs in full.
- Nine shell scripts, among them four testbed runners that `make reproduce` calls directly, were tracked
  without their executable bit, so `make reproduce` stopped at `make netem` on a fresh checkout. Every
  shell script and every Python script with a shebang is now executable, and `scripts/check-docs.sh`
  (run in CI) fails if a tracked shell script is not.

### Corrections to the published preprint (v1.0)
The preprint (doi.org/10.5281/zenodo.23032042) contained statements that the code or later measurements do
not support. The paper in preparation corrects them:
- The setup was described as a UDP loopback testbed. Every benchmark ran in one process against an in-memory
  inbox, with no sockets; the evaluation now uses real processes over TCP, with the emulation labelled as
  such and the simulation kept separate.
- The "strict-monotonic (W = 0)" column of the window table had no supporting run and was wrong. Measured
  now: W = 0 loses reordered messages and bans nobody (`docs/benchmarks.md`).
- A paced-attack reputation of 0.95 appears in no recorded output. The paced-attack behaviour is re-measured
  and bounded analytically (`docs/formal-verification.md`).
- "Subsequent connections are rejected" after a ban was not true of the code at the time; a banned peer's
  connections are now closed and refused, with a periodic probe so a ban that expires is noticed.
- The protocol changed since v1.0 (signed transport frames and authenticated connections, a sliding replay
  window as the only replay path, key-derived node IDs, digest-based re-synchronization, time-based
  recovery), so the preprint's numbers do not apply to the current code.

### Added
- The testbed can limit each node's receive rate (`testbed.py --rx-kbit`, `RX_KBIT` in `run_baselines.sh`): a netem
  rate queue on the link into each node, shared by honest and attacker traffic. `docs/benchmarks.md` reports the
  baselines on 256 and 1 000 kbit/s links (126 runs) with the criteria that failed and the runs that failed fidelity;
  evidence in `docs/evidence/baselines-ratelimited-2026-11-16/`.
- `crci-node --key-file FILE --key-passphrase-file FILE` keeps the node key in an encrypted file
  (AES-256-GCM, Argon2id), created on first start, so a restarted node keeps its ID. A wrong passphrase stops
  the node instead of creating a new key. Each start reserves the next 2^32 sequence numbers in that file,
  so a restarted node never reuses a sequence number its neighbours already hold from it. The encrypted
  store now syncs each appended record to disk, so a reserved floor survives a power loss.
- `crci-node` (`--listen`, `--send`, `--byzantine`) prints `Node <label> id <id>` once at start; log lines
  name peers and origins by node ID, and `scripts/testbed/analyze.py` maps them back to labels.
- Analytical bounds on the reputation rule and the strike rule, with proofs, in
  `docs/formal-verification.md`: a strike budget (three strikes within 100 s ban; an identity that is never
  banned takes at most 14 strikes per hour), the exact threshold and banning strike of a paced replayer, a
  ban length of 300–500 s, and that an honest neighbour is never struck under three stated assumptions.
  Tests in `sybil.rs` check the first three against the code; new TLC checks `reused-id`,
  `triangle-reordering`, `seen-without-seq` and `copied-answers-ignored`.
- `mesh_sim` accepts a contact trace (`contacts`): frames cross a link only while it is up, and both ends
  sync when a contact starts. `scripts/sim/run_contact_trace.py` replays the SocioPatterns Hypertext 2009
  trace (`make contact-trace`); results in `docs/benchmarks.md`. Trace runs also report coverage over the
  links that had a contact after the fault (`coverage_*_in_contact`).

### Fixed
- A signer that reused one of its message IDs with a new sequence number could get an honest relay struck:
  a relay whose seen cache had cleared forwarded the second message as new, and a neighbour that still held
  the ID took it for a replay. The seen cache and the rescue store now key messages by signing key, sequence
  number and ID.
- The excuse for a gossip copy that follows its own sync answer applied only when that answer had been
  accepted. If a third neighbour delivered the message first, the seen cache had cleared, or the origin's ID
  was squatted, the asked neighbour's gossip copy was struck. A tagged answer now counts once it enters the
  seen cache; the per-request limits are unchanged.
- Reputation recovery was applied on every frame, and the rounding of each small `f32` increment made it up
  to 1.3 % faster for a peer sending a frame per millisecond. It is now applied in steps of at least one
  second (`RECOVERY_STEP`), so a ban can be lifted up to a second late.
- `crci-node --replay-window` accepted any value; one above what a peer record can hold overflowed or
  tried to allocate without limit on the first message. Values above 1 024 are now refused at start-up.

### Changed
- `crci-node --node-id` is now `--label`: a name for log lines only, never sent or authenticated. The unused
  `--identity-seed` option is removed. `TcpTransport::bind` and `DialedConnection::connect` take no node ID
  (it is derived from the key), and `peer_identity` returns the declared ID only if it matches the key.
- Per-node state is bounded: origins (896, the least active forgotten first), the seen cache (1 792 entries, was
  5 000), recent messages (1 024), rescue messages (256), transport peers (1 024, banned peers kept longest,
  where the old pruning deleted exactly those), sync sessions, the Merkle chain (the newest blocks), relay queues
  and the application pipeline. Replay windows hold one bit per sequence number per peer, and peer identities
  are kept as keyed hashes. The threat model states what forgetting costs.
- Log output is bounded per node: frames dropped by a budget print at most 5 lines per second per sender or
  origin; the TCP node's `received message` and `accepted` lines are shared fairly between senders above 1 000
  per 10 s (each sender keeps at least 20); a printed line names the lines held back before it. The runtime's
  line per delivered message and the pipeline's `Accept` verdict line are no longer printed by the TCP node.

### Added
- Fuzz targets (`fuzz/`, `make fuzz`) for the frame decoders, the replay filter (against a reference model),
  a whole node, the sybil guard and the log gates.
- `examples/state_flood`, `make state`: one node's heap under floods of a million signed messages.
- `examples/tcp_flood`, `scripts/testbed/run_tcp_flood.sh`, `make tcp-flood`: a flood of validly signed messages
  from many identities through a real `crci-node`, with its memory, CPU and log output sampled.
- TLA+ models of the final protocol: `docs/tla/Reputation.tla` (strikes, bans, recovery, damping) and
  `docs/tla/CRCI.tla` (seen cache, replay window, strikes, signatures, anti-entropy, an adversary that
  replays, forges, reuses IDs and omits). `docs/tla/check.py` / `make tla` runs every configuration,
  including ones that must fail because an assumption or a defence was removed. Two tests tie the models
  to the code: every transition of the reputation state graph is replayed through `PeerReputation`, and
  behaviours generated by TLC are replayed through real `NodeRuntime` instances, comparing every node's
  state after every step. CI runs the quick checks and fails if the committed exports are stale.
- Emulation testbed (`scripts/testbed/`): real `crci-node` processes in Linux network namespaces with
  netem delay, random geometric and random 4-regular topologies, a replaying relay, per-run analysis and
  fidelity checks.
- `crci-node` experiment options: `--emit-count`, `--emit-interval-ms`, `--emit-delay-ms` (periodic
  signed messages), `--replay-after-ms`, `--replay-copies` (fault injection) and
  `--experiment-epoch-unix-ms` (a shared time origin for those schedules). Origination, acceptance
  and bans are logged with a Unix-millisecond timestamp. `--sender-refill-per-sec` sets the per-neighbour
  budget refill for experiments. Accepted messages are logged with their path (gossip or sync answer) and
  the protocol compute time; relay frames dropped by a failed delivery or a full queue are counted.
- Testbed attacker and recovery experiments (`scripts/testbed/run_attacks.sh`, `make attacks`): an
  over-budget replayer, a fresh-message flood and the 20 % loss condition with a 60 s drain; testbed
  options `--byz-rate` and `--drain`; the analysis reports honest-only delivery, honest senders' frames
  dropped by the rate limit, per-origin budget drops, and aggregates the loss runs per condition. Every
  testbed configuration runs with three seeds, and the load set covers 16 and 32 messages/s.

- `scripts/testbed/main_table.py` regenerates the main testbed table of `docs/benchmarks.md` from `results.csv`;
  `make tables` builds it and the netem tables, `make smoke` runs a small check, `make reproduce` runs every
  experiment and then the tables.

- In-process simulation (`crates/crci-node/examples/mesh_sim`, `scripts/sim/`, `make sim`): unmodified
  `NodeRuntime` instances on the testbed's topologies, up to 5 000 nodes and 45 % replaying attackers,
  cross-checked against the testbed's runs.
- Invalid-signature flood experiment (`scripts/testbed/run_flood.sh`, `flood_table.py`, `make flood`):
  `crci-node --corrupt-signatures` (and `--corrupt-for-ms`) makes a node forge the signature of everything it
  sends from its fault on; the testbed analysis reports process CPU seconds per role. Results:
  [benchmarks.md](docs/benchmarks.md#invalid-signature-flood).
- `TcpTransport::shun_peer`: the node's way to tell the transport that an authenticated identity is banned.
- `TcpTransport::paced_frames` and a `frames paced: total=N` line from `crci-node` (counted by the testbed
  analysis); `TcpTransport::bind_with_pacing` for tests.

- Baselines and ablations (`crci-node --defence`, `--strikes-to-ban`, `--replay-window`; the same switches in
  the `mesh_sim` scenarios; `scripts/testbed/run_baselines.sh`, `scripts/sim/run_ablation.py`,
  `make baselines`, `make ablation`): the `static-bucket` and `vanilla` defence modes, the strike threshold k,
  an injected duplicate fault for honest nodes in the simulation, and a window ablation in `ablation_bench`
  (delivery under reordering and replay detection for W = 0 to 128, and the strike threshold against a paced
  attacker). Results: [benchmarks.md](docs/benchmarks.md#baselines-and-ablations).
- `SybilGuard::set_strikes_to_ban(k)`, `NodeRuntime::set_defence_mode` and `DefenceMode` (experiments only).

- Link-flapping experiment (`scripts/testbed/run_flapping.sh`, `flap_table.py`, `make flapping`; testbed options
  `--flap-fraction`, `--flap-mode`, `--flap-min-s`, `--flap-max-s`, `--flap-start`, `--flap-stop`): a seeded share
  of the overlay links drops packets for 5–10 s at a time, symmetrically or in one direction, and the analysis
  reports bans, strikes, sync requests and delivery per run. Results:
  [benchmarks.md](docs/benchmarks.md#link-flapping).
- Byzantine-ratio experiment (`scripts/testbed/run_ratio.sh`, `ratio_table.py`, `make ratio`; testbed option
  `--attackers-pct`): a seeded share of the nodes replays from 20 s on without colluding, the analysis judges
  bans between honest observers and reports the honest nodes' components after the attackers are removed.
  `scripts/sim/partition_prob.py` computes the probability of a partition over many topology instances and
  checks it against the simulation. Results: [benchmarks.md](docs/benchmarks.md#share-of-replaying-nodes).
- Four evaluation figures in `docs/figures/` (`scripts/figures/make_figures.py`, `make figures`): latency against
  N with 0, 10 and 30 % of the nodes replaying, the reputation of a paced attacker, survivability against packet
  loss, and goodput against the baselines. Every figure is drawn from committed data, states whether it is
  emulation or simulation, and has error bars over seeds where there is any variation. The plot helper gained
  error bars and a numeric-axis chart. [benchmarks.md](docs/benchmarks.md#figures).

### Changed
- The listener reads at most 200 frames per second from one connection (burst 400) and waits when a sender
  goes faster, so TCP flow control slows it. Before, a neighbour that was never struck (a flood of fresh
  valid messages above its budget) made each of its neighbours read, parse and verify every frame it could
  send: 6.3 CPU seconds and 174 MiB of log per neighbour per minute at 1 000 messages/s, against 2.0 s and
  68 MiB now. Honest links never reach the cap.
- A banned peer's connection is closed and its frames are no longer read: the listener refuses its
  connections (after the handshake) for 30 s at a time and lets one probe frame through after that, so a
  readmission is still noticed. Before, every frame of a banned peer was still read, signature-checked
  and parsed (about 60 µs, 6.5 CPU seconds per neighbour in a 2 560 frames/s flood).
- A `crci-node --listen` node no longer logs `SYBIL GUARD DROP … is banned` for every frame of a banned peer
  (a flood turned that into 300 MiB of log in one minute and could stall the receive loop on a blocked
  output): it logs `dropping frames from banned peer …` once per ban and, every 5 s while it changes,
  `banned-peer frames dropped: total=N`.
- The per-neighbour budget refills at 20 messages per second instead of 5, and only messages the
  receiver has not seen spend it. Chosen from a testbed sweep (refill 5/10/20/50 per second, offered load
  4–32 messages/s): 20 is the lowest rate with no honest frame dropped at 16 messages/s. Before, the
  network as a whole could sustain about 5 messages per second.
- `scripts/testbed/README.md` is stored as UTF-8 (two characters were in a legacy encoding).
- Documentation rewritten to describe the code as it is: two message paths (signed `NodeRuntime` vs.
  unsigned TCP), the real transport (custom TCP, no libp2p/Noise), the real TLA+ model scope, and every
  benchmark with its command and raw data. Known gaps are listed in `docs/threat-model.md`.
- `docs/openapi.json` now describes all 15 HTTP/WebSocket routes; `docs/openapi.yaml` removed.
- `docs/design-decisions.md` folded into ADR 004 and ADR 005.
- Evidence reorganised into dated folders with SHA-256 hashes (`docs/evidence/README.md`).
- `crci-node --listen` carries origin-signed `WireMessage` frames over TCP and runs every received message
  through `NodeRuntime` (signature check, replay window, strikes, bans). Each frame names the node that sent
  it separately from the message's author. The frame format is not compatible with earlier versions.
- `crci-node --send` and `--byzantine` send signed messages; `--byzantine` adds the `bad_signature`,
  `unsigned` and `unsigned_mce` modes.
- The 5-second severity-median check in `crci-node` only counts outliers; it no longer publishes
  placeholder divergence alerts.

### Fixed
- A validly signed message under another message's ID suppressed that message for good: the receiver
  treated the genuine one as a copy, whether it came as gossip or as a sync answer. So did a frame rejected
  for its key. The seen cache and the rescue store now key messages by signing key and ID. Found while
  writing the TLA+ model; TLC reproduces it with the old key.
- A sync answer that overtook the gossip copy of the same message got an honest neighbour struck for the
  copy. Answers go to the address in the request and gossip to the address configured for the peer, and when
  those differ they take different connections. One gossip copy that follows its accepted answer is now
  excused, within the same limit of one excuse per message per request; the model now holds with links that
  reorder frames. A node's own message is also queued for its neighbours under the node lock.
- The testbed analysis counted a ban of any attacker other than the first as an honest false eviction in
  runs with several attackers; it now excludes every attacker.
- A request for a sync after a relay link resumed is spaced 8 s from the previous request, counted after it was
  sent. It was spaced 6 s from before the dial, so a request delayed by TCP retransmissions got the next one
  refused by the peer's 5 s cooldown, and the node waited for the next 30 s round (longest delivery 47.6 s).
- A relay connection aborted more than 6 s after a write is now noticed (window 15 s), so its frames are
  recovered within seconds; such an abort used to wait for the next 30 s anti-entropy round.
- Sync requests and chain-head announcements no longer take sequence numbers from the origin's messages, which
  pushed its messages out of the replay window and out of what neighbours keep for anti-entropy. They have a
  counter and a window of their own.
- A node no longer accepts and relays its own message when a neighbour's echo arrives after the seen-ID cache was
  cleared; its neighbours used to strike it for the repeat.
- Frames lost with an aborted or closed relay connection are recovered within seconds instead of at the
  next 30 s anti-entropy exchange. A node whose relay to a peer failed, or whose connection died soon
  after a write, reconnects at once (also when it has nothing more to send) and opens the new
  connection with a `link_resumed` frame; the peer then asks it for a sync as soon as its answer
  cooldown allows (8 s after the previous request). Lost frames are still never re-sent by the
  sender, so no honest repeat can be struck.
- A relay connection no longer stalls behind TCP's retransmission backoff under heavy packet loss. On
  Linux and Android a dialed connection whose data stays unacknowledged for 5 s is aborted
  (`TCP_USER_TIMEOUT`) and re-established for the next frame. Before, at 20 % loss one connection could
  deliver nothing for up to 38 s, together with the sync answers meant to repair it.
- Honest neighbours are no longer banned for late sync answers under packet loss. A sync answer is tagged
  with the request it answers (covered by the TCP frame signature, removed on receipt), and only a tagged
  answer to a request this node sent to that neighbour, for a message the request did not list as held, is
  excused, once, within 120 s. Before, a request delayed by retransmissions was answered after the
  requester's 10 s session had expired, and the answer's repeats of already-relayed messages were struck
  as replays (measured at 10–20 % loss); and before that, a 30 s session renewed by the 30 s sync loop
  let a neighbour repeat every message it relayed once without a strike. Untagged repeats are no longer
  excused at all.
- One origin can no longer take the whole network's capacity by flooding fresh, validly signed
  messages. Each node accepts at most 20 new messages per origin in a burst, then 5 per second; the
  budget is charged after the signature and pinned-key checks, and excess messages are dropped without a
  strike and fetched again later by anti-entropy. Before, every neighbour admitted its full budget from
  the flooder and every honest node relayed it: on the testbed (50 nodes, one node flooding 40 messages/s)
  honest delivery fell to 82–98 % and the flooder was never struck.
- A repeat of a message from the same sender is judged before the sender's rate limit, so it is struck
  even when the sender is over budget. Before, a sender that kept its budget empty had its replays
  dropped by the rate limit without a strike.
- A copy of a message already received from another neighbour is dropped before the rate limit and the
  signature check. Before, every such copy spent a token and a signature check, so honest gossip
  redundancy alone exhausted the per-neighbour budget.
- `crci-node` no longer delays start-up while probing its peers: the probes run concurrently with a 2 s
  timeout. Before, each unreachable peer was probed in turn (about 21 s each on Windows) before the node
  processed any traffic.
- A node announces its chain head only when it changed. Before, it re-announced an unchanged head to every
  peer after every delivered message, doubling the frames on every link.
- Message and identity signatures are checked with strict Ed25519 verification: a small-order public key
  with a fixed signature previously verified for every message.
- A node listening on `0.0.0.0` or `::` warns that anti-entropy is off instead of sending sync requests
  whose answers could not reach it.
- Messages of type `mce` are no longer accepted without a valid signature.
- Idle peers are no longer banned: inactivity decay stops at the ban threshold, and only a strike bans.
- Packets older than the replay window are dropped without a strike; the W = 64 sliding window is always
  on, and the sequence number is covered by the origin's signature.
- Signature checks are bounded per sender by the token bucket instead of a lifetime cap of five per
  claimed origin, which dropped every later message from an honest node.
- The origin's signature covers every `WireMessage` field (note, message type, confidence, flags,
  visibility and sequence number included) in a length-prefixed, domain-separated encoding. Before, it
  covered only the ID, origin, severity and sequence number joined with `:`, so a relay could change the
  other fields, and IDs containing `:` were ambiguous. Signatures made by earlier versions do not verify.
- TCP connections start with a mutual Ed25519 challenge-response, and every frame is signed by the dialer
  for the session and numbered. Strikes and bans attach to the dialer's authenticated identity (declared
  node ID plus proved key) instead of a self-declared sender ID, so a peer can no longer get another node
  struck by claiming its ID, and frames cannot be injected, altered or replayed on the path.
  `TcpTransport::bind` takes the node's signing key. The frame format is not compatible with earlier
  versions.
- A message whose origin is pinned to another public key is dropped without a strike on the relay. The
  receiver cannot tell which key is genuine, and the strike let an adversary that announced an honest
  node's ID first get that node's honest relays banned.
- Property-based tests (proptest) of the replay window: with reordering depth at most W, every honest
  message is accepted once and no relay loses reputation; at any depth, no honest relay is struck.
- Reputation recovery depends on elapsed time only (0.0005 per second, one strike forgiven in 300 s)
  and never raises a score above the initial 0.5; two strikes within 300 s cap recovery at 0.18. Before,
  recovery grew with the peer's own traffic, so an adversary sending valid messages between replays was
  never banned, and good behaviour could be banked for a burst of up to six replays. Idle decay is
  removed: inactivity no longer changes a score. Banned peers recover at the same rate and are readmitted
  at 0.25.
- `recovery_bench` rewritten: exact duplicate replays on a simulated clock, sweeping the replay period.
- Anti-entropy after a partition: a node asks a neighbour for what it missed with a signed digest
  (`sync_request`), and the neighbour answers with up to 16 recent messages the digest lacks, at most
  once per 5 s per requester and about once per second in total. Answers
  that cross with ordinary gossip are not struck; unsolicited duplicates still are. `crci-node` requests
  from its `--peers` at start-up, every 30 s, and within 5 s of an unreachable peer coming back.
  `MeshSimulator` gains `disconnect` and `heal`. `TcpTransport::dial` opens an authenticated connection
  and reports the listener's identity.
- A node no longer announces its chain head after a pass that only received announcements; two flooding
  neighbours used to echo announcements until their rate limits dropped real messages.
- `crci_version()` reports the crate version instead of a hard-coded `0.1.0`.
- The TCP transport no longer panics on clock errors and logs through `log` instead of standard output.
- `/chain/head` on a TCP node reports the node's Merkle chain head instead of the latest message ID.

### Removed
- The mdBook (`docs/book/`) and its workflow, `docs/fault-model.md`, `docs/chaos/README.md`,
  `docs/dashboard.html`, `docs/architecture.mmd`, the unused `docker/` Prometheus/Grafana config,
  one-off scripts, and two benchmark files that were never compiled.
- Tracked build products (`libcrci_core.so`) and TLC scratch state.
- The legacy environment-variable-driven `node` binary and `scripts/run_proof.ps1`.
- The `paper_v2` build feature (the sliding window is always on).
- The unused `--config` and `--argon2-memory` command-line options.

## [2.1.0] - 2026-09-29

### Added
- `ablation_bench` (window size vs. reorder depth) and `recovery_bench` (paced attack) harnesses.
- `CITATION.cff` with the preprint DOI.

### Changed
- Version bumped to 2.1.0; documentation reframed around local misbehaving-peer isolation.
- Benchmark CSVs frozen; bench targets no longer run under `cargo test`.

### Fixed
- Seen-message cache eviction (BFT-046) that caused a test failure.
- Clippy warnings under `-D warnings`.

## [2.0.0] - 2026-09-15

### Changed
- Cargo workspace split into `crci-core` and `crci-node`.

### Added
- 5-node network-namespace WAN smoke test in CI.

## [0.1.0] - 2026-06-09

Initial tagged release: node runtime with reputation scoring, replay filter, TCP transport, HTTP API,
Android FFI bindings and the web dashboard.

[Unreleased]: https://github.com/medwinjose/crci/compare/v2.1.0...HEAD
[2.1.0]: https://github.com/medwinjose/crci/compare/v2.0.0...v2.1.0
[2.0.0]: https://github.com/medwinjose/crci/compare/v0.1.0...v2.0.0
[0.1.0]: https://github.com/medwinjose/crci/releases/tag/v0.1.0
