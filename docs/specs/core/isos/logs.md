# Log aggregation design

[Graph deployment and process supervision][doc:design.isos] · [Log protocol][doc:interfaces.server.isos] · [Finding logs][doc:isos.first-use]

Use the [deployment ID][doc:design.isos.runtime.deployment-id] in managed `run_id` fields to select the deployment and use record timestamps to locate events within it. For EOS pool deliveries, follow the [publication origin][doc:interfaces.server.eos.pool-origin] to identify the retained data.

## Producer and collector ownership

The [foundation library][doc:sdk.foundation] supplies shared record normalization, redaction, timestamp formatting and local write mechanisms. IsOS collection and EI/EOS event policies remain owner services: a common writer does not authorize a lifecycle event or turn a log line into readiness. Each core owns a human-readable operational `.log` file and a JSONL diagnostic companion. The readable file contains process milestones, changed runtime status, warnings and errors once per occurrence; detailed data/flow observations are JSONL-only. Explicit debug severity can enable readable debug status. Shared policy controls the severity floor, detail preset and per-stream sampling. Launching from a component directory must not create a nested data tree. IsOS obtains bounded owner log pages through private sockets and keeps durable per-core pools with source byte cursors. Separate producer files preserve diagnosis when IsOS is unavailable; durable pools preserve history for a UI that attaches later. Manager tracing error fields are retained with their messages in sanitized JSONL diagnostics; readable operational records use reviewed summaries. Browser diagnostics use the same envelope and readable header. The browser retains a bounded local ring and sends bounded batches through IsOS to the deployment log writer; failed batches remain best-effort and are not replayed. UI records are never owner readiness or Stop evidence.

The collector requests owner pages concurrently in bounded batches every 250 ms, normalizes owner severity labels, validates bounded records, and selects operational INFO records plus warnings and errors. Records without a run identity are bound to the current manager or run scope. Pools rotate at the configured limit, with 8 MiB and five backups as defaults. The collector skips invalid records, preserves valid records later in the page, and reports the skipped count.

Robot observations, images and recordings use their own data interfaces and storage. Diagnostic logs retain bounded metadata and messages rather than raw robot or model payloads.

Built-in and package nodes emit developer diagnostics alongside owner-observed lifecycle, delivery and health transitions. Producers attribute records to the admitted node and run. The readable file includes the node pointer, and JSONL exposes it as `node_path` for exact filtering. IsOS workbench nodes record button and text delivery outcomes plus camera and model monitor availability. They omit operator text and runtime payloads.

## Session and run selection

IsOS selects one concrete diagnostic directory for a manager launch and passes it, the producer stem and resolved policy to EI/EOS and their workers. Default replacement writes `isos.*`, `ei.*`, and `eos-<instance>.*` directly under `data/log/`. With `logging.replace = false`, it creates `data/log/<UTC-launch-time>/` and atomically publishes a relative `data/log/latest` symlink. Writers use the concrete directory, never the symlink. Configuration and bounds belong to [first use][doc:isos.first-use]; shared policy belongs to the [foundation][doc:sdk.foundation].

Replacement happens once at a new manager launch, after the previous run is absent or confirmed stopped and no surviving owner can still write. Manager reattachment and uncertain Stop retain the current directory and history. A lifetime launch lock excludes competing managers. Read-only CLI/API requests never replace logs or create launch folders. Archive retention removes old recognized diagnostic-only launch folders by count and size; it never prunes the active launch or unrelated files. Per-file rotation also bounds an eight-hour active run. Standalone owner tools append to `data/log/` or their explicit log root; they do not clear another owner's logs or independently allocate a platform launch.

Owner memory, command journals, receipts and recordings keep their existing ownership. Manager selections, signing keys, cursor state and durable owner pools live under `data/isos/state/logging/<deployment>/`, outside the diagnostic tree. Bootstrap launcher records initially use the flat root and follow the first archived manager selection. A reused manager keeps its selected folder.

An idle workbench reads manager-session scope, including retained owner startup history. During a run, all three sources are fenced to the selected run. The current-run anchor is selected independently of detail filters, so a severity or node filter cannot hide the first readiness or failure record. Opaque cursors retain scope and filter identity; loss and rotation are surfaced rather than silently restarting from a different run.

## Availability and limits

Lifecycle commands are serialized. Status and monitor reads wait within the manager command budget to avoid misreporting startup as unavailability. A read-only client that closes during this wait does not become a manager fault; lifecycle-command disconnects remain diagnostic events. Clients keep at most one pending poll of each kind and suppress repeated identical connection messages until recovery.

