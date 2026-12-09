# Shared IsOS foundation

[SDK overview][doc:sdk] · [CPU bridge][doc:sdk.infra] · [Log aggregation][doc:design.isos.logger] · [中文][doc:sdk.foundation:zh]

`isos-foundation` owns common Rust primitives used by the IsOS manager, EI and EOS: clocks and clock-domain identities, bounded diagnostic records and local writers, bounded I/O, Unix exchange, CPU shared memory and session framing. The Python `isos_foundation` package calls the same native library for time, record handling and simulator clock alignment. It is a library in each process, not a fourth owner, a global clock daemon or a requirement that local logs pass through the manager.

Owner-specific admission, lifecycle events, resource budgets, authentication policy, node behavior and Stop proof remain with their owners. The native node [plugin ABI][doc:sdk.native] is a different interface; loading this foundation does not register graph ports or authorize hardware. `isos-infra` is reserved for ML infrastructure and no longer owns these generic primitives. That reservation does not provide an implemented ML service.

See the [deployment and data trace architecture][doc:system.overview.time-trace] for graph and publication references and the [manager deployment ID][doc:design.isos.runtime.deployment-id] for the managed `run_id` format.

Shared Rust builds preserve finite binary64 values across JSON encoding and decoding. This keeps numbers represented as `f64` stable when a typed observation passes through multiple owner and manager transports.

## Choose the shared interface

| Task | Interface and owner |
| --- | --- |
| Read local time or format UTC | Rust `time` and Python clock facade described below |
| Normalize, redact, render or write a diagnostic record | Rust `logging` and Python logging facade described below |
| Estimate simulator time in one clock epoch | Rust clock aligner and the native alignment operation below |
| Use bounded Unix HTTP, CPU memory or owner data sessions | [CPU bridge contract][doc:sdk.infra] |
| Choose a log directory, retained events, owner readiness or Stop outcome | Owning runtime and [log collector][doc:design.isos.logger] |

## Shared indexed identities

`identity` owns one common opaque identity representation for new operation/correlation identities across IsOS, EI and EOS. A value is one ASCII string: `id1_<root>` followed by zero through four `_<index>` segments. The root is exactly 32 lowercase hexadecimal characters from 128 bits of operating-system randomness; each index is a canonical positive decimal `u32` (1–4294967295, no leading zeros). The complete value is at most 64 bytes. Exceeding either depth or byte limits rejects; ancestry is never truncated or replaced with a hash.

| Value | Meaning |
| --- | --- |
| `id1_0123456789abcdef0123456789abcdef` | Root scope; fixture root only |
| `id1_0123456789abcdef0123456789abcdef_1` | First explicitly allocated child |
| `id1_0123456789abcdef0123456789abcdef_1_2` | Second child under that delegated scope |

An index carries stable ancestry and ordering inside its allocating scope, not wall time, execution outcome, device identity or global execution order. Status, timestamps, units and errors stay in their owning payloads. One owner allocates indices for each parent scope and may delegate distinct child scopes to other processes. Independent EI/EOS counters under the same received parent would collide; deterministic `child(1)` is not a unique allocator by itself. Parent/ancestry comparison uses complete parsed segments, so child 1 is not an ancestor of child 10.

Rust and Python use the same native parser/generator. Root generation currently uses Linux nonblocking getrandom; other targets explicitly reject generation while parsing/ancestry remain available. Root allocation fails on unavailable operating-system entropy; there is no PID, clock or Python UUID fallback. A local allocator uses checked indices and rejects exhaustion. Callers retain a generated request/command ID before possible release and reuse it for identical retries; generating a new ID must never replay an uncertain action. There is no identity allocation server and no collector round trip on the command or Stop path.

**Compatibility.** Existing accepted correlation and command strings retain their exact values. The versioned operator and robot command interfaces declare `event_id` where it identifies an operation. Diagnostics continue using `correlation_id` for causal grouping. Ancestry can connect an event with its child operations, and admission and outcomes are verified at the owning boundary.

