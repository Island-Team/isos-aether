<a id="eos-gateway"></a>

# Gateway transport and request isolation

EOS currently exchanges owner requests over a private Unix socket. Its bounded loopback HTTP bridge forwards authorized browser requests to Dispatcher. The public gRPC gateway described below is a target design.

[中文][doc:design.eos.gateway:zh] · [Hardware resources and command admission][doc:design.eos]

## Browser request and result routing

[Owner control contract][doc:interfaces.server.eos.authorized-browser-result] · [Historical changes][doc:versions.retired-dispatcher-docs]

The browser uses IsOS for the saved and active graph revision and the loopback HTTP bridge for a bounded `primitive_typed` request. EOS validates the run-scoped grant, one active target, typed payload, health, and revision before Dispatcher prepares a journal record. The browser cannot reach a raw actuator or another caller's result.

<a id="browser-submission-and-result"></a><a id="submission-and-result"></a>

**Submission and result.** Dispatcher writes a durable `Prepared` record before an admitted managed browser request can return `InProgress`. One bounded worker passes through the existing release gate, writes `Releasing`, calls the adapter once, and stores the terminal result. At most eight managed browser movements may occupy worker slots. Exact duplicate IDs read the retained result; changed signatures reject. Failed durable terminal writes make the ID unavailable, inhibit movement, and retain capacity until sealing or recovery. Recovery cancels a `Prepared` record without physical replay and classifies a `Releasing` record as uncertain.

The bridge validates the public length hint and parsed body against the 16 KiB bound. It writes the private byte count from its own compact JSON serialization; EOS checks that exact private count. This allows equivalent numeric JSON representations across JavaScript and Rust without relaxing the payload bound.<a id="browser-inspect-a-browser-primitive-result"></a>

<a id="inspect-a-browser-primitive-result"></a>

**Inspect a browser primitive result.** After IsOS reports the deployment running, inspect its saved and active revision and EOS live readiness. In the EOS panel, select one **active primitive binding instance**. The panel shows its registered type and instance descriptions, one graph target, movement type and units, plus owner-reported target health. A draft binding or an unchanged display name alone does not authorize a command. Obtain EOS monotonic time through the loopback bridge, submit the typed `primitive_typed` payload with the active saved-byte revision and a fresh command ID, and keep the local `sending` state until EOS returns that ID and a status. The browser never supplies the private grant or an independent hardware target.

An `InProgress` acknowledgement follows a durable `Prepared` journal write and may arrive before adapter release. It proves only that EOS retained the command ID; EOS checks typed movement limits before this acknowledgement. If the submission response is lost, keep the ID and use the guarded read; never send the movement again. EOS admits at most eight such browser submissions at once, and a full lane gives a durable `Rejected` result for a valid new ID. Stop remains available through IsOS while a result is pending.

The bridge writes a sanitized result event under the current run after a valid private response. The published browser command ID remains 1–128 UTF-8 bytes. Command IDs that fit the log identity grammar, including older `ui-<UUID>` IDs and Foundation event IDs, are logged verbatim. IDs outside that grammar and IDs beginning with the reserved `h_` prefix map to the deterministic token in the [event contract][doc:interfaces.server.eos.eos-local-jsonl-log-contract]. Query `GET /api/isos/v1/runtime/logs?view=current&source=bridge&correlation_id=<token>` while the ordinary rotated segment remains retained. The page's unfiltered anchor is the first ready or failure event; it is not the command result. A missing line or collector gap does not change the EOS journal result.

<a id="browser-q01-browser-command-event-design"></a><a id="browser-command-events"></a>

**Browser command events.** The event sink disables writes after a nonblocking error. The bridge does not retry a lost diagnostic in the same process or change the command response. A missing correlated line is an observability gap, not evidence of a command outcome.

The bridge forwards typed browser control and authorized result follow-up to private runtime IPC, validates successful response identity and status, and emits a sanitized event. IsOS admits `bridge_primitive_result` through a dedicated policy that validates its correlation, message and status fields before including it in run logs.