Log history is diagnostic evidence, not authoritative health or Stop proof. The UI must distinguish collection failure, retention gaps, no matching event and pending startup. Secrets, raw media and unbounded payloads do not belong in records. Retention and all field definitions remain in the owning [API contract][doc:interfaces.server.isos]. Historical checks are in [verification records][doc:versions].

[中文][doc:design.isos.logger:zh]

**Cursor recovery:** IsOS merges accepted manager and owner records by timestamp. Signed opaque continuations bind the filter, run, file identity and byte offsets; rotation or run changes resume from a safe boundary with a gap diagnostic. Owner pools and their source cursors survive manager-session diagnostic reset. Readers reject symlinks, malformed or oversized records and mismatched source cores. Idle scope retains prior owner history but restricts manager records to its current session; deployment scope selects one exact run across all cores.

**Verification:** Reproduce layout, retention, reattachment and Stop checks with `cargo test -p isos runtime::logs -- --test-threads=1`, `cargo test -p isos --test log_layout_cli -- --test-threads=1`, and `ei/.venv/bin/python -m pytest crates/isos/tests/test_launcher_stop.py -q`. The real-process layout test starts idle owners without applying a graph or commanding hardware. Local evidence is retained in ignored `data/test/runtime-logging/` and `data/test/logging-cleanup/`; rotation and sampling are tested with bounded fixtures rather than an eight-hour hardware run.

**Catalog failure checks:** `cargo test -p isos --bin isos node_options` passes 15 prerequisite and pin-selection tests; `cargo test -p isos --bin isos manager_log` passes the nested-error/redaction regression; `cargo test -p isos-foundation --lib` passes 61 shared primitive tests. The manager unit suite passes 550 tests with three explicit environment-dependent skips. Commands and output for this repair are retained in ignored `data/test/demo-runtime-repair/`.

**Node diagnostics checks.** Run `cargo test -p isos --bin isos runtime::logs`, `cargo test -p isos --bin isos runtime::manager::isos_external`, and `cargo test -p isos --test log_layout_cli -- --test-threads=1`. These passed for node attribution in both file formats, invalid-record isolation, owner auto-launch, log rotation, and continued delivery to a healthy external worker during peer failure and recovery. Evidence is retained in ignored `data/test/node-logging/`.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Graph deployment and process supervision][doc:design.isos]

**Read next:**

- [P06 shared JSONL event fixtures][doc:crates.isos.tests.fixtures.jsonl-events]
- [P07 current-run log cursor fixtures][doc:crates.isos.tests.fixtures.log-cursors]
- [EI P06 event fixtures][doc:ei.tests.fixtures.jsonl-events]
- [P06 EOS event design fixtures][doc:tests.fixtures.jsonl-events]
- [P07 IsosUI log cursor fixtures][doc:ui.tests.fixtures.log-cursors]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/core/isos</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Graph admission and deployment lifecycle](deployment.md)
  - [IsOS build and deployment preparation](init.md)
  - [Built-in discovery and external worker hosting](node-host.md)
  - [IsOS node SDK and external workers](node-sdk.md)
  - [Package manager design](packages.md)
  - [Model control of simulated robots](robot.md)
  - [Workbench design](workbench.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:crates.isos.tests.fixtures.jsonl-events]: <../../../../crates/isos/tests/fixtures/jsonl_events/README.md>
[doc:crates.isos.tests.fixtures.log-cursors]: <../../../../crates/isos/tests/fixtures/log_cursors/README.md>
[doc:design.isos]: <../isos.md>
[doc:design.isos.logger:zh]: <../../../../docs_cn/specs/core/isos/logs_cn.md>
[doc:design.isos.runtime.deployment-id]: <deployment.md#doc-design-isos-runtime-deployment-id>
[doc:ei.tests.fixtures.jsonl-events]: <../../../../ei/tests/fixtures/jsonl_events/README.md>
[doc:interfaces.server.eos.pool-origin]: <../../../api/server/eos.md#doc-interfaces-server-eos-pool-origin>
[doc:interfaces.server.isos]: <../../../api/server/isos.md>
[doc:isos.first-use]: <../../../start.md>
[doc:project]: <../../../../README.md>
[doc:sdk.foundation]: <../../../api/node/foundation.md>
[doc:tests.fixtures.jsonl-events]: <../../../../tests/fixtures/jsonl_events/README.md>
[doc:ui.tests.fixtures.log-cursors]: <../../../../ui/tests/fixtures/log_cursors/README.md>
[doc:versions]: <../../../changelog.md>
<!-- doc-links:end -->