| Reference | Owning contract |
| --- | --- |
| `event_id` identifies one request, activation, or executable command. Related operations can use child IDs. | [Robot command flow][doc:design.isos.robot] |
| `run_id` identifies a deployment attempt. `session_id` identifies an active core instance in that run. | [IsOS runtime][doc:design.isos.runtime] |
| Saved node paths and declared port names identify graph endpoints. Settings belong to the saved node in its revision. | [Saved node instances][doc:sdk.node.saved-node-instance] |
| `robot_id` and `hardware_id` select a managed hardware binding. | [EOS hardware SDK][doc:sdk.eos.hardware] |
| A publication origin identifies one retained sample across pool aliases. The destination cursor advances that pool's read position. | [EOS publication origin][doc:interfaces.server.eos.pool-origin] |

**Failure at diagnostics:** Failure to allocate correlation metadata cannot block cancellation/Stop or replace a real operation outcome. Diagnostic-only producers omit unavailable correlation metadata. The existing HTTP error envelope requires a string, so its explicit `correlation_unavailable` sentinel preserves the HTTP error/status when allocation fails; this sentinel is neither unique nor canonical and supplies no causal grouping. Admission requiring a real command/operation identity must reject before egress when generation fails. Actual owner run/command fences and receipts remain authoritative.

**Library API:** Rust `identity::Id` supplies `random`, `parse`, `as_str`, `indices`, `child`, `parent`, `root` and strict `is_ancestor_of`; serde encodes one validated string. `IdAllocator::random()` or `IdAllocator::new(parent)` allocates checked children through thread-safe `next()`. Python `isos_foundation.identity` exposes `new_id`, `parse_id`, `child_id`, `parent_id`, `root_id`, `is_ancestor_id` and a single-owner thread-safe `IdAllocator`. The Python allocator owns only its lock/counter; native Rust owns parsing, construction and entropy. Do not reconstruct another allocator for an already allocated parent namespace.

```python
from isos_foundation.identity import IdAllocator, child_id, parse_id

operation = IdAllocator.random().next()
command = child_id(operation, 1)
print(parse_id(command))
```

The example allocates one fresh scope, then explicitly delegates command child 1. Retain these identities with actual operation state rather than rerunning allocation for a retry.

## Clock domains

UTC identifies persisted events and supports human correlation. Host monotonic time measures elapsed duration, transport budgets, watchdogs and Stop deadlines. Simulation time identifies physics steps and simulated observations. Keep the source domain, clock ID and reset epoch with timestamps; only subtract or align values whose declared domain and identity permit it. A common API does not make clocks on different hosts comparable.

Rust `time::Clock` supplies `monotonic_ns() -> u64` and `unix_timestamp_ns() -> Option<i64>`. `SystemClock` reads the host clocks; `ManualClock` supports explicit injected time in tests. `before_deadline(now_ns, deadline_ns)` is true only while `now_ns < deadline_ns`; expiry at equality is not extended. Clock readings never adjust host time.

On Linux, monotonic readings use `CLOCK_MONOTONIC` with domain `steady_boot` and clock ID `steady_boot:<boot-id>:time_ns:<namespace-inode>`. Matching domain and clock ID identify one host-boot and time-namespace clock. Owners keep their time namespace fixed for their lifetime. Other platforms use an explicit process-local domain rather than claiming cross-process comparability. UTC availability is explicit; callers must not turn an unavailable wall clock into a valid event timestamp.

Existing observation source timestamps are preserved. Lifecycle timeouts always remain on host monotonic time, including while simulation is paused, reset or running faster than real time. Python's clock facade uses the native clock contract rather than an independent fallback implementation.

## Simulator clock alignment

The aligner estimates simulation time from authoritative simulator samples. It does not step physics, change the simulator rate, rewrite source timestamps or set the host clock. This library interface is available for owner composition; it does not add a graph clock node or automatically wire a clock source into the current demo. A simulator producer must still declare and implement its owner-approved time exchange.

