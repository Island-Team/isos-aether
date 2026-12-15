# Log aggregation design

[中文][doc:design.isos.logger:zh] | [Graph deployment and process supervision][doc:design.isos] > Log aggregation design

Runtime owners write their own log files. The IsOS manager serves bounded pages from those files when operators and clients inspect a deployment.

Use the [deployment ID][doc:design.isos.runtime.deployment-id] in managed `run_id` fields to select the deployment and use record timestamps to locate events within it. For EOS pool deliveries, follow the [publication origin][doc:interfaces.server.eos.pool-origin] to identify the retained data.

## Producer and reader ownership

The [foundation library][doc:sdk.foundation] supplies shared record normalization, redaction, timestamp formatting and local write mechanisms. EI and EOS own their event policies. A common writer does not authorize a lifecycle event or turn a log line into readiness. Each core owns a human-readable operational `.log` file and a JSONL diagnostic companion. The readable file contains process milestones, changed runtime status, warnings and errors once per occurrence; detailed data/flow observations are JSONL-only. Explicit debug severity can enable readable debug status. Shared policy controls the severity floor, detail preset and per-stream sampling. Launching from a component directory must not create a nested data tree. IsOS reads the producer files directly when a client requests logs. Separate producer files preserve diagnosis when IsOS is unavailable. Manager tracing error fields are retained with their messages in sanitized JSONL diagnostics; readable operational records use reviewed summaries. Browser diagnostics use the same envelope and readable header. The browser retains a bounded local ring and sends bounded batches through IsOS to the deployment log writer; failed batches remain best-effort and are not replayed. UI records are never owner readiness or Stop evidence.

IsOS does not copy owner records into a second log store.

Robot observations, images and recordings use their own data interfaces and storage. Diagnostic logs retain bounded metadata and messages rather than raw robot or model payloads.

Built-in and package nodes emit developer diagnostics alongside owner-observed lifecycle, delivery and health transitions. Producers attribute records to the admitted node and run. The readable file includes the node pointer, and JSONL exposes it as `node_path` for exact filtering. IsOS workbench nodes record button and text delivery outcomes plus camera and model monitor availability. They omit operator text and runtime payloads.

## Session and run selection

IsOS selects one concrete diagnostic directory for a manager launch and passes it, the producer stem and resolved policy to EI/EOS and their workers. Default replacement writes `isos.*`, `ei.*`, and `eos-<instance>.*` directly under `data/log/`. With `logging.replace = false`, it creates `data/log/<UTC-launch-time>/` and atomically publishes a relative `data/log/latest` symlink. Writers use the concrete directory, never the symlink. The [configuration guide][doc:start.cli.configuration] explains override selection.

**Manager defaults.** IsOS reads `[logging]` from `isos.toml`. `level` sets the severity floor, `detail` selects the event detail preset, and `flow_interval_ms` controls standard per-stream sampling. The archive count and total byte budget govern archived launches. `max_bytes` and `backups` govern per-source rotation.

**Port throughput.** The structured `port_rate_sample` event includes the run, node, port, direction, count, elapsed window in seconds, measured Hz and stability. A measured idle window reports zero. Stability is the smaller of two consecutive rates divided by the larger, with 1 for two idle windows and null for the first window. The logging frequency approaches the reciprocal of `port_rate_max_seconds` from the reciprocal of `port_rate_initial_seconds`. The excess frequency halves every `port_rate_half_life_seconds`. Defaults are 1, 30 and 15 seconds. The settings accept whole seconds from 1 through 3600, with the maximum window at least as long as the initial one. These settings affect logging cadence. During an active Vision subscription, the camera monitor input rate measures frames sent by the WebSocket relay. IsOS and the owners write these events to separate `port-rate-*.jsonl` files. The Web UI reads these records through the [IsOS server API][doc:interfaces.server.isos]. Workbench keeps the most recent sample for each endpoint in memory.

