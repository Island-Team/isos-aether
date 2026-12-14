<a id="eos-dispatcher"></a>

# Command admission and dispatch

[中文][doc:design.eos.dispatcher:zh] | [Hardware resources and command admission][doc:design.eos] > Command admission and dispatch

The Rust Dispatcher checks a movement request before an adapter receives it. Discovery reads an immutable registry snapshot built from the validated node profile. Each request names one node and one typed mode. Dispatcher resolves the node once and checks its declared capability, observed health, required sample freshness, deadline, numerical limits, and safety state. The adapter makes the final physical decision. Planning, trajectory generation, and inverse kinematics belong outside this layer.

<a id="why-the-tree-exists"></a>

Package-contributed node types use the same Dispatcher admission rules as built-in types. A package safety declaration cannot grant an actuator route without an accepted adapter and Stop implementation.

## Independent part nodes

The single-part graph node and the existing multi-part graph node both configure the same Rust admission implementation. Normalized bindings retain the selected hardware, command input, and Dispatcher port; one hardware node has one owner across both forms. Part-node instances have separate durable admission state and scoped Stop, while the EOS owner and native hardware worker can remain shared. The [built-in node contract][doc:nodes.eos.dispatcher] owns settings and port identities.

Delta conversion belongs inside the admitted release operation, after duplicate/conflict detection. It reads a fresh ready joint sample, applies configured joint directions, and validates the resulting absolute target before invoking hardware. The durable signature is based on the original input command, so retrying a completed increment cannot recompute a different target from a later observation. Missing feedback, stale health, numerical overflow, and target-limit violations reject movement. A release whose outcome is unknown remains inhibited under the existing journal rules.

On Linux, each dispatcher child executes the running EOS owner image through `/proc/self/exe`. A later Run can create fresh admission workers even if a rebuild has replaced the owner executable pathname; the child remains paired with the running owner protocol. Other platforms use the current executable path. This does not restart an uncertain dispatcher within a Run.

## Command lifecycle

Every command has a caller-supplied `command_id` and monotonic deadline. `Dispatcher::new_durable` opens an exclusive, bounded journal directory. It syncs a versioned reservation and then a `releasing` record before calling an adapter. A duplicate ID returns its stored outcome; conflicting reuse is rejected. On restart, an unfinished record becomes `outcome_unknown` and is never automatically released again. Corrupt or oversized records prevent startup. The in-memory constructor remains for tests and in-process prototypes; the managed Rust runtime uses the durable constructor. A failed journal write before release rejects the command; a failed terminal write after release leaves its outcome uncertain.

Emergency stop latches process safety before calling every actuator's independent stop method. The dispatcher no longer holds a release lock across a potentially blocking adapter call. The adapter must latch stop at its physical write boundary so a delayed submission cannot actuate after stop; the CXX mocks implement and test this rule. The mock test proves stop returns while a submission is blocked, but a real controller's stop latency and independent velocity watchdog still require measurement before cutover. An observation or validation failure degrades that node's Rust-side health; `refresh_node` clears the fault only after a valid, fresh probe. Health, safety, and physical stop errors remain visible separately.

<a id="r03-governed-actuator-admission-design"></a>

## Command admission and durable identity

<a id="admission-and-durable-identity"></a>

**Admission and durable identity.** Each public motion ingress builds a canonical command with its command ID, IsOS deployment `run_id`, caller role, server-proven ingress, active saved revision, exact primitive/version and binding source, hardware target, typed arguments, and a separately checked monotonic deadline. Dispatcher durably reserves this identity before possible physical release. Credentials and transport request IDs are excluded from the durable signature; role, scope, ingress, run ID and revision are included. A repeated ID with the same canonical request returns its retained state. A changed revision, role, binding, target or argument conflicts and never releases. A new IsOS deployment rotates its run ID and grant; an old result cannot be claimed as success for the new run. A released `OUTCOME_UNKNOWN` is terminal for that ID and is never retried automatically.

Stop records retain role, run ID, stop kind (`MotionStop`, `RobotStop`, or `SafetyEstop`), exact target, revision where required, and recovery marker. Get, Watch, and Cancel enforce the journaled caller scope and run. After reservation, Dispatcher checks the release barrier, safety latch and inhibit, exact binding and adapter kind, active revision, authorization, node lifecycle and fresh health, required typed observations, finite values and configured units, and remaining deadline. It writes `Releasing` durably before calling an adapter. Queue expiry or a journal failure before release results in zero adapter calls. Ambiguous physical release, terminal persistence loss, or a crash after `Releasing` becomes durable `OUTCOME_UNKNOWN` and inhibits motion until explicit stop recovery proves a safe state. A transport timeout or disconnect never proves completion or cancellation.

<a id="verification-boundary"></a>

