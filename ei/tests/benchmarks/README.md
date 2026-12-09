# EI Q03 fixed owner benchmarks

[中文][doc:ei.tests.benchmarks:zh]

These are local evidence measurements, not capacity or release thresholds. Run from a pinned checkout with `uv sync --extra dev --extra vec`. Save JSON under an ignored `data/test/<run-id>/ei-bench/` directory and retain command output. The default invocation runs one warm-up and five measured repetitions:

```sh
uv run python tests/benchmarks/ei_q03.py --case stage-baseline --output data/test/<run-id>/ei-bench/stage-baseline.json
uv run python tests/benchmarks/ei_q03.py --case stage-contended --output data/test/<run-id>/ei-bench/stage-contended.json
uv run pytest -q tests/benchmarks/test_ei_q03.py
```

`--items` and `--runs` are diagnostic overrides; release evidence uses 10,000 stage offers and five measured runs. Stage resource samples use `{"backend":"robot-a","reference":"robot","sample":{"eos_robot_id":"robot-a","text":"ready"}}` (92 canonical bytes, SHA-256 `e389fc4fa4bda35e7565b6d2d42b6c8b1625c1ba9935b4bd4f8f374f654d1955`) with `r-00000` through `r-09999`; contended observations independently use `{"items":[]}` (12 bytes, SHA-256 `eef46741adfc3a9f76294d3b78f37a45f113092ac9d44ee77c7a038a88ff09a1`) with `o-00000` through `o-09999`. The JSON output records both exact canonical published payload hashes and lengths. Each 1 ms offer tick publishes resource first and, in contention, observations second, then drains exactly one ready item. The post-offer barrier drains once per 1 ms until `delivered + overflow = offered` on each active route with no pending value, or fails after two seconds. Stage latency is monotonic ingress-to-handler. The single latest-value slot may coalesce offers; the benchmark verifies IDs, counters and post-Stop silence.

Neither stage case sends actuator or safety traffic. Results are offered-rate-limited and do not represent maximum capacity.

## Reusable node and flow harness

`harness.py` separates measurement from the case. A case supplies a callable accepting the sequence number and returning only when its documented completion boundary is reached. The callable closes over its typed fixture, node or flow; it must validate the output identity and payload. `AsyncHandler` runs an awaited handler on one persistent event loop. `Lane` either invokes inline or uses one consumer thread with bounded pending work. It supports FIFO rejection and one-slot latest replacement. This first version measures sequential completion; it is not a concurrent async executor or a universal graph runner.

`measure` offers a fixed number of samples against an absolute monotonic schedule. Generator delay is retained, not removed by shifting the next scheduled time. Zero rate is an explicit saturation experiment. Receipts distinguish successful completion, handler failure, queue rejection and latest replacement. After draining, every accepted identity must be completed, failed or replaced, with no duplicate/reordered receipt and no pending work. Stop failure raises rather than reporting successful cleanup. Arbitrary handler failures become failed receipts; transport cases additionally require their peer to exit successfully.

Reports include offered/accepted/completed/rejected/replaced counts; offer-to-completion, schedule-to-completion, handler duration and generator-lateness percentiles; deadline misses; sampled queue high-water; elapsed time and parent-process CPU. `unsatisfied` includes unsuccessful offers plus completed samples exceeding the schedule-based deadline. Latency percentiles alone exclude failed/rejected/replaced samples and must never be compared without these counts. Raw offers and receipts are optional. Parent CPU excludes child processes; memory, allocation, internal copy counts and physical latency are not measured. Queue high-water is sampled and can undercount a slot consumed immediately.

A handler boundary must be stated: callback return, receiver acknowledgement, durable EOS admission and physical completion are different measurements. A caller can construct its own payload and bind a synchronous or async node without changing the scheduler or report format. For example:

```python
lane = Lane(lambda sequence: validate(node.handle(make_input(sequence))), capacity=64)
result = measure(lane, items=2000, rate_hz=1000, deadline_us=2000, raw=True)
```