Each sample has the following required fields; integers are nonnegative `u64` values.

| Sample field | Type / unit | Meaning |
| --- | --- | --- |
| `clock_id` | string / — | Identity of the authoritative simulation clock, 1–128 UTF-8 bytes without control characters; samples in a request use one ID. |
| `host_clock_id` | string / — | Identity of the capture clock, 1–128 UTF-8 bytes without controls; all samples use one matching host monotonic clock ID. |
| `epoch` | integer / — | Reset generation; a newer epoch discards the previous mapping. |
| `step` | integer / — | Simulator step order within the epoch. |
| `simulation_ns` | integer / ns | Authoritative simulation timestamp at capture. |
| `host_monotonic_ns` | integer / ns | Capture time in one matching host monotonic domain. |
| `paused` | Boolean / — | Whether this sample reports a paused simulation. |
| `uncertainty_ns` | integer / ns | Producer's uncertainty bound for the sample. |

The caller supplies all configuration; the alignment operation has no hidden environment override.

| Configuration field | Type / unit | Meaning and bounds |
| --- | --- | --- |
| `max_sample_age_ns` | integer / ns | Positive maximum permitted age of the latest authoritative sample. |
| `min_rate` | number / simulation ns per host ns | Finite minimum accepted rate, at least zero. |
| `max_rate` | number / simulation ns per host ns | Finite maximum accepted rate, from `min_rate` through `1000000`. |
| `max_uncertainty_ns` | integer / ns | Maximum permitted uncertainty in the returned estimate. |

An operation accepts 1–64 ordered samples. Samples and alignment configuration reject unknown fields; `now_ns` cannot precede the latest capture and must be read from `host_clock_id`. Mixing capture clock identities rejects. Within an epoch, host capture times must increase and step/simulation values must not rewind; epoch values cannot decrease. A paused final sample freezes the estimate. After resume, two active samples are required to establish a rate. The mapping uses rate and offset within the current epoch; uncertainty includes sample uncertainty, fit residual and rate uncertainty accumulated with age. Stale samples or excessive uncertainty reject instead of fabricating a fresh timestamp.

The result contains `clock_id`, `host_clock_id`, `epoch`, estimated `simulation_ns`, authoritative `source_simulation_ns`, `host_reference_ns`, `rate`, `uncertainty_ns`, `paused` and `sample_age_ns`. Timestamp and duration fields use nanoseconds; the rate is dimensionless. The result is an estimate for correlation, not evidence that an observation is fresh enough for hardware admission.

## Diagnostic records and local writing

The [log interface][doc:interfaces.server.isos] owns reused event fields and collection semantics. The foundation performs common normalization, bounded redaction and readable/JSONL formatting. EI/EOS reviewed event code allowlists, admitted node paths and lifecycle evidence remain owner policy; a syntactically valid generic record does not qualify a lifecycle claim.

Rust `logging::normalize_event(&Value)` returns a normalized record or a bounded validation error. `render_readable(&Value)` returns one readable line for a normalized record. The line shows the node pointer when present and escapes control characters. `append_record(directory, stem, record, WriteConfig, &LogPolicy)` writes an already-normalized record to local producer files, preserving its fields and timestamps. Rendering escapes control characters for one readable line, but rendering and writing do not apply generic secret redaction again. Call normalization first unless the owner has supplied a reviewed record; append still requires the normalized event fields. The writer is independent of the manager collector; manager unavailability cannot stop another owner's local diagnostics.

Normalized records are bounded to 64 KiB and 64 top-level keys. The common value sanitizer keeps at most 1024 characters of each string, the first 32 collection entries and depth below six, adding truncation/depth markers. The text sanitizer removes controls, redacts common inline credential/URL markers and limits messages to 4096 UTF-8 bytes. Structured secret keys become `<redacted>`, excluded raw payload/media keys become `<excluded>`, and URL values become `<redacted-url>`. Caller-provided file locations and effective configuration are explicit; the foundation does not discover a node's operational settings or read private configuration behind its caller.