**Verification boundary.** The [frozen cases](../../../../tests/fixtures/r03_admission_revision/cases.json) cover managed revision provenance, missing and stale revisions, caller grants, exact bindings, typed limits, fake-clock health and deadlines, blocked-queue rechecks, duplicate IDs, journal failures, restart, concurrent Stop, and former bypass paths. Unit tests use fake clocks and one-call adapters; integration tests use the real Rust listener and private socket with a stub adapter. Physical controller deduplication and selected service child stop/reap timing need separate owner qualification and are not inferred from these mocks.

**Recovery by admission outcome**

| Condition | What it protects | Recovery |
| --- | --- | --- |
| Binding, revision, authority or payload checks fail before release | A valid command must address the intended adapter in the intended run and use that adapter’s units and contract. | Reject the individual command. Recheck the graph binding or submit a corrected request. |
| Required health or measured feedback is temporarily unavailable | A relative command needs a current, valid starting state. | Reject the command without release. The node can recover after a valid fresh probe. |
| Release or persistence outcome is unknown | Sending a second command could repeat motion that already occurred. | Inhibit motion and require explicit Stop recovery with proof before clearing the barrier. Consult the retained journal for the correlated command and run. |
| Stop races with release | A delayed adapter write could otherwise actuate after Stop. | Close Dispatcher admission and latch at the adapter’s write boundary. Both checks are required because release crosses that boundary. |

<a id="eos-local-logs"></a><a id="doc-design-eos-dispatcher-eos-local-logs"></a>

## EOS local logs

The EOS owner and arm worker append to the instance diagnostic files selected by the [shared launch log layout][doc:design.isos.logger]. IsOS reads operational owner pages for its log panel. The owner API returns lifecycle and activation results; log records remain local.

Each record has a UTC RFC 3339 timestamp, lowercase level, source, and message. Run-scoped records include the run ID. The mock arm source is `eos.hardware.mock.arm@aether-v0.2.2`; worker system events use `eos.aether_runtime.worker@aether-v0.2.2`. The owner records a worker loss once when observed and records failed Run or Stop outcomes. An activation reply, rather than a log line, proves the command's terminal result.

## Route scheduling

Graph contract · [Runtime foundation][doc:design.eos.runtime.eos-runtime-foundation]

**Delivery.** A graph edge names one producer output and one consumer input. IsOS owns `priority` and the derived `frequency_hz` in saved bytes; EOS owns delivery after both endpoints are admitted. IsOS derives the edge cap from the destination instance input `desired_rate_hz.max`. The registered source output `frequency_hz` declares its expected production frequency and does not itself cap delivery. The [hardware interface][doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary] owns the target status fields and bounds.

<a id="scheduling-delivery-algorithm"></a><a id="delivery-algorithm"></a>

**Delivery algorithm.** An optional finite positive `frequency_hz` starts with one delivery token. After consuming it, a new token needs positive elapsed monotonic nanoseconds. For `rate <= 1e9`, compare `(elapsed_ns as f64) * rate >= 1e9`; this product is bounded below `1.85e28` for `u64` nanoseconds. For `rate > 1e9`, permit one token at the next distinct nanosecond tick. Do not calculate `1 / rate` or convert its period into an integer duration: the G06 wire admits positive subnormal values and the largest finite `f64`. A backward observation leaves the last-consumption timestamp unchanged. Consume the token on each consumer attempt, including a failed attempt, and reset the consumption timestamp to that attempt; never bank more than one token or burst after a stall. Without the field, there is no edge cap. Waiting samples remain queued under the class policy; a scheduler visit with queued work and no token increments `cap_wait_count`, not `gap_count`. The producer's own ceiling and adapter safety limits remain independent. Aggregate diagnostics instead of logging each sample.

Ready edges share weighted deficit round robin in bytewise route-key order. A **service slice** visits at most 64 distinct routes and makes at most 64 delivery attempts; the next slice resumes at a persistent cursor pointing after the last visited route. A budget exhaustion never resets the cursor to the first key. A complete round is a traversal of every ready route once, possibly spanning many slices. Nice-like `priority` in `[-20,19]` maps to positive `weight = 20 - priority` (`40..1`). On its visit a ready route gains `weight` units of credit, capped at 1024; one unit is 64 KiB of serialized payload, and a delivery costs `max(1,ceil(bytes/65536))` units, capped at 1024. It can make multiple attempts while it has credit and the slice has attempt budget; after the visit the cursor advances even if credit remains or the attempt budget was exhausted. Unused credit carries to the next round; an empty queue discards credit. A capped route with no token gets one `cap_wait_count` visit, consumes no credit, and is skipped until its next round visit. With 65 or 256 continuously ready one-unit routes at weight one, all are visited within two or four slices respectively; with arbitrary positive weights, every continuously ready route is visited within at most 256 slices because each nonempty slice advances over at least one distinct route. A weight-one maximal payload accumulates enough credit after at most 1024 visits, while higher weights can make proportionally more attempts. The loop never uses OS thread priority or promises real-time scheduling. Synthetic state/event tests exercise fairness without registering new graph routes.