Use `Lane(handler, capacity=1, policy="latest")` for replaceable pending state. Replacement cannot cancel an already active handler. FIFO and latest results are different delivery semantics. Node/domain validation remains in the case; the harness does not confer a graph route or actuator authority.

### Real EI flow case

`node_flow.py` measures current `StageRuntime` resource publication through its admitted local edge to a bound callback. It reuses the Q03 graph fixture and validates the delivered identity plus post-Stop silence. It includes event construction and runtime routing but no perception algorithm, model, EOS crossing or actuator. This is a real runtime-delivery case with a stub consumer, not end-to-end cognition qualification.

### Temporary method comparison

`compare.py` and `probes.py` are experimental test-only adapters. They do not replace the owner protocol. All probes use the same six `float64` values and padding meaning; JSON and packed binary have different encoded byte lengths. Metadata records sequence-zero payload hashes and encoded sizes. Each peer receives 100 unmeasured warm-up calls per case. Runs rotate case order deterministically, and each case creates a fresh peer. Measured calls include encoding and receiver validation; IPC includes a sequence acknowledgement. The Rust peer checks the same packed vector and padding but has a different allocation/runtime implementation, so its comparison is an implementation comparison rather than a carrier-only claim.

| Case | Pattern and copying | Contention and limits |
| --- | --- | --- |
| Inline JSON | Encode/decode and validate in caller | No process crossing; generator can be delayed by handler |
| Queue JSON / packed | Same handler behind a bounded thread queue | Python thread scheduling and object allocations; no process crossing |
| Unix stream JSON / packed | Persistent socket pair, length framing, one outstanding request/ack | Socket buffering and serialized service; stream reads may be partial |
| Unix sequenced packet, packed | Message-preserving socket pair, one outstanding request/ack | Kernel socket buffers; not a streaming/pipelined implementation |
| Shared slot, packed | Python shared array, interprocess condition, copy on write/read, acknowledgement | One slot under a shared lock; not lock-free, zero-copy, or an immutable EOS pool export |
| Unix stream Rust, packed | Same framing and vector semantics; native receiver | Standalone test peer, not Dispatcher or EOS owner |

These compare concrete implementations. They do not prove universal socket/shared-memory rankings. In particular, the acknowledged shared slot does not test a native atomic ring or latest-state mapped read. Candidate follow-ups are pipelined framed sockets, compact generated codecs, native SPSC rings and independently paced latest-state readers. Network streaming, middleware, multi-reader fanout, remote clocks and bulk/GPU buffer transfer require separate adapters.

### Reproduce

Use a prepared EI development environment; substitute its Python/tool paths if this worktree has no dependencies. From repository root:

```sh
mkdir -p data/test/ei-benchmarks
rustc --edition=2021 -O ei/tests/benchmarks/socket_peer.rs -o data/test/ei-benchmarks/socket-peer
PYTHONPATH=ei ei/.venv/bin/python -m tests.benchmarks.compare --output data/test/ei-benchmarks/comparison.json --items 1000 --runs 3 --rates 1000 0 --padding 0 4096 --raw --rust-peer "$PWD/data/test/ei-benchmarks/socket-peer"
PYTHONPATH=ei ei/.venv/bin/python -m tests.benchmarks.compare --output data/test/ei-benchmarks/latest.json --items 1000 --runs 3 --rates 1000 0 --padding 0 --policy latest --raw
PYTHONPATH=ei ei/.venv/bin/python -m tests.benchmarks.node_flow --output data/test/ei-benchmarks/stage.json
PYTHONPATH=ei ei/.venv/bin/python -m pytest ei/tests/benchmarks -q
```

The 2 ms deadline in these commands is an exploratory reporting threshold, not a controller requirement. At saturation, completion latency is conditional on bounded admission; inline cases cannot reject work and are not directly comparable to queue cases. Run paced trials below saturation to compare latency, then saturation trials to inspect overload. Do not claim maximum IPC capacity from a one-outstanding acknowledgement implementation. Keep complete output and failures beside raw JSON in ignored `data/test/<run-id>/`.

### Extension and decision gates