The writer requires an absolute directory without parent traversal and a stem of 1–64 ASCII letters, digits, `_` or `-`. `WriteConfig` defaults to `max_bytes:8388608` and `backups:5`; accepted bounds are 1–1073741824 bytes and 0–16 backups. `max_bytes` is a rotation trigger: one record may exceed the trigger but never the 64 KiB record bound, and the next successful append rotates. JSONL detail and readable severity follow the resolved policy below. Directories/files use private `0700`/`0600` permissions. No-follow handling rejects symlink ancestors and symlink, nonregular, FIFO, hardlinked or foreign-owned destinations. An advisory lock has a 100 ms monotonic total deadline; timeout returns an I/O error instead of blocking Stop indefinitely. Owner-specific stricter budgets still apply. Logging failure remains observable to the caller and does not prove that a domain operation failed or completed. The JSONL and readable appends are not one transaction; a write error can follow partial local output, so retry remains caller policy.

**Detail policy:** `LogPolicy { level, detail, flow_interval_ms }` defaults to `info`, `standard`, and 1000 ms. Severity accepts trace/debug/info/warn/error; detail accepts minimal/standard/verbose; the interval is 100–60000 ms. `append_record` requires resolved policy without reading configuration. Minimal keeps status; standard also samples records explicitly tagged `fields.log_kind:"flow"` and omits tagged `detail`; verbose keeps per-event details. WARN/ERROR records meeting the severity floor remain in JSONL regardless of detail or sampling. Explicit flow/detail records never enter readable files; the owner emits operational failures separately. Untagged records are status. Optional `fields.stream_id` is a nonempty, control-free string of at most 256 UTF-8 bytes; it separates flow windows along with source, event code, node and run. Accepted samples report `fields.flow_suppressed` when records were suppressed. Cardinality overflow uses a bounded aggregate window and marks `fields.flow_overflow:true`; counts in that window are not attributed to one stream. Filter state is bounded to 256 stream keys and 64 sink identities per process. `RecordFilter` supports injected elapsed durations for deterministic tests. Sampling never establishes delivery success or actuator outcome.

Readable output uses `<module>@IsOS-aether-v0.2.3[LEVEL][UTC timestamp]: message`, with no metadata dump or extra event-code bracket; structured fields stay in JSONL. Canonical JSON source identities retain `@aether-v0.2.3`. `color_readable` colors only the severity marker (error red, warning yellow, info green, debug blue); callers enable it only on a terminal. File writers never emit ANSI colors.

## Native ABI

The C header is [isos_foundation.h](../../../contract/foundation/isos_foundation.h). ABI version `1` is independent of product, node-plugin and graph versions. `isos_foundation_abi_version()` returns the ABI identity; clients reject a different version before using the remaining functions. Buffers and clock snapshot storage belong to the caller; no Rust allocation is transferred across the boundary.

`isos_foundation_clock_read(IsosClockSnapshot *out)` writes `monotonic_ns:u64`, `unix_timestamp_ns:i64`, `unix_available:u32` and `reserved:u32`. The timestamp is meaningful only when `unix_available` is `1`; `reserved` is zero. A successful native call is not a source-clock mapping.

`isos_foundation_call(request, request_len, output, output_capacity, output_len)` accepts UTF-8 JSON requests of at most 65536 bytes. The caller provides an output buffer of at least 65536 bytes. A smaller buffer returns before executing the operation and reports the required capacity, so callers never repeat a write merely to discover its response size. Responses use `{"ok":true,"value":...}` or `{"ok":false,"error":...,"message":...}`; inspect the JSON outcome even when the native call succeeds.

| Native return | Meaning |
| --- | --- |
| `0` | A response was written; inspect its `ok` field. |
| `1` | Invalid pointer/argument or request bound. |
| `2` | Output capacity insufficient; operation was not executed and required capacity is 65536 bytes. |
| `3` | A Rust panic was contained at the ABI boundary; the caller must not infer operation success. |

