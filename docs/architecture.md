# Architecture

This page describes the code as it is today. Where the code differs from the design in the preprint, the
difference is stated and marked as planned work.

Diagram: [`architecture/crci-architecture.svg`](architecture/crci-architecture.svg)
(source: `architecture/crci-architecture.html`; PNG copy beside it).

## Repository layout

| Path | Contents |
|---|---|
| `crates/crci-core/` | Library crate: protocol logic, reputation, replay filter, cryptography, storage, transports, UniFFI exports and the in-process mesh simulator. Built as `lib` and `cdylib`. |
| `crates/crci-node/` | The `crci-node` CLI, the Axum HTTP API, demo code, helper binaries, integration tests and benchmark harnesses. |
| `crci-android/` | Jetpack Compose demo app that calls `crci-core` through UniFFI-generated Kotlin bindings. |
| `bindings/kotlin/generate.sh` | Regenerates those Kotlin bindings. |
| `web/dashboard/` | React + Vite dashboard that reads a node's HTTP API and WebSocket feeds. |
| `docs/` | Documentation, ADRs, TLA+ specification, OpenAPI description and run evidence. |
| `scripts/` | Demo, cross-build and chaos helper scripts (see `scripts/README.md`). |
| `Dockerfile`, `docker-compose.yml` | Container build and a 3-container demo mesh plus dashboard. |
| `.github/workflows/` | CI (`ci.yml`) and tag-triggered release builds (`release.yml`). |

## Message path

Every message is a `WireMessage` (JSON) carrying the origin's Ed25519 public key, a signature and a
sequence number, and every node runs the same checks in `NodeRuntime` (`crates/crci-core/src/runtime.rs`),
whether messages arrive in-process (simulator, tests, benchmarks, Android FFI) or over TCP
(`crci-node --listen`). A `WireMessage` carries exactly the fields listed in `runtime.rs`; the in-process
`Message` has more (position, resource type, expiry, priority, hop count), and those are neither sent nor
signed: converting back fills them with defaults.

### Checks in `NodeRuntime::process_inbox`

`process_inbox()` reads `(sender_id, bytes)` pairs from a shared inbox (`transport::SharedInbox`) and
applies, in order:

1. **Ban list** (`sybil.rs`, `SybilGuard`): frames from a banned sender are dropped.
2. **Duplicate check**, by signing key, sequence number and message ID (`message_key`: the signer chooses
   the ID, so by ID alone anyone's validly signed message could suppress an honest one; and a signer can reuse
   one of its IDs with a new sequence number, which by key and ID alone would get an honest relay whose cache
   had cleared struck for a replay), before the sender's budget and
   before any signature check: a copy of a message already received from a *different* sender is dropped
   as gossip redundancy, spending no budget and no signature check; the same message again from the *same*
   sender is a strike, unless it is older than the replay window (dropped) or excused under this node's
   sync request (see anti-entropy below). Every link carries every message, so these copies are most of the
   traffic; and because repeats are judged before the rate limit, a sender that keeps its budget empty
   cannot hide replays behind it. Apart from those sync answers, an honest node sends each message to a
   neighbour once. The cache is cleared when it reaches 1 792 entries.
3. **Admission** (`SybilGuard::check`), for messages not seen before: token bucket of 20 messages per
   transport sender, refilled at 20 per second (chosen from a testbed sweep: the lowest of 5, 10, 20
   and 50 per second with no honest frame dropped at 16 messages/s network-wide; re-measured with the
   per-origin budget of step 7: still none at 16 messages/s).
4. **Signature-check budget**: no separate counter. Every message that reaches the signature check has
   passed the sender's token bucket in step 3, so verifications are bounded per transport sender, and every
   invalid signature is a strike, so a sender of bad signatures is banned after three checks. The claimed
   origin is not used for budgeting, because it is not authenticated.
5. **Authenticity check**: the message's origin must be the node ID derived from the public key it carries
   (see Node identity below), and its Ed25519 signature must verify under that key. Either failure costs
   the *sender* (relaying neighbour) one strike: an honest node relays only messages that passed this check,
   so a message claiming another node's ID is a forgery like a broken signature. Every message type is
   checked, mass-casualty events (`mce`) included.