Start with small state/control messages, then add workloads with explicit fields, units, source age, payload size and delivery semantics. Sweep rate, payload size, route count and fanout; inject slow consumers, CPU contention, bursts, disconnects and restarts. Measure Stop separately from data acceptance. Peer crashes, stale run/generation, expired targets and uncertain command recovery require actual owner/Dispatcher cases before production cutover. Current probes test transport identity and cleanup, not those owner semantics.

Select a method only when required offered rate, deadline success, freshness and resource bounds hold together across repeated runs. Discrete commands retain EOS durable identity and admission. Latest state may replace pending samples. Continuous setpoints need an explicit stream epoch, sequence/expiry and EOS watchdog contract. Bulk references need a separate lifetime/quota design. Discovery or equal payload shape never grants an actuator route.

### Exploratory result: 2026-11-21

On the recorded Linux x86-64/Python 3.12 host, three 1,000-sample repetitions at 1,000 Hz produced the following median of per-run p99 offer-to-completion values. IPC values include acknowledgement, not one-way or physical latency. Small packed payloads were 56 bytes; padded packed payloads were 4,152 bytes. The table preserves the historical summary; [evidence retention][doc:testing] explains retirement of the old raw data and exploratory logs.

| Case | Small p99, µs | 4 KiB padding p99, µs |
| --- | --- | --- |
| Queue packed | 117 | 114 |
| Unix stream JSON | 320 | 606 |
| Unix stream packed, Python peer | 229 | 245 |
| Unix sequenced packet packed | 265 | 281 |
| Shared slot packed, Python peer | 303 | 867 |
| Unix stream packed, Rust peer | 193 | 239 |

No paced case rejected an offer. The JSON socket case missed the exploratory schedule-based 2 ms threshold on 9 of 3,000 small offers and 29 of 3,000 padded offers; no other paced case missed it. This is tail behavior on one host, not a reproducible product bound. Saturation runs reject many offers and do not establish maximum transport capacity. The shared-array adapter performs Python sequence copies under a lock: its result cannot rank a native shared-memory ring. The real stage case delivered 2,000/2,000 at 1,000 Hz, with offer-to-completion p99 approximately 222 µs and no exploratory deadline miss.

Provisional choices: keep in-process typed values for internal nodes; test bounded queues/latest slots for decoupled local work; advance persistent typed Unix streams as the first small-data IPC candidate. Sequenced packets are a framing alternative without a measured advantage here. Retain the existing EOS operation boundary for discrete commands until an actual owner benchmark can compare equivalent guarantees. Continuous control still requires a pipelined/expiry/watchdog case before selection. Larger buffers remain undecided: 4 KiB padding does not qualify image/tensor transport or cross-process borrowing.

The separate latest-policy sweep retained exact accounting: each queued saturation case completed three of 3,000 offers and replaced 2,997, demonstrating coalescing rather than lossless throughput. At 1,000 Hz, JSON stream replaced one of 3,000 offers; other queued cases completed all offers. Verification passed 14 benchmark tests, the full EI suite (708 tests), Ruff/format, focused and full Pyright, all six import contracts, Rust formatting and documentation checks. Complete commands and output are in the evidence directory above. The probes do not exercise production EOS owner admission or continuous-control watchdogs.

## Sustained CPU-buffer streaming smoke

`streaming.py` reuses `Lane` and `measure` for paced production, then adds independent acknowledgement reading and a three-frame in-flight window. The producer can continue while earlier frames are consumed. Both methods have the same in-flight bound. The socket path sends length/sequence/slot metadata and a sequence-prefixed binary buffer over a persistent Unix stream; the receiver allocates one bytearray and fills it with `recv_into`. The shared path copies into one of three shared-memory slots and sends only metadata over the socket; the receiver scans a mapped view. Slot reuse follows actual send order rather than offered sequence, because latest replacement skips sequence values. No slot is reused before the matching ordered acknowledgement.

The receiver checks the embedded sequence and scans the full logical payload with CRC32 before acknowledgement. This detects corruption and wrong-slot reuse without comparing only a static payload prefix. Fixture creation is excluded; publication copies, socket transfer, scheduling and checksum scanning are included. Inputs are synthetic valid raw layouts, not capture, inference, compression, image decoding, GPU transfer or production owner execution.

