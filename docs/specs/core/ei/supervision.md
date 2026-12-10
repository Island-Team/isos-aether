# EI Agent runtime supervision and recovery

EI Agent starts only through the IsOS saved graph, Check, Apply and Run. The EI System owner is the sole composition root for node instances, connections, run identity and direct children. The old `core.launch`, standalone northbound Agent pipeline and process-local StageRuntime have been removed; `ei --mode live` cannot start a parallel Agent.

## Current execution chain

Robot Context aggregates admitted observations and retains goals and bounded task turns. Model nodes produce decisions, Robot Bridge submits through EOS Dispatcher, and matching receipts return to the task controller. Effect verification, when enabled, waits for qualified new observations. Each node interface owns its ports, settings and Stop.

Cognition owns models and context, Mission supplies records and reusable domain algorithms, Bridge owns external exchange, and System composes and supervises them. Robot Context currently still composes goal queuing, planning turns and effect verification. Retained Mission queue, planner, memory and operation services are reusable libraries; the owner does not automatically start the old decision loop or memory background tasks. The unavailable Mission planner node is never an implicit fallback executor.

## Run, admission and Stop

The applied graph is read-only to EI. The owner creates nodes and connections from verified declarations, binds run/revision, starts nodes and supervises direct children. `ei --managed --health-only` is only the owner's liveness child; it creates no model, Mission or device connection. Standalone launch and ordinary managed launch without the owner reject.

Owner inputs, cross-owner data and debugging check current run identity and lifecycle. Nodes publish and receive typed values through the SDK; actuator commands still pass EOS Dispatcher. Stop closes admission and terminates nodes and direct children. Task cancellation, command outcomes and physical Stop retain distinct evidence. Confirmation comes from the matching run's owner Stop receipt.

## Task failures and recovery

Robot Context currently retains planning, execution, verification, completion, failure and cancellation states. Model-budget preparation errors do not permanently close task admission; other failures can still set `task_blocked`. Removing the old orchestration does not change that policy or add automatic replay of uncertain commands. Complete delivery-certainty classification, recovery scope and task-state transitions still require node and shared-contract work.

## Clocks, diagnostics and storage

Use foundation time and diagnostics through EI injection and event policy. Measure local durations in one clock domain and retain original source clocks. `owner_logs.py`, `owner_bridge.py` and `owner_transport.py` own logging and data sessions. Resolve node configuration before construction. Old pipeline settings in `ei.toml` no longer launch background Agents; saved graph node settings control task behavior.

## Verification

From repository root run `ei/.venv/bin/python -m pytest -c ei/pyproject.toml ei/tests/ei/test_launch_routing.py ei/tests/ei/test_owner_transport.py ei/tests/ei/test_owner_bridge.py ei/tests/ei/test_robot_tasks.py ei/tests/ei/test_robot_commands.py`. These exercise retired-entry rejection, owner data admission, node tasks and Stop. Local tests do not establish a MuJoCo field replay or release qualification.

**Integration verification.** Run `ei/.venv/bin/python scripts/check.py --scope ei --output data/test/ei-graph-pr650/ei-checks` from the repository root. On 2026-12-10 this passed formatting, Ruff, Pyright, all nine import contracts and 1,577 tests, with six skipped. `cargo test -p isos-foundation --locked` passed 62 tests and `cargo clippy -p isos-foundation --all-targets --locked` passed. Evidence is in the ignored `data/test/ei-graph-pr650/` directory.

**Local deployment replay.** The software demo passed Check, Apply, Run and Stop in a fresh IsOS home. In a second home, a graph created with `isos graph new demo --template mock` passed Check and Apply. On its Run, `isos demo activate mock-probe` and `isos demo result mock-probe` verified the button route through EI and EOS Dispatcher. Both owners confirmed Stop for that run, and the manager rejected another activation after Stop.

<a id="ei-runtime-design"></a><a id="architecture"></a><a id="owned-modules"></a><a id="data-flow"></a><a id="conditions"></a><a id="related-documentation"></a><a id="doc-design-ei-runtime-runtime-local-clock-foundation"></a><a id="doc-design-ei-runtime-runtime-event-mapping-and-durable-recovery"></a><a id="mapping-and-ordering"></a><a id="durable-operation-recovery"></a><a id="supervisor"></a><a id="registration-and-state"></a><a id="start-and-readiness"></a><a id="failure-and-restart-process"></a><a id="stop-and-edge-conditions"></a>

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/core/ei</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [External discovery and observation admission](bridge.md)
  - [Context and prompt assembly](context.md)
  - [Decision: from Mission meaning to primitive execution](decision.md)
  - [Model clients and inference lifecycle](inference.md)
  - [EI library interfaces](library.md)
  - [Memory and recall](memory.md)
  - [Mission scheduling and lifecycle](mission-queue.md)
  - [Python node discovery and local routing](node-host.md)
  - [EI node authoring and discovery](node-sdk.md)
  - [EI worker and hosting interfaces](worker.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->

<!-- doc-links:end -->