6. **Own echo**: a copy of this node's own message, echoed by a neighbour after the seen cache was cleared,
   is dropped without a strike.
7. **Origin budget**: token bucket of 20 new messages per origin, refilled at 5 per second, charged only
   now that the origin is authenticated (a message merely claiming an origin cannot spend its budget). Every honest node relays what it accepts, so without this one origin
   flooding fresh, validly signed messages takes the whole network's capacity through its neighbours'
   budgets. A message over the budget is dropped without a strike (its relay is not at fault) and is not
   recorded, so a later copy or sync answer is accepted once the budget has refilled.
8. **Replay filter** (`replay.rs`): a sliding window of W = 64 sequence numbers per origin. With `seq_max`
   the highest sequence accepted from that origin, a packet with `seq < seq_max − W` is stale and dropped
   without a strike; a late packet inside the window is accepted once; the same sequence number again from
   the same sender is a strike, from a different sender it is dropped without a strike. A message resent by
   the same sender after it has left the window is also dropped as stale (step 2 does not strike it). The
   sequence number is covered by the origin's signature, so a relay cannot move the window. Sync requests
   and chain-head announcements have a counter and a window of their own: a node sends one request per
   neighbour per round whether or not it has anything to say, and in the origin's message window those
   would push out its messages (measured in the in-process simulation).

These checks, their order and the anti-entropy below are modelled in TLA+ and replayed through this code
([formal-verification.md](formal-verification.md)): a change to them changes the model too.