| Workload | Logical payload | Default rate | Exploratory age threshold |
| --- | --- | --- | --- |
| Control | Six float64 values, 48 bytes | 1,000 Hz | 2 ms |
| Tensor | float32 `[1,64,128,128]`, 4 MiB | 60 Hz | 16.667 ms |
| Point cloud | 100,000 float32 XYZI points, 1,600,000 bytes | 30 Hz | 33.333 ms |
| Image | Raw RGB uint8 `[1080,1920,3]`, 6,220,800 bytes | 30 Hz | 33.333 ms |

Every transmitted payload also has an eight-byte sequence prefix; framing/acknowledgements are additional overhead. Default latest policy has one pending frame and three in flight. Replaced offers are counted, not claimed as delivered. FIFO is a separate bounded rejection experiment. Receiver-completion times use the same host monotonic clock, so reports provide offer-to-validation and schedule-to-validation distributions, receiver deadline misses and unsuccessful offer counts. Sender handler completion means write completion and must not be confused with receiver completion.

RSS is sampled every 100 ms for parent and peer. Shared slot storage is explicitly bounded; parent RSS also includes growing harness offer/receipt records and their final serialization. This is a finite streaming smoke, not proof of leak-free constant-memory operation. Worker peak RSS and CPU include one warm-up frame. After production, all acknowledged sends must match receiver identities; the sender drains, the worker exits, the acknowledgement reader joins, and only then shared memory is closed/unlinked. Stop timing here is graceful test cleanup, not emergency or physical Stop.

```sh
PYTHONPATH=ei ei/.venv/bin/python -m tests.benchmarks.streaming --output data/test/ei-stream-smoke/streams.json --seconds 30
PYTHONPATH=ei ei/.venv/bin/python -m tests.benchmarks.streaming --output data/test/ei-stream-smoke/control-long.json --seconds 120 --cases control
PYTHONPATH=ei ei/.venv/bin/python -m tests.benchmarks.streaming --output data/test/ei-stream-smoke/slow-image.json --seconds 5 --cases image --receiver-delay-ms 50
PYTHONPATH=ei ei/.venv/bin/python -m pytest ei/tests/benchmarks/test_streaming.py -q
```

A smoke pass requires intact ordered payloads, exact completed/replaced/rejected accounting, at most three in flight and clean process/thread/mapping cleanup. Delivery percentage and deadline misses remain reported performance outcomes, not hidden pass conditions. Long-duration soak qualification, concurrent streams, Rust bulk peers, allocation/copy instrumentation, peer-crash fault injection and production run/Stop fences require further cases.

### Streaming smoke evidence: 2026-11-21

The 30-second cases completed with valid ordered payloads and cleanup on both methods. Each tensor stream delivered 1,800/1,800 frames at 60 Hz (~240 MiB/s); each cloud and RGB stream delivered 900/900 at 30 Hz (~45.8 and ~178 MiB/s). Schedule-to-receiver-validation p99 was socket/shared: tensor 7.439/6.612 ms, cloud 3.735/2.630 ms, image 10.987/9.028 ms. These bulk cases had no misses of their exploratory frame-period thresholds. Each 30-second 1,000 Hz control stream replaced some pending offers: socket delivered 29,968/30,000, shared 29,971/30,000; schedule p99 was 0.271/0.258 ms, with 0/1 misses of 2 ms respectively.

Two additional 120-second 1,000 Hz control processes ran concurrently with each other and the remaining bulk cases. Socket delivered 119,838/120,000 (162 replaced), shared 119,842/120,000 (158 replaced), with no payload/order failure. Schedule p99 was 0.284/0.272 ms; observed maximum 7.020/5.718 ms; 1/3 delivered samples exceeded 2 ms. Graceful shutdown was about 10 ms. Peer RSS was flat over each sampled steady window; parent RSS increased about 83–85 MiB because the harness retains per-offer/receipt records. This does not qualify a constant-memory production stream. The changing concurrent workloads mean these results are smoke observations rather than a controlled carrier ranking.