The bridge preserves the published 128-byte UTF-8 browser ID acceptance. It uses the exact command ID as event correlation when safe and a deterministic opaque token for other valid IDs, so existing same-run follow-up remains possible without logging arbitrary text. After a private response, it emits a result event only when `ok` is true, the result ID equals the request ID, and the status is in the published Dispatcher enum. It does not derive status from HTTP 200 or a request body. A bounded 1024-entry status cache suppresses repeated `InProgress` polls and terminal reads while retaining submit and first observed terminal transitions. The shared nonblocking event sink serializes bounded writes from client threads; a failed write is diagnostic loss, never command failure or a reason to replay movement. The [owner event contract][doc:interfaces.server.eos.eos-local-jsonl-log-contract] defines the token mapping, every field, and the safe response boundary.

Boundary tests use a private runtime stub for immediate terminal, `InProgress` then `Completed`, wrong ID/status, missing grant, same-run 128-byte/non-ASCII IDs, duplicate follow-up, sustained polling, cache eviction, concurrent calls, and sink failure. Cross-owner integration compares the raw bridge event with IsOS's normalized line, current-run log page, UI-visible ID and one EOS journal outcome. The log proves correlation and admission of a sanitized owner event; the journal remains outcome authority.

## Public gRPC target

**Target.** This earlier design describes a public gateway. The current owner API uses the private Unix socket and loopback HTTP path above.