A strike is −0.15 reputation (start 0.5, ban below 0.1, so three strikes ban). Between strikes a score
recovers with elapsed time, 0.0005 per second (one strike forgiven in 300 s), whatever the peer sends,
and never above 0.5, so good behaviour cannot be banked for a later burst. While two or more strikes fall
within the last 300 s, recovery cannot raise the score above 0.18 (strike damping; it never lowers a
score). A banned peer recovers at the same rate and is readmitted at 0.25. Inactivity never changes a
score (`sybil.rs`). Any forgiving recovery leaves a residual bound: a peer that paces its violations at
one per 300 s or slower is never banned (measured in
[benchmarks.md](benchmarks.md#paced-attack-vs-reputation-recovery)).

The signature covers every `WireMessage` field except the signature itself (`WireMessage::signing_bytes`):
a domain tag (`CRCI-WIRE-MESSAGE-v1`), then each field in declaration order, variable-length fields with a
64-bit length prefix and the optional note with a presence byte. No two distinct messages encode to the
same bytes, so a relay cannot change any field, including the message type, note, flags or sequence
number, without the signature failing. Signer and verifier use the same function.

### Node identity

A node's ID is derived from its Ed25519 public key (`identity::derive_node_id`): the first 16 bytes of
SHA-256 over a domain tag (`CRCI-NODE-ID-v1`) and the key, as 32 hex characters. The same ID is the origin
of every message the node signs and its identity on every TCP connection. Claiming an existing ID needs a
key whose hash matches it (a second preimage, about 2^128 key generations), so no one can speak, or be
struck, under another node's ID. A human-readable label (`--label`) names the node in its own log lines
and is never sent or authenticated; each node prints `Node <label> id <id>` once at start so logs can be
read by label.

`crci-node --key-file FILE --key-passphrase-file FILE` keeps the key in an encrypted file (AES-256-GCM,
key from the passphrase with Argon2id at 19 MiB, 2 passes and 1 lane, about 18 ms per derivation in a release build on an i5-12450HX, each record bound to its ID), created on first start, so a restarted node keeps its ID (and the
reputation its neighbours hold for it). A wrong passphrase or a damaged file stops the node at start; it
never makes a new key in their place. The file also stores a sequence-number floor: each start reserves the
next 2^32 sequence numbers before sending anything, so a restarted node never reuses a number its
neighbours already hold from it (they would drop the new message, or strike it as a replay).
Beside it, in `FILE.relayed` (same passphrase, same encryption, replaced in one step so that it does not
grow), the node keeps the highest sequence number it accepted per origin (`RelayMarkStore`): saved at most
5 s after a change, within about a second for a new origin, and when the node is stopped (SIGINT, SIGTERM).
A restarted node has lost its replay windows, so it accepts messages its last run already relayed (it catches
up from a neighbour within seconds); it delivers them and answers sync requests with them, but does not relay
a message at or below its origin's mark, because a neighbour that holds it from this node would strike the
repeat. After a run that did not stop cleanly the mark is raised by 45 messages, the most one origin can have
accepted between two saves. Without `--key-file` the node generates a new key, and so a new ID, at every start.

### Over TCP: the `crci-node` binary

`crates/crci-core/src/transport/tcp.rs`. Every message travels as a 4-byte big-endian length prefix
followed by JSON (handshake messages at most 4 KiB, frames at most 1 MiB, 5 s to read a value once it has started,
at most 100 concurrent connections, admitted per source host as described below; an authenticated connection
may stay idle for 10 min). Each connection starts with a mutual Ed25519 challenge-response, using the same
key the node signs its messages with:

```
listener -> dialer    ServerHello { node_id, public_key, nonce_L }
dialer   -> listener  ClientAuth  { node_id, public_key, nonce_D, sig_D(transcript) }
listener -> dialer    ServerAuth  { sig_L(transcript) }
dialer   -> listener  TcpFrame    { counter, message, sig_D(session, counter, message) }  ...
```

The transcript is a domain tag followed by both node IDs, both public keys and both fresh 32-byte nonces,
length-prefixed; each side also signs its role, so one side's signature cannot be presented as the
other's. The listener drops the connection, before reading any frame, if the dialer's declared node ID is
not the one derived from its key, if its signature is invalid, if its key is the listener's own, or if a
field is malformed; the dialer likewise refuses a listener whose ID is not derived from its key or whose
signature does not verify. A signature from one connection is useless on another, because the listener's
nonce is fresh.

After the handshake the listener attributes every frame to the dialer's **authenticated identity**: its
node ID, checked against the key the dialer proved it holds (`peer_identity`). This identity, never the
message's origin, is what `NodeRuntime` admits, strikes and bans. A peer cannot declare an honest node's
ID without that node's private key, so its strikes never reach the honest node. Each frame is signed by the dialer over a domain tag, the session
ID (SHA-256 of the transcript), the frame counter (0, 1, ... within the connection) and the whole message
(every signed field and the origin's signature). A party on the path can drop frames but cannot inject,
alter, reorder or replay them, so it cannot make the dialer appear to have sent an invalid or repeated
message. A frame with a wrong counter or signature closes the connection. Nothing is encrypted.

`message` is the origin-signed `WireMessage`; its author (`origin`) is kept separate from the connection's
identity, so a replay of an honest node's message is charged to whoever replayed it.

**Banned peers are shunned.** When `NodeRuntime` bans an authenticated identity, the node tells the
transport (`TcpTransport::shun_peer`). The listener then closes that identity's connections before it reads
the next frame, and closes its new connections right after the handshake, so a banned peer's frames are
neither read, parsed nor signature-checked, and each frame it had in flight is dropped by the first check
below (`is_banned`, which also performs the time-based readmission) with one log line per ban and a running
total, not one line per frame. The shun lasts 30 s (`SHUN_PROBE_INTERVAL`); the first frame after it is
delivered as a probe, and the node shuns the peer again if it is still banned. A ban lasts at least 300 s, so
the probe delays readmission by at most 30 s. What a banned peer can still cost is one handshake per
reconnect attempt (about 50 µs, at most 16 and then 2 per second per source host, below) and one frame per 30 s
(measured: [benchmarks.md](benchmarks.md#invalid-signature-flood)).

**Admission per source host.** Keys are free, so a limit per identity limits nothing: one machine can sign
with as many identities as it likes. The source address of a TCP connection cannot be chosen without
completing the three-way handshake, so the listener charges its limits to the connection's *host* (an IPv4
address, or the /64 of an IPv6 address; `host_of`) instead of to the identity (`ListenerLimits`):

- a host holds at most 8 connections at once (`MAX_CONNECTIONS_PER_HOST`, handshakes in progress included);
  a further one closes that host's least recently active connection, so a host cannot lock itself out with
  dead connections, and an identity holds at most 4 (`MAX_CONNECTIONS_PER_IDENTITY`, the same rule);
- a host opens at most 16 connections at once, then 2 per second (`HOST_ACCEPT_BURST`, `HOST_ACCEPT_RATE`);
  each costs the listener a handshake;
- the frame pacing below is shared by all of a host's connections;
- when all 100 slots are taken, a connection from a host that holds fewer connections than the host holding
  the most is admitted by closing the least recently active connection of that host (among equals, the
  host that connected last); otherwise it is refused. A host with no connection is therefore never refused,
  and a host holding c connections can be displaced only when every other host holds at most c.

`crci-node` also charges each sender's new messages to its host (`SybilGuard::set_sender_host`): every
identity of one host shares one budget of 20 messages, then 20 per second. An honest node is one host with
one relay link and a short sync connection now and then, so it never reaches any of these limits and its
budget is the one it had before. `--per-host-limits off` (experiments only) treats every connection as its
own host and refuses connections when the listener is full, the behaviour before these limits.
`crci-node` prints `listener: refused=N evicted=M` when either count changes.

**Frame pacing.** Before it reads each frame the listener takes a token from a bucket shared by the
connections of the frame's host (`FRAME_PACING_RATE` = 200 frames/s, burst `FRAME_PACING_BURST` = 400) and
waits when it is empty, so the
kernel's buffers fill and TCP flow control slows the sender. It strikes and bans nothing: over-budget
messages are still only throttled. Honest links carry about one frame per message (about 32 frames/s per
link at 32 messages/s network-wide), so they never wait (`TcpTransport::paced_frames` counts the frames that
did; `crci-node` prints `frames paced: total=N` when it changes). This bounds the work a sender that is never
struck can make its neighbour do (measured: [benchmarks.md](benchmarks.md#invalid-signature-flood)).

For each frame, `crci-node --listen` (`crates/crci-node/src/main.rs`, `run_node`):

0. drops it if its sender is banned (see above);
1. checks the field rules from `validation.rs` (origin ID length, severity 1–5, sequence overflow, note at
   most 255 bytes) and the size limits of `WireMessage::within_limits` (ID and answer tag 128 bytes, type 256,
   visibility 16, reply address 260; a digest only on a sync request; no control characters), and drops a
   malformed message without a strike, before any line prints its strings. `NodeRuntime` applies the size
   limits too, on every path: the tables' limits count entries, so without them validly signed messages of up
   to 1 MiB, inside every budget, would be kept 1 024 at a time;
2. passes the message to `NodeRuntime`, which applies the checks above;
3. hands each message `NodeRuntime` accepted to `GossipPipeline` (`integration.rs`: AEDA, panic cooldown,
   duplicate/TTL, battery throttling, per-round rate limit). The pipeline only decides application-level
   handling and never strikes. Zone membership is not enforced on this path: every accepted origin is
   registered in the node's zone;
4. relays what `NodeRuntime` queued for other nodes over TCP, to every peer address given with
   `--peers` / `--dial` except the message's origin. The in-process router is switched off on a TCP node,
   because it picks next hops by node ID, which TCP cannot address. Every configured peer is a relay
   target from start-up, whether or not it is reachable yet; the start-up reachability probes run
   concurrently with a 2 s timeout, so peers that are down do not delay the node. Each peer has one persistent authenticated
   connection and its own send queue (1 024 frames), so frames to a peer stay in order, a slow or
   unreachable peer delays only its own frames, and the receive loop never waits on the network. A
   connection the peer closed is detected before the next write and re-established with a new
   handshake; a frame that cannot be delivered is logged and dropped, and anti-entropy recovers it.
   Gossip leaves to each authenticated node at one address only: two addresses can lead to one node (it is
   configured twice, or a peer forwards its connections to another), and that node would strike the second
   copy of everything. The sender remembers the last 1 024 messages per listener and the address each was
   sent to, and skips one another address already carried.
   On Linux and Android a connection whose sent data stays unacknowledged for 5 s is aborted by the
   kernel (`TCP_USER_TIMEOUT`) and re-established for the next frame. Without this, TCP's exponential
   retransmission backoff held single links for up to 38 s at 20 % packet loss, and the sync answers
   queued behind them could not repair the gap. Frames still in the aborted connection are not re-sent
   (the sender cannot tell which of them arrived, and a repeat that did arrive would be struck as a
   replay). Instead the sender makes the receiver ask for them. A relay task whose send failed, or whose
   connection died within 15 s of a write (checked every second, also when there is nothing more to
   send), reconnects at once, retrying every second, and every connection that replaces an earlier one
   starts with a `link_resumed` frame. The receiving transport consumes that frame (at most one report
   per connection; it never reaches `NodeRuntime`), and the node sends that peer a sync request 8 s after
   its previous one, instead of at the next 30 s exchange. The peer's 5 s answer cooldown runs from the
   arrival and refuses without saying so, so the other 3 s are for retransmissions of the earlier request.
   A peer that reconnects constantly gets at most one request per 8 s from each neighbour.

Every 5 s the binary advances the pipeline round and compares the severities reported by verified zone
members with their median (anchored at 3), treating deviations ≥ 2 as outliers unless 3f ≥ n. An outlier
is only logged and counted in `byzantine_events`; a validly signed report never changes reputation.
`/chain/head` reports the node's Merkle chain head. A node announces its chain head to its peers after an
inbox pass that delivered at least one message, if the head changed since its last announcement (a
snapshot is appended every 50 delivered messages); receiving an announcement never triggers one, so
neighbours do not echo announcements back and forth. Announcing only a changed head keeps the frames on
each link close to one per gossip message: every node relays every new message to all its neighbours, so
the per-neighbour token bucket (20 per second, spent only by messages the receiver has not seen) bounds
the network-wide sustained message rate.

### Per-node limits

Identities are free, so every table keyed by something a peer chooses has a limit. Peer identities are kept as
keyed 64-bit hashes (the key is random per node, so a collision cannot be aimed at anyone), and the replay window
holds one bit per sequence number per peer.

| State | Limit | What goes first |
|---|---|---|
| Origins (budget, both replay windows, recent messages) | 896 origins, 7 168 (origin, peer) records | Fewest accepted messages, then longest idle; forgotten whole, 1/8 at a time, except the floor |
| Floors of forgotten origins (highest sequence number accepted) | 3 584 | Oldest |
| Peers per origin in the window | 128; later peers count as holding the message and are never struck | |
| Seen cache | 1 792 message keys, 128 peers per key | Cleared whole |
| Recent messages (sync answers) | 1 024 | Oldest |
| Rescue and mass-casualty messages | 256 | Oldest |
| Transport peers (reputation, budget) | 1 024 | Clean and idle first, banned last |
| Open sync sessions | 4 per peer, 96 in all | Oldest |
| Merkle chain | 512–1 023 newest blocks; older heads cannot be compared | Oldest half |
| Observations, divergence alerts | 1 024, 64 | Oldest |
| Relay queues and connections | 256 addresses | Longest idle |
| Application pipeline (TTL store, AEDA log and histories, zone members, severities) | 200 messages, 1 024 entries per table | Oldest, or the table is reset |

Forgetting the least active origin means a flood of new identities pushes out its own identities first: to displace
an origin with k accepted messages an adversary signs more than k messages on each of 896 identities, at the rate
its neighbours' budgets allow. A forgotten origin keeps its floor, so its old messages are stale: never accepted,
delivered or relayed twice. What forgetting still costs is in the [threat model](threat-model.md), and
measurements are in [benchmarks](benchmarks.md#memory-per-node).

Log output is bounded too: each sender stays inside its own budget, so lines printed per message would grow with the
number of identities. A frame dropped by a budget prints at most 5 lines per second per sender or origin. The
`received message` and `accepted` lines of the TCP node are shared fairly (`FairLogGate`): every line is printed
while a node prints fewer than 1 000 of a kind in 10 s; above that each sender still gets
`max(20, 1 000 / senders active)` lines per 10 s, so a sender below its share loses none, however many identities
flood the node. The runtime's own line per delivered message is off on the TCP node. A printed line ends in
`(+N not printed)` when lines were held back, so the testbed's counts stay exact; its analysis marks a run
unfaithful if any acceptance line was held back.

### Re-synchronisation after a partition (anti-entropy)

`NodeRuntime` (`runtime.rs`) keeps the last W accepted messages of each origin (at most 1 024 messages over
all origins, the oldest goes first).
To catch up, a node sends a neighbour a signed `sync_request`: a `WireMessage` whose `sync` digest lists,
per origin, the highest accepted sequence number and every sequence number held inside the window
(at most 256 origins), plus an optional `reply_to` address. A node that tracks more lists the 128 with the most
accepted messages and 128 others chosen at random for each request; an unlisted origin looks unknown to the
neighbour. The digest is covered by the requester's
signature. The neighbour answers only if the request came straight from its author (a relayed copy is
ignored, so a captured request cannot be used to flood its author), at most once per 5 s per requester
and about once per second in total (burst 4), with up to 16 of its recent messages that the digest lacks, one
per origin in turn, each origin's oldest first, in an order of origins that changes with every request, as ordinary signed messages, each tagged with the request's ID (`answers_sync`). The tag is
per hop: it is not covered by the origin's signature (each hop sets its own) but by the TCP frame
signature, so only the answering neighbour can set it, and it is removed on receipt and never stored or
relayed. Messages of origins the digest lists come first, because those are missing for certain; the rest may
only repeat what the digest had no room for, and get what is left, at least a quarter of the batch. Without
these two rules such repeats filled every answer once a node tracked more than 256 origins, and lost messages
were not recovered. Requests are never delivered, stored or forwarded.

An answer often repeats a message the same neighbour already relayed as gossip: the digest is a snapshot,
and under packet loss the request itself can arrive seconds late (measured: honest neighbours were banned
for such answers at 10–20 % loss before the tag existed). The requester keeps a sync session per request
(120 s, at most 4 per neighbour). A repeat from the asked neighbour is dropped without a strike only if it
is tagged with that request, the request's digest did **not** list the message as held, and it is the
first such repeat of that message under the request, for at most 16 messages per request. The order can
also be the other way round: an answer goes to the address named in the request and gossip to the address
configured for the peer, and if those differ they take different connections, so an answer can overtake the
gossip copy of the same message. One untagged copy of a message that arrived as an answer to a request made
to that neighbour is therefore excused too, under the same limits (one excuse per message per request),
whether the answer was accepted or was dropped (a copy of what another neighbour delivered first, the
origin's budget). Any
other untagged repeat, a repeat of a message the digest listed as held, a second repeat, any repeat beyond
the first 16, and repeats from any other peer follow the normal rules and strike. An open session therefore
excuses only answers and the one copy that goes with each, never ordinary gossip.

In-process, `MeshSimulator::heal(a, b)` restores a link and has both ends request. A TCP node requests
from every `--peers` / `--dial` address 0.5 s after start and every 30 s, and retries an unreachable peer
every 5 s, so a healed link is re-synchronised within about 5 s. It also requests from a peer as soon as
that peer re-establishes its relay connection (`link_resumed`, see the message path above), and again
when the peer's last answer filled a whole batch of 16 and brought something new
(`NodeRuntime::full_sync_answer`: it may hold more), each at least 8 s after its previous request. A node 40 messages behind one peer therefore
catches up in three answers about 8 s apart instead of three 30 s rounds. The session is opened after the
listener's identity has been authenticated and before the request frame is sent. `reply_to` is the
requester's choice, so an answer is sent only if the listener there authenticates as the requester: the
request ID names its author (`sync-<node ID>-<number>`), a request under another ID is not answered, and the
transport compares the tag with the listener's node ID (`is_request_of`). Otherwise a requester could aim a
node's answers at a neighbour that already has those messages from it and get it struck. A node uses its
own listen address, so it must be an address the peers can reach: a node listening on `0.0.0.0` or
`::` prints a warning and does not request sync.

## `crci-core` modules

| Module | Role |
|---|---|
| `runtime.rs` | `NodeRuntime` and `WireMessage`: the message checks described above. |
| `sybil.rs` | `SybilGuard`: per-peer reputation, ban threshold, token bucket, proof-of-work check, subnet correlation. |
| `replay.rs` | `ReplayFilter`: per-origin sliding window (W = 64); `window_size = 0` gives strict-monotonic delivery. |
| `identity.rs` | Ed25519 key pair (`ed25519-dalek` 2) and signing. |
| `message.rs` | Application message and signal types. |
| `integration.rs` | `GossipPipeline`: application-level handling (AEDA, TTL, battery, panic cooldown) of messages the TCP node has accepted. |
| `validation.rs` | Input checks (severity range, payload size, node-ID format, sequence overflow) and rate limiting. |
| `battery.rs` | Battery-tier gossip throttling; rescue messages are always forwarded. |
| `ttl.rs` | Round-based message TTL and storage pruning with tombstones. |
| `merkle.rs` | Per-node SHA-256 hash chain of state snapshots and divergence alerts. |
| `aeda.rs` | AEDA: rule-based zone escalation and misinformation tagging (demonstration only). |
| `node.rs`, `mesh.rs` | In-process mesh simulator with zone-level, reputation-weighted severity aggregation. |
| `discovery.rs` | In-memory peer discovery simulation (beacons, K-bucket table). No real I/O. |
| `routing.rs` | Priority scoring for outbound scheduling. |
| `security.rs` | Node-ID derivation, payload audit, audit log types. |
| `storage/` | `EncryptedStore`: AES-256-GCM with an Argon2id-derived key; `legacy.rs` is the older format. |
| `transport/` | `Transport` trait; `tcp.rs` (real), `sim.rs` (in-memory), `multiplexer.rs`; `ble.rs` and `lora.rs` are stubs that return `NotAvailable`. |
| `metrics.rs` | Counters exported in Prometheus text format at `/metrics`. |
| `ffi.rs` | UniFFI exports used by the Android app. |
| `wasm.rs` | Interface for sandboxed edge modules; no WebAssembly engine is linked (in-process stand-in only). |

`crci-core` holds the protocol only: it has no HTTP server and no command-line parser (`axum`, `tower` and
`uuid` are gone; `clap` is reached only through the `bindgen` feature that builds `uniffi-bindgen`). The
Android library still links `tokio` (the runtime and the TCP transport use it).

The desktop-only code lives in the library target of `crates/crci-node`:

| Module | Role |
|---|---|
| `api.rs`, `api_types.rs` | Axum HTTP + WebSocket API (see `docs/openapi.json`). |
| `bench.rs`, `bench_extended.rs`, `stress.rs`, `chaos.rs`, `crisis.rs`, `byzantine_behavior.rs` | Simulation, demo and adversary code used by the CLI demo mode and the Byzantine agent. |

## Binaries (`crates/crci-node`)

| Binary | Purpose |
|---|---|
| `crci-node` | Main CLI. `--listen` (+ `--peers`/`--dial`) runs a TCP node with the HTTP API on port 8080. `--send … --to …` sends one message. `--byzantine <mode> --to …` runs an adversary that sends signed frames (`replay`, `false_allclear`, `sybil`, `flood`, `partition_heal`) or frames that must be rejected (`bad_signature`, `unsigned`, `unsigned_mce`). With no arguments it runs a scripted in-process demonstration and serves the API. Experiment options for a `--listen` node: `--emit-count`/`--emit-interval-ms`/`--emit-delay-ms` originate signed messages periodically; `--replay-after-ms`/`--replay-copies` make the node send every gossip message several times from then on (fault injection); both delays count from process start, or from `--experiment-epoch-unix-ms` so that many nodes share one schedule. `--corrupt-signatures` (with `--corrupt-for-ms` to stop after a while) makes the node corrupt the signature of everything it sends from the fault on. `--defence full|static-bucket|vanilla`, `--strikes-to-ban K` and `--replay-window W` (at most 1024) switch defences off or change the strike threshold and the replay window (baselines and ablations; the defaults are the protocol as shipped). Origination, acceptance and bans are logged with a Unix-millisecond timestamp (`at_ms=`). |
| `byzantine_agent`, `adv_client` | Stand-alone adversary clients. |
| `uniffi-bindgen` (in `crci-core`, feature `bindgen`) | Generates Kotlin bindings. |

## Android and web

- **Android:** `crci-android` loads `libcrci_core.so` (built with `cargo ndk`, not committed) through the
  bindings in `app/src/main/kotlin/dev/crci/android/ffi/CrciCore.kt`. The app calls the FFI surface
  directly; it does not use the HTTP API.
- **Dashboard:** `web/dashboard` reads `/api/v1/peers`, `/chain/head`, `/health` and the
  `/ws/divergences` WebSocket of one node (default `http://localhost:8080`).

## Build features

| Feature | Effect |
|---|---|
| `test-utils` | Test-only helpers for `EncryptedStore`; enabled for tests through a dev-dependency. |