Raw per-case counters, CPU, sampled RSS and cleanup durations are in ignored `data/test/ei-stream-smoke/`. Fixed synthetic source buffers are reused and only the sequence prefix changes; source generation, real image/tensor variability and inference allocations remain outside measurement. The tests support advancing typed sockets for small data and evaluating mapped shared buffers for large data, but neither constitutes a production EI↔EOS route or GPU transport qualification.

A 10-second 10,000 Hz control stress offered 100,000 values per method: socket delivered 95,072 and replaced 4,928; shared delivered 95,607 and replaced 4,393. Schedule p99 was 0.236/0.172 ms, with 1/0 delivered values over 2 ms. Payload/order and shutdown checks passed, but this is explicitly not lossless 10 kHz capacity.

A 50 ms-per-frame slow RGB consumer over five seconds delivered socket 86/150 and shared 94/150; all delivered frames exceeded the 33.333 ms freshness threshold. With three allowed in flight, shared schedule p99 reached 254 ms. `--slots 1` reduced it to 146 ms (91/150 delivered), but did not restore freshness. Latest replacement acts only on pending offers; it cannot retract already selected or in-flight frames. This is evidence to design receiver-side expiry/supersession and tune the window, not to infer that faster shared-memory publication preserves fresh state automatically. Slot storage dropped from about 17.8 MiB to 5.9 MiB. All these runs used synthetic buffers and Python peers; 24 benchmark correctness tests and focused typing/lint/format checks passed.

## Production CPU codec comparison

`infra.py` drives the actual `isos_foundation.transport` codec against the Rust `isos-foundation` echo peer, using the same control/tensor/cloud/image fixture layouts. It reports bounded synchronous RTT, complete payload/metadata validation and descriptor cleanup. Each SHM request and response allocates and seals an immutable buffer; the temporary reusable-slot probe above has different costs and lifetime guarantees. See the [owning runtime guide][doc:design.ei.runtime.bridge.cpu-owner-data-lane] for commands, results and limitations. Current production node input remains admitted JSON; a codec benchmark does not enable arbitrary binary node ports.

<a id="eos-ei-dataflow"></a>

## Production EOS→EI context dataflow fixture

The [runtime guide][doc:design.ei.runtime.bridge.cpu-owner-data-lane] maps each proposed dimension to evidence, lists all 29 JSON matrix results and repeated baselines, and identifies remaining acceptance work. Coverage is incomplete: this suite has no end-to-end multi-MiB binary-media or mixed small-data/media contention result.

`dataflow.py` measures native fixture hardware → real EOS owner/worker → typed pool writer/export → production EOS–EI transport → real EI owner → external package process → observation admission → part rendering → context compilation. Workloads derive from the existing demo; generated graphs and owner projections stay in ignored evidence directories. The source is deterministic native test hardware, with no model or actuator execution.

The external package process composes the production `Admission`, `PartContextNode` and `ContextCompilerNode` classes internally. Public package-to-built-in graph routes are currently unavailable; `graph_gap` records that limit. This tests the implemented owner/package boundary and production context classes, rather than qualifying the missing public graph connection or a public perception node. It invokes owner projections directly and does not qualify IsOS Apply: pool exports require `in_process`, IsOS requires matching endpoint carriers, and EI cross-owner route claims require `unix_socket` with contract version `1`. A declared bridge does not itself convert carriers or schedule egress. Each source/consumer has its own package process and compiler; multi-part prompt assembly remains covered by the separate context correctness suite. Package IPC, JSON encoding/validation, integrity hashing and the fixture's per-observation `asyncio.run` cost are included. Compilation uses explicit sampled requests with an interval chosen for each run, respecting the compiler's maximum of 256 retained request identities; rendering continues between compilations.

Build release binaries before correctness checks and timed runs. Run cases sequentially with no concurrent builds. From repository root:

