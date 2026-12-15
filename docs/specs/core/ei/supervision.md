# EI Agent runtime supervision and recovery

[中文][doc:design.ei.runtime.runtime:zh] | [Context, inference and mission execution][doc:design.ei] > EI Agent runtime supervision and recovery

The IsOS manager starts EI Agent from a saved graph after Check and Apply. During Run, the EI System owner alone composes node instances, connections, run identity, and direct children. The retired `core.launch`, standalone northbound Agent pipeline, and process-local StageRuntime are gone. `ei --mode live` cannot start a parallel Agent.

## Current execution chain

In the [MuJoCo graph][doc:design.isos.robot], the EI owner starts Context, Mission, Plan, Execute, System Transfer and Memory according to the applied graph. Current records reach Memory directly. Workbench shows each cross-plane connection as a pair of compact single-port passage pins. Environment reads its queued feedback and the EOS pools to build later model turns.

The owner binds Run-local state through the authored graph. Each node owns its ports, settings and Stop behavior. The Mission queue, planner and memory libraries run only through their configured consumers.

## Run, admission and Stop

The applied graph is read-only to EI. The owner creates nodes and connections from verified declarations, binds run/revision, starts nodes and supervises direct children. `ei --managed --health-only` is only the owner's liveness child; it creates no model, Mission or device connection. Standalone launch and ordinary managed launch without the owner reject.

Owner inputs, cross-owner data and debugging check current run identity and lifecycle. Nodes publish and receive typed values through the SDK; actuator commands still pass EOS Dispatcher. Stop closes admission and terminates nodes and direct children. Task cancellation, command outcomes and physical Stop retain distinct evidence. Confirmation comes from the matching run's owner Stop receipt.

## Task failures and recovery

A failed model request or Python cell produces no executable edits. [Execute][doc:nodes.ei.bridge.command] matches the selected step to the applied profile, checks live evidence and reads the matching Dispatcher result. Memory records errors for the next turn. An uncertain release blocks further Execute submissions until deployment Stop. Mission can continue processing context.

## Clocks, diagnostics and storage

Use foundation time and diagnostics through EI injection and event policy. Measure local durations in one clock domain and retain original source clocks. `owner_logs.py`, `owner_bridge.py` and `owner_transport.py` own logging and data sessions. Resolve node configuration before construction. Old pipeline settings in `ei.toml` no longer launch background Agents; saved graph node settings control task behavior.

## Verification

From repository root run `ei/.venv/bin/python -m pytest tests/ei/ei/test_launch_routing.py tests/ei/ei/test_owner_transport.py tests/ei/ei/test_owner_bridge.py tests/ei/ei/test_mission_cutover.py`. These exercise retired-entry rejection, owner data admission, node tasks and Stop. Local tests do not establish a MuJoCo field replay or release qualification.

**Integration verification.** Run `ei/.venv/bin/python scripts/check.py --scope ei --output data/test/ei-graph-pr650/ei-checks` from the repository root. On 2026-12-10 this passed formatting, Ruff, Pyright, all nine import contracts and 1,577 tests, with six skipped. `cargo test -p island-foundation --locked` passed 62 tests and `cargo clippy -p island-foundation --all-targets --locked` passed. Evidence is in the ignored `data/test/ei-graph-pr650/` directory.

**Local deployment replay.** The software demo passed Check, Apply, Run and Stop in a fresh IsOS home. In a second home, a graph created with `isos graph new demo --template mock` passed Check and Apply. On its Run, `isos demo activate mock-probe` and `isos demo result mock-probe` verified the button route through EI and EOS Dispatcher. Both owners confirmed Stop for that run, and the manager rejected another activation after Stop.

<a id="ei-runtime-design"></a><a id="architecture"></a><a id="owned-modules"></a><a id="data-flow"></a><a id="conditions"></a><a id="related-documentation"></a><a id="doc-design-ei-runtime-runtime-local-clock-foundation"></a><a id="doc-design-ei-runtime-runtime-event-mapping-and-durable-recovery"></a><a id="mapping-and-ordering"></a><a id="durable-operation-recovery"></a><a id="supervisor"></a><a id="registration-and-state"></a><a id="start-and-readiness"></a><a id="failure-and-restart-process"></a><a id="stop-and-edge-conditions"></a>

<!-- doc-links:start -->
[doc:design.ei]: <../ei.md>
[doc:design.ei.runtime.runtime:zh]: <../../../../docs_cn/specs/core/ei/supervision_cn.md>
[doc:design.isos.robot]: <../isos/robot.md>
[doc:nodes.ei.bridge.command]: <../../node/ei/mission/command.md>
<!-- doc-links:end -->