The dispatcher uses the following request fields; replies return the value shown inside the envelope.

| `op` | Additional fields | Returned `value` |
| --- | --- | --- |
| `limits` | None | Integer limits: `abi_version:1`, `buffer_bytes:65536`, `value_chars:1024`, `collection_items:32`, `value_depth:6`, `record_bytes:65536`. Byte counts are bytes; character/item/depth counts have their named units. |
| `id_new` | None | Fresh canonical root string from OS entropy. |
| `id_parse` | Required string `id`. | `{id,root,indices,parent}`; parent is null for a root. |
| `id_child` | Required canonical `id` and positive integer `index` fitting u32. | Canonical child string; bool/fraction/overflow/bound violations reject. |
| `id_parent` | Required canonical `id`. | Parent string or null for a root. |
| `id_root` | Required canonical `id`. | Canonical root string. |
| `id_is_ancestor` | Required canonical `id` and `other`. | Boolean strict complete-segment ancestry; equality is false. |
| `clock_info` | None | `clock_id`, `domain`, `monotonic_ns` and nullable `unix_timestamp_ns`. |
| `sanitize_value` | Required `value`; optional `key` (default empty string) and `depth` (default zero). | Sanitized JSON value. |
| `sanitize_text` | Required string `text`; optional `max_bytes` (default 4096, capped at 65536). | Sanitized string. |
| `normalize_event` | Required `event` object. | Normalized record. |
| `render_event` | Required untrusted `event` object. | One readable line after common normalization/redaction. |
| `render_record` | Required normalized `event` object. | One readable line preserving admitted fields, with control characters escaped. |
| `append_event` | Required `directory`, `stem`, untrusted `event`, `max_bytes` and `backups`; required resolved `policy` object. | Null after normalization and local writing succeed. |
| `append_record` | Same fields, with an owner-admitted normalized `event`. | Null after validation and exact local writing succeed; no generic re-normalization. |
| `align_clock` | Required `samples`, `config` and `now_ns` described above. | Clock-alignment estimate. |

`normalize_event` requires nonempty `source`, `event_code` and `message`; missing `timestamp` uses native UTC and missing `level` uses `info`. Levels are case-normalized to `trace`, `debug`, `info`, `warn` or `error`; `warning` becomes `warn`. Normalized source/code/timestamp strings have byte limits 256/128/64 and no control characters. Optional `run_id`, `correlation_id` and `node_path` are null or nonempty strings of at most 512 bytes; owner interfaces can impose stricter identity/path rules. `fields` is an object or null.

Unknown operations or malformed required values produce `ok:false,error:"operation_failed"` with a sanitized message of at most 512 bytes. Encoding/output failures use `response_invalid` or `response_too_large`. Error messages are diagnostic text, not stable branch selectors. The aligner's `now_ns` must use the samples' host monotonic domain. A rejected operation never selects a fallback clock, transport or destination.

Admitted records reject nesting deeper than 64 levels; exact record APIs reject invalid input instead of truncating typed fields.

## Build, migration and verification

The Python package exposes `isos_foundation.clock.{Clock,SystemClock,SYSTEM_CLOCK,utc_timestamp,clock_info}`, `isos_foundation.logging.{sanitize_value,sanitize_text,normalize_event,render_event,render_record,append_event,append_record}` and `isos_foundation.alignment.{AlignmentConfig,ClockSample,align_clock}`. `Clock` supplies `utc_now() -> datetime`, `monotonic() -> float` seconds and `monotonic_ns() -> int`; `utc_timestamp(clock=SYSTEM_CLOCK)` requires an aware datetime and returns UTC milliseconds. `align_clock(samples, config, *, now_ns)` returns the native estimate as a dictionary. Configuration/sample dataclasses use the same required fields as the native request.