```sh
CARGO_BUILD_JOBS=2 cargo build --release -p aether-runtime --bins --lib
EOS_EI_BENCH_BIN_DIR="$PWD/target/release" PYTHONPATH="$PWD/ei:$PWD" ei/.venv/bin/python -m pytest ei/tests/benchmarks/test_dataflow_eos.py ei/tests/benchmarks/test_dataflow_faults.py ei/tests/benchmarks/test_dataflow_report.py ei/tests/benchmarks/test_dataflow_endpoints.py -q
PYTHONPATH="$PWD/ei:$PWD" ei/.venv/bin/python -m tests.benchmarks.dataflow --bin-dir target/release --suite smoke --seconds 5 --warmup 2 --output data/test/eos-ei-smoke
PYTHONPATH="$PWD/ei:$PWD" ei/.venv/bin/python -m tests.benchmarks.dataflow --bin-dir target/release --suite matrix --seconds 5 --warmup 2 --output data/test/eos-ei-matrix
PYTHONPATH="$PWD/ei:$PWD" ei/.venv/bin/python -m tests.benchmarks.dataflow --bin-dir target/release --suite baseline --seconds 60 --warmup 5 --runs 3 --output data/test/eos-ei-baseline
PYTHONPATH="$PWD/ei:$PWD" ei/.venv/bin/python -m tests.benchmarks.dataflow --bin-dir target/release --suite soak --seconds 600 --warmup 5 --output data/test/eos-ei-soak
```

The 29-case matrix includes separate `admission-only`, `admission-fanout` and `part-only` endpoints alongside full `context` cases. Receipts identify the endpoint and omit timestamps for stages that did not run; non-context modes compile no requests. The four-case baseline covers admission at 1,000 Hz, full context at 1,000 Hz, heavy text and two-source/four-consumer fanout.

Use a fresh output directory per invocation; `--labels` selects case names from the chosen suite. Explicit `EOS_EI_BENCH_BIN_DIR` makes unavailable binaries or fixture prerequisites fail the EOS correctness tests instead of silently skipping them. These are reproduction commands, not evidence that every duration has already been run.

The matrix sweeps 10/30/60/100/500/1000 Hz; joint, health, text, detection, pose, image, cloud and tensor logical JSON; 512/4096/12000/32768-byte envelopes; 1/2/4 sources; and 1/2/4/8 consumers, using selected orthogonal cases rather than every Cartesian combination. Mixed traffic, a slow consumer and source failure are separate cases. Image/cloud/tensor cases exercise JSON shape and size, not raw media ABI, Vision processing, GPU buffers or multi-megabyte binary transfer. Large semantic content is explicitly summarized before part rendering; transport integrity still checks the complete fixture data and padding. EOS pool-to-EI Apply admission permits at most 32,768 sample bytes; the negotiated EI owner input frame limit is a separate 1 MiB boundary. A larger transport limit does not authorize larger pool exports.

The `mixed-heavy` matrix case currently exposes a production canonical-output copy-quota limit. JSON reads reserve the encoded sample plus three times a decoded bound: `128 * structural_tokens + encoded_bytes + 8192`, counting punctuation outside quoted strings. The fixture calculates the authored resource grant from that complete JSON bound. The separate canonical `@host` grant remains `6 * max_sample_bytes + 65536`, which is insufficient for dense detection/cloud arrays even when their encoded bytes satisfy the pool limit. This change leaves that production policy unchanged. A strict expected-failure EOS regression requires intended automatic dense-JSON delivery and records this precise blocker; ordinary dense-array resource reads must pass. The runner retains each failure, continues independent cases, and exits with status 1 if any case fails. Consequently, the full matrix currently reports the blocked case instead of claiming an all-pass result.

Raw JSONL receipts retain source/receive/admission/render/compile monotonic timestamps, sequence and consumer identity, full data/padding hashes, rendered sizes and summary flags. Source UTC comes from the fixture's realtime timestamp; local durations use the same host monotonic domain. Source→receive includes hardware callback, writer, pool, export and transport time: these internal EOS stages are not separately timestamped. Reported downstream intervals include fixture work between their timestamps. Context latency uses only explicitly compiled receipts, while render latency covers delivered samples.