```toml
[logging]
default_source = "all"
level = "info"
detail = "standard"
flow_interval_ms = 1000
port_rate_initial_seconds = 1
port_rate_max_seconds = 30
port_rate_half_life_seconds = 15
replace = true
keep_launches = 20
max_total_bytes = 1073741824
max_bytes = 8388608
backups = 5
```

| `[logging]` setting | Bounds and meaning |
| --- | --- |
| `level`, `detail`, `flow_interval_ms` | Severity/detail and per-stream interval follow the [shared policy][doc:sdk.foundation]. |
| `replace` | Boolean; flat replacement or timestamped launch folders. |
| `max_bytes`, `backups` | Per-file rotation trigger, 65536–100000000 bytes; 1–10 rotated files. |
| `keep_launches` | 1–1000 archived launches, including the current folder when archived. |
| `max_total_bytes` | 65536–1099511627776 bytes across managed archives; the active launch is never pruned. |
| `default_source` | CLI source selection, not a writer filter. |

The corresponding overrides are `ISOS_LOG_LEVEL`, `ISOS_LOG_DETAIL`, `ISOS_LOG_FLOW_INTERVAL_MS`, `ISOS_LOG_REPLACE`, `ISOS_LOG_MAX_BYTES`, `ISOS_LOG_BACKUPS`, `ISOS_LOG_KEEP_LAUNCHES`, `ISOS_LOG_MAX_TOTAL_BYTES` and `ISOS_LOG_DEFAULT_SOURCE`. IsOS passes concrete `ISOS_LOG_DIR` and producer stems to children. An explicitly injected absolute `ISOS_LOG_DIR` selects an existing caller-managed session and does not initiate replacement or another archive. Stored text has no color codes; `isos logs` colors severity on terminals, respecting `NO_COLOR`.

With replacement enabled, a new manager session clears the managed flat diagnostic logs after confirming there are no surviving writers. Before admitting a new deployment run, IsOS removes prior runtime records from the producer files and their backups while preserving this manager session’s initialization records. Workbench shows those records alongside the current run and keeps them visible as new runtime records arrive. After a reload or new connection, it reads the initialization records still present in the producer files. Previous run records are outside the current stream. With replacement disabled, each new run appends to the selected manager archive and keeps earlier runs subject to configured retention. Manager reattachment and uncertain Stop retain the current directory and history. A lifetime launch lock excludes competing managers. Read-only CLI/API requests never replace logs or create launch folders. Archive retention removes old recognized diagnostic-only launch folders by count and size; it never prunes the active launch or unrelated files. Per-file rotation also bounds an eight-hour active run. Standalone owner tools append to `data/log/` or their explicit log root; they do not clear another owner's logs or independently allocate a platform launch.

Owner memory, command journals, receipts and recordings keep their existing ownership. Manager selections, signing keys, and cursor state live under `data/isos/state/logging/<deployment>/`, outside the diagnostic tree. Bootstrap launcher records initially use the flat root and follow the first archived manager selection. A reused manager keeps its selected folder.

An idle workbench reads manager-session scope, including retained owner startup history. During a run, the current view includes manager initialization and records for the selected run. The current-run anchor is selected independently of detail filters, so a severity or node filter cannot hide the first readiness or failure record. Opaque cursors retain scope and filter identity; loss and rotation are surfaced rather than silently restarting from a different run.

## Availability and limits

Lifecycle commands are serialized. Status and monitor reads wait within the manager command budget to avoid misreporting startup as unavailability. A read-only client that closes during this wait does not become a manager fault; lifecycle-command disconnects remain diagnostic events. Clients keep at most one pending poll of each kind and suppress repeated identical connection messages until recovery.

Log history is diagnostic evidence, not authoritative health or Stop proof. The UI must distinguish collection failure, retention gaps, no matching event and pending startup. Secrets, raw media and unbounded payloads do not belong in records. Retention and all field definitions remain in the owning [API contract][doc:interfaces.server.isos]. Historical checks are in [verification records][doc:versions].