```python
from pathlib import Path
from isos_foundation.clock import clock_info, utc_timestamp
from isos_foundation.logging import append_event, normalize_event

record = normalize_event({
  "source": "example.foundation", "event_code": "foundation_example",
  "message": "Foundation example completed", "timestamp": utc_timestamp(),
  "fields": {"clock_domain": clock_info()["domain"]},
})
append_event(
    Path("data/test/foundation-example").resolve(), "example", record,
    policy={"level": "info", "detail": "standard", "flow_interval_ms": 1000},
)
```

Python `append_event(directory, stem, event, *, max_bytes=8388608, backups=5, policy)` normalizes before writing; `append_record` has the same signature and preserves an owner-admitted record exactly after validation. Both supply explicit native writer configuration and required resolved policy. `EventStream(directory, stem, *, max_bytes=8388608, backups=5, policy)` adapts owner-admitted JSONL text writes to the same native writer; it does not create another event authority. Invalid native outcomes raise `isos_foundation.FoundationError`; ABI requests over 65536 bytes reject before the native call. Python adapts non-JSON/cyclic input to bounded metadata before handing it to the common sanitizer; this is input adaptation, not a second redaction policy.

Build the native workspace component before starting consumers; no log or clock call triggers a runtime build. `./install_dev.sh` stages the built library into the Python package, including when the build uses a configured custom Cargo target directory; packaging stages it as well. The EI environment declares the local foundation package dependency. Runtime loading first selects the package-owned `_native/libisos_foundation.so`; a source checkout can then select its standard `target/debug` or `target/release` build. It does not search an arbitrary working directory or build on import. Wheels contain their platform native library. A missing or incompatible native library raises `FoundationError` with an installation instruction instead of silently switching to Python clocks/logging. Source and packaged consumers use the same ABI. EI's clock/observability facades keep application injection and EI policy while delegating common mechanisms; EOS retains its owner facades and event policies. The IsOS manager's collection, run scopes and Stop evidence remain separate from producer primitives.

```sh
cargo build --locked -p isos-foundation
cargo test --locked -p isos-foundation
```

The [shared conformance fixtures](../../../contract/fixtures/foundation/conformance.json) use identity `isos.foundation@v1` and are exercised by Rust and Python readers. Use the [source checks][doc:contributing.verify-the-changed-boundary] for Rust/Python conformance, clock pause/reset/staleness, bounded output, failure and owner integration. A local library build is not a published package release. The foundation migration is independent of the later EOS source-directory refactor; this interface does not require EOS crate directory moves.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Author nodes and package extensions][doc:sdk]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: api/node</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Author nodes and package extensions](authoring.md)
  - [Node port connections](data-and-connections.md)
  - [Node declarations](declaration.md)
  - [Shared CPU bridge infrastructure](infra.md)
  - [Native plugin C ABI](native.md)
  - [Protobuf package datatypes](protobuf.md)
  - [Node registry and inspection](registry-and-inspection.md)
  - [Saved node instances](saved-instances.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:design.isos.logger]: <../../specs/core/isos/logs.md>
[doc:design.isos.robot]: <../../specs/core/isos/robot.md>
[doc:design.isos.runtime]: <../../specs/core/isos/deployment.md>
[doc:design.isos.runtime.deployment-id]: <../../specs/core/isos/deployment.md#doc-design-isos-runtime-deployment-id>
[doc:interfaces.server.eos.pool-origin]: <../server/eos.md#doc-interfaces-server-eos-pool-origin>
[doc:interfaces.server.isos]: <../server/isos.md>
[doc:project]: <../../../README.md>
[doc:sdk]: <authoring.md>
[doc:sdk.eos.hardware]: <../../specs/core/eos/adapters.md>
[doc:sdk.foundation:zh]: <../../../docs_cn/api/node/foundation_cn.md>
[doc:sdk.infra]: <infra.md>
[doc:sdk.native]: <native.md>
[doc:sdk.node.saved-node-instance]: <saved-instances.md#doc-sdk-node-saved-node-instance>
[doc:system.overview.time-trace]: <../../architecture.md#doc-system-overview-time-trace>
<!-- doc-links:end -->