[Owner contract][doc:interfaces.server.eos.grpc-r02-frozen-rust-subset] · [First-use replay](gateway.md#grpc-first-use) · [Machine cases][doc:tests.fixtures.r02-grpc-gateway]

### Composition and publication

Add a bounded `tonic`/`prost` server module to `aether-runtime` and generate Rust stubs from the existing checked-in protobuf files at build time. Pin generator versions and vendor or verify Google API imports; compare a descriptor set against the committed wire identities so a build cannot silently renumber fields. The private `aether-runtime` process remains selected by IsOS. CLI configuration adds a loopback gRPC port (default 16200) and optional owner-permissioned Unix path; these are distinct from the current private JSON-control socket. Reject wildcard binds unless an explicit deployment policy authorizes them. A duplicate or unsafe socket path fails before readiness.

The applied graph is read-only for this process; a new graph generation requires process restart, so the four startup discovery calls cannot straddle an in-process graph replacement. Live health and capability availability may change, but binding identity does not. If later hot refresh is added, it must publish a complete generation and provide a client retry boundary rather than returning a mixed set across separate RPCs.

### Reads and bounded streams

`CaptureFrames` resolves the admitted camera device ID once, checks robot name and live health, and takes 1 or 2 distinct fresh frames from an EOS-owned two-frame cache. Encode with the existing `VisionFrame::encode_jpeg` boundary or validated JPEG preview; verify SOI/EOI, dimensions, timestamp and distinct capture identity. Response ≤16 MiB and JPEG ≤8 MiB each. Honor deadline and cancellation at both cache wait and encode; a timeout cannot leave an unbounded task. An unavailable cache yields `UNAVAILABLE`, and an overfull response yields `RESOURCE_EXHAUSTED`.

### Operations and durable identity

Implement the release coordinator as a writer-preferred movement permit barrier owned by Dispatcher, separate from the journal mutex and emergency-stop latch. A movement acquires a permit before `begin_release`, checks inhibit/deadline under the barrier, writes `Releasing`, and holds the permit across the adapter call and its terminal or fenced physical boundary. RobotStop atomically closes new movement permits before persisting its inhibit; after the inhibit sync it waits for prior permits, including a movement paused after `Releasing` but before the adapter, to drain before fanout. No journal mutex is held while waiting or calling an adapter. A call returning `Accepted`, `Ambiguous` or an error after possible physical release leaves an unresolved generation even if its thread exits. The stop route must obtain adapter-proven quiescence or fence that generation at the physical write boundary before it can claim a terminal stop; otherwise it times out as `OUTCOME_UNKNOWN`, leaves inhibit durable, and never clears it using a single stopped observation. After a crash, reconstruct unresolved `Releasing` movements from the journal and establish an adapter epoch fence or equivalent proof before declaring movement available or clearing any RobotStop inhibit. The independent `SafetyEstop` path remains preemptive and does not wait on this barrier. A deterministic test pauses movement immediately after synced `Releasing` but before its adapter call, starts RobotStop, confirms no stop fanout or clear can overtake that movement, then releases it and confirms the ordered stop; a second branch leaves the movement ambiguous and checks inhibited unknown recovery.

Before Prepared, validate the maximum 64-target snapshot and reserve bounded result space using the 256-byte per-part reason cap; sanitize and truncate actual reasons on return. If serialization exceeds its bound before Releasing, return `RESOURCE_EXHAUSTED` with zero adapter calls and no inhibit transition. If a write or result serialization fails after a call may have occurred, preserve `OUTCOME_UNKNOWN` and the inhibit, never retry that ID, and retain only durably confirmed per-part results. Test a concurrent movement request during fanout, a pre-release injected overflow, and a post-possible-release injected overflow separately.

Translate `DispatchResult` to v2 Operation and canonical `primitive.ack` in one pure projection, including matching ID, primitive/version, accepted bit, status, sequence and bounded result. Do not invent `FAILED` or `TIMED_OUT` from undifferentiated movement outcomes; R02 stop commands have their own confirmed `FAILED` result and R03 may add distinguishable movement causes. `WatchOperation` sends the current record then at most one terminal update. A disconnected watch neither cancels nor retries the command; recovery is `GetOperation` with the same ID. `CancelOperation` uses Dispatcher cancellation and is command-targeted; it cannot stop a subsequent command on that device. The explicit stop capability and shutdown path handle motion clamping. The current synchronous Dispatcher may return terminal immediately; the watch contract still works for future pending adapters.

<a id="grpc-first-use"></a>

### Gateway concurrency and cancellation

The listener reads bounded retained health and status snapshots; HAL probes do not run on tonic request threads. A missing, failed, or stale snapshot makes the corresponding device unavailable. Fresh resource and frame responses include sample age metadata. Sixteen movement permits are separate from reserved controlled and emergency Stop permits, so queued movement cannot consume the Stop route.

A pending `WatchOperation` sends current state and a terminal update if one arrives before the caller deadline. At the deadline it returns `DEADLINE_EXCEEDED`; clients use the same operation ID with `GetOperation`. A lost Submit response, cancelled watch, or deadline does not authorize another physical release.

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/core/eos</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [EOS hardware adapters](adapters.md)
  - [Command admission and dispatch](dispatcher.md)
  - [Hardware worker readiness and shutdown](hardware-runtime.md)
  - [Hardware adapter selection and sampling](hardware.md)
  - [EOS direct-call node library](library.md)
  - [Hardware node discovery and construction](node-host.md)
  - [EOS node and skill SDK](node-sdk.md)
  - [EOS pool resources and export nodes](pool-sdk.md)
  - [Observation storage, leases and freshness](pools.md)
  - [Inference requests and cancellation](providers.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.eos]: <../eos.md>
[doc:design.eos.gateway:zh]: <../../../../docs_cn/specs/core/eos/gateway_cn.md>
[doc:interfaces.server.eos.authorized-browser-result]: <../../../api/server/eos.md#doc-interfaces-server-eos-authorized-browser-result>
[doc:interfaces.server.eos.eos-local-jsonl-log-contract]: <../../../api/server/eos.md#doc-interfaces-server-eos-eos-local-jsonl-log-contract>
[doc:interfaces.server.eos.grpc-r02-frozen-rust-subset]: <../../../api/server/eos.md#doc-interfaces-server-eos-grpc-r02-frozen-rust-subset>
[doc:tests.fixtures.r02-grpc-gateway]: <../../../../tests/fixtures/r02_grpc_gateway/README.md>
[doc:versions.retired-dispatcher-docs]: <../../../changelog.md#doc-versions-retired-dispatcher-docs>
<!-- doc-links:end -->