**Cursor recovery.** IsOS merges accepted manager and owner records by timestamp. Signed opaque continuations bind the filter, run, file identity and byte offsets; rotation or run changes resume from a safe boundary with a gap diagnostic. Readers reject symlinks, malformed or oversized records and mismatched source cores. Idle scope retains prior owner history but restricts manager records to its current session; deployment scope selects one exact run across all cores and retains manager initialization.

**Verification.** Reproduce layout, retention, reattachment and Stop checks with `cargo test -p isos-server runtime::logs -- --test-threads=1`, `cargo test -p isos-server --test log_layout_cli -- --test-threads=1`, and `ei/.venv/bin/python -m pytest tests/rust/isos/test_launcher_stop.py -q`. The real-process layout test starts idle owners without applying a graph or commanding hardware. Local evidence is retained in ignored `data/test/runtime-logging/` and `data/test/logging-cleanup/`; rotation and sampling are tested with bounded fixtures rather than an eight-hour hardware run.

**Log replacement verification.** Run `cargo test -p isos-server --bin isos runtime::logs -- --test-threads=1` and `cargo test -p isos-server --test log_layout_cli -- --test-threads=1`. Two isolated launches with the software demo passed for each replace setting. Both Runs reached readiness and both Stops were confirmed in each mode. The file and HTTP checks verified preserved initialization records, the expected retention of the first run, and direct reads without an owner log pool. An isolated MuJoCo Apply with missing local configuration returned HTTP 422 and recorded the package field path under the same request ID.

**Catalog failure checks.** `cargo test -p isos-server --bin isos node_options` passes 15 prerequisite and pin-selection tests; `cargo test -p isos-server --bin isos manager_log` passes the nested-error/redaction regression; `cargo test -p island-foundation --lib` passes 61 shared primitive tests. The manager unit suite passes 550 tests with three explicit environment-dependent skips. Commands and output for this repair are retained in ignored `data/test/demo-runtime-repair/`.

**Node diagnostics checks.** Run `cargo test -p isos-server --bin isos runtime::logs`, and `cargo test -p isos-server --test log_layout_cli -- --test-threads=1`. These passed for node attribution in both file formats, invalid-record isolation, owner auto-launch, log rotation, and continued delivery to a healthy external worker during peer failure and recovery. Evidence is retained in ignored `data/test/node-logging/`.

## Log verification fixtures

- [P06 shared JSONL event fixtures][doc:crates.isos.tests.fixtures.jsonl-events]
- [P07 current-run log cursor fixtures][doc:crates.isos.tests.fixtures.log-cursors]
- [EI P06 event fixtures][doc:ei.tests.fixtures.jsonl-events]
- [P06 EOS event design fixtures][doc:tests.fixtures.jsonl-events]
- [P07 IsosUI log cursor fixtures][doc:ui.tests.fixtures.log-cursors]

<!-- doc-links:start -->
[doc:crates.isos.tests.fixtures.jsonl-events]: <../../../../tests/rust/isos/fixtures/jsonl_events/README.md>
[doc:crates.isos.tests.fixtures.log-cursors]: <../../../../tests/rust/isos/fixtures/log_cursors/README.md>
[doc:design.isos]: <../isos.md>
[doc:design.isos.logger:zh]: <../../../../docs_cn/specs/core/isos/logs_cn.md>
[doc:design.isos.runtime.deployment-id]: <deployment.md#doc-design-isos-runtime-deployment-id>
[doc:ei.tests.fixtures.jsonl-events]: <../../../../tests/ei/fixtures/jsonl_events/README.md>
[doc:interfaces.server.eos.pool-origin]: <../../../api/server/eos.md#doc-interfaces-server-eos-pool-origin>
[doc:interfaces.server.isos]: <../../../api/server/isos.md>
[doc:sdk.foundation]: <../../../api/node/foundation.md>
[doc:start.cli.configuration]: <../../../start/configuration.md>
[doc:tests.fixtures.jsonl-events]: <../../../../tests/fixtures/jsonl_events/README.md>
[doc:ui.tests.fixtures.log-cursors]: <../../../../tests/ui/fixtures/log_cursors/README.md>
[doc:versions]: <../../../changelog.md>
<!-- doc-links:end -->