Receive-window counts and latency summaries exclude warm-up. Whole-run source counters and complete-receipt accounting include warm-up and drainage; do not divide one window's deliveries by another window's offers. Reports expose gaps/coalescing, duplicates/reordering, per-stream rates/fairness, sampled process-tree CPU/RSS/FDs, Stop and cleanup. RSS sums shared pages, sampling can miss short-lived work, and allocation/internal-copy counts are not instrumented. Finite retained evidence does not establish constant-memory production operation.

Keep `invocation.json`, `environment.json`, per-case `report.json`, raw receipts, source reports, package fixtures, graph projections and process logs together under ignored `data/test/<run-id>/`. Environment records include executable and fixture-source hashes. The runner copies runtime evidence into each case's `runtime/` directory so receipts and failures remain available independently of its temporary socket paths. Correctness requires integrity, valid ordering and proven cleanup; delivery rate and latency are measured outcomes, with no newly asserted performance threshold.

Optional installed-package MuJoCo qualification runs separately, using explicit local paths:

```sh
MUJOCO_BENCH_PACKAGE=/absolute/path/to/installed/mujoco-package
MUJOCO_BENCH_CONFIG=/absolute/path/to/local/mujoco-config.toml
PYTHONPATH="$PWD/ei:$PWD" ei/.venv/bin/python -m tests.benchmarks.mujoco_fixture --package-root "$MUJOCO_BENCH_PACKAGE" --config "$MUJOCO_BENCH_CONFIG" --bin-dir "$PWD/target/release" --output data/test/eos-ei-mujoco --seconds 5
```

The helper reads the installed package and configuration without installing or modifying either, and launches its service in a separate temporary runtime. It preserves source simulation timestamps and reports only EI receive→context latency; simulation time cannot be subtracted from the host monotonic clock. Context freshness uses attributed EI receive UTC because source wall-clock freshness is unavailable. Keep the resulting qualification evidence separate from the deterministic-source matrix.

### Existing demo built-in context binding

`demo_context.py` selects the exact `ei/cognition/context/part` and `ei/cognition/context/compiler` declarations from `tests/fixtures/graph/mock-control.nodes.json`, including their unchanged settings and authored `part.section → compiler.section` binding. It starts the production EI owner in a separate process, supplies attributed status and operator goals through `/v1/node-input`, and verifies the compiled context contains the current status, source timestamp and sequence. It projects only these two nodes, excluding model and actuator execution. The ephemeral owner projection stays in ignored evidence; no additional saved graph is authored.

```sh
PYTHONPATH="$PWD/ei:$PWD" ei/.venv/bin/python -m pytest ei/tests/benchmarks/test_demo_context.py -q
PYTHONPATH="$PWD/ei:$PWD" ei/.venv/bin/python -m tests.benchmarks.demo_context --items 12 --interval-ms 20 --output data/test/eos-ei-demo-context
```

This bounded check allows at most 16 requests, preserving the demo compiler's default request budget. It reports caller-observed HTTP roundtrips for part input and compilation, plus status-to-verified-context elapsed time across status/goal/compile requests. Request construction, socket exchange, validation, routing and response handling are included; the compile interval also includes semantic output verification. Cold first calls remain included, with no warm-up or throughput claim. The report records the demo file SHA-256, exact selected node declarations, binding proof, raw outputs, environment/source hashes, successful Stop and post-Stop rejection, and confirms the demo file is unchanged. This directly exercises the existing demo's built-in local context route; EOS delivery into those built-ins remains blocked by the documented carrier and owner-route gaps and is not claimed by this check.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Contributing][doc:contributing]
<!-- doc-reading:end -->

<!-- doc-links:start -->
[doc:contributing]: <../../../docs/contributing.md>
[doc:design.ei.runtime.bridge.cpu-owner-data-lane]: <../../../docs/specs/core/ei/bridge.md#doc-design-ei-runtime-bridge-cpu-owner-data-lane>
[doc:ei.tests.benchmarks:zh]: <README_cn.md>
[doc:project]: <../../../README.md>
[doc:testing]: <../../../docs/testing.md>
<!-- doc-links:end -->