Stop atomically closes evidence admission and fences in-flight publication. Before draining a potentially large queue or waiting on any evidence worker, the runtime invokes Dispatcher `emergency_stop` for admitted actuators and records any stop failure. It then cancels queued records. Each route has at most one in-flight consumer acceptance. That in-flight operation receives a cancellation token and must finish or expire within 100 ms; acceptance before cancellation counts as delivered, while cancellation or deadline expiry counts exactly once as cancelled and a gap. A generation fence rejects late publication after cancellation, including an image that would otherwise appear in `VisionService::capture`. `queue_depth` excludes in-flight work. Joining evidence workers has a 1 s deadline; expiry is a visible stop failure and cannot be reported as a completed join. Route checks cover this local ordering and accounting. The enclosing direct-worker stop, termination, and reap path has its own verification; route checks alone does not prove physical safe stop.

The 100 ms acceptance deadline applies to the gate consumer, which uses a cancellable slot lock. A camera adapter capture is a separate synchronous producer call and may block; shutdown fences its later publication, waits up to 1 s for evidence workers, and exits with failure if a worker remains blocked. Rust cannot kill that blocked thread or claim that it joined. The existing adapter host timeout and direct-worker stop/reap remain separate owner boundaries.

A gate consumer prepares a frame without changing its visible slot. Under the same scheduler lock used by shutdown admission sealing, the final deadline and cancellation check commits the frame, delivered generation, counter, and acceptance timestamp together. Shutdown seals the scheduler before Dispatcher `emergency_stop` and drains queues only afterward; a paused producer cannot enqueue after the seal. Camera sampling computes a saturating `Duration` for every admitted finite positive `max_rate_hz`, including subnormal values, and polls stop at 100 ms intervals while waiting.

<a id="scheduling-visionservice-integration-seam"></a><a id="visionservice-integration-seam"></a>

**VisionService integration seam.** The former `VisionService` capture host has been removed. Concrete image validation belongs to `crates/eos-builtin-nodes/interface/egress/standard_vision_flow.rs`; native source callbacks and media delivery belong to the System owner. See [Vision transfer][doc:nodes.eos.interface.eosinterfaceegresscameraflowv02] and the [pool runtime][doc:design.eos.pools] for current supported delivery and Stop boundaries. The scheduling invariants above do not qualify the removed capture host.

<a id="scheduling-diagnostics-and-acceptance"></a><a id="diagnostics-and-acceptance"></a>

**Diagnostics and acceptance.** The owner-only runtime socket target `route_status` returns validated EOS-local declarations, ordered by key, with no payload. Active rows expose configured QoS, queue depth, delivered/wait/loss counters and last successful monotonic delivery; local design-only and fixed rows have null scheduling values, `routed:false`, and no inferred health. Cross-core declarations are omitted. IsOS remains the deployment-status authority. Tests cover exact-route admission, similar but unrouted types, fake-clock caps including extreme finite values and backward time, 65/256-route cursor progress, latest replacement, FIFO/global saturation, consumer error, bounded in-flight stop and emergency-stop ordering, and the invariant that no edge creates a second actuator route. [First use][doc:eos.first-use.inspect-observation-delivery] describe the implemented behavior and remaining qualification work.

## Graph command delivery

The robot demo carries `robot_command@v0.2` from EI to EOS command ingress, then through its ordinary `command` output into Dispatcher `request`. Ingress validates and forwards the envelope without invoking Dispatcher. The envelope retains target binding, command identity and command/Stop operation. Dispatcher validates its owner-assigned identity and selected hardware binding, then defers its internal admission work to the owner so the synchronous worker callback cannot deadlock on its own owner. The existing durable admission and physical release path remains authoritative. Its configured part output must match the hardware input edge; it is not an unrestricted software publication to actuators. The owner retains the latest `receipt` for each Dispatcher in the active Run. Execute reads that outcome even when the graph has no EOS→EI receipt edge. Disconnecting ingress from `request` produces no admission intent.

<!-- doc-links:start -->
[doc:design.eos]: <../eos.md>
[doc:design.eos.dispatcher:zh]: <../../../../docs_cn/specs/core/eos/dispatcher_cn.md>
[doc:design.eos.pools]: <pools.md>
[doc:design.eos.runtime.eos-runtime-foundation]: <hardware-runtime.md#doc-design-eos-runtime-eos-runtime-foundation>
[doc:design.isos.logger]: <../isos/logs.md>
[doc:eos.first-use.inspect-observation-delivery]: <../../../start/eos.md#doc-eos-first-use-inspect-observation-delivery>
[doc:nodes.eos.dispatcher]: <../../node/eos/dispatcher/parts.md#doc-nodes-eos-dispatcher>
[doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary]: <../../node/eos/hardware/mock.md#doc-nodes-eos-hardware-eos-mock-arm-hardware-boundary>
[doc:nodes.eos.interface.eosinterfaceegresscameraflowv02]: <../../node/eos/interface/egress.md#doc-nodes-eos-interface-eosinterfaceegresscameraflowv02>
<!-- doc-links:end -->
