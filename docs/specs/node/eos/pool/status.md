# Status

[中文][doc:node.eos-pool.status-group:zh] | [EOS pools][doc:nodes.eos.pool] | [`export`](../../../../../crates/eos-builtin-nodes/pool/status/export.rs), [`joint_export`](../../../../../crates/eos-builtin-nodes/pool/status/joint_export.rs), [`status_snapshot`](../../../../../crates/eos-builtin-nodes/pool/status/status_snapshot.rs)

`eos.pool.status.export@v0.2` and `eos.pool.status.joint_export@v0.2` run in the built-in EOS pool host and export arm and joint observations from matching pools for read-only use. `eos.pool.status.status_snapshot@v0.2` exports combined robot status over Unix sockets.

## Ports

The nodes read admitted resources in the same EOS instance. The `data` ports deliver in-process events. The `snapshot` port delivers Unix-socket events. Source nodes own capture cadence. The host preserves run identity, source identity and producer epoch.

**`data`** on `export`, output, optional connection, `arm_monitor_state@v0.2`\
Publishes an immutable pool sample of the declared type.

**`data`** on `joint_export`, output, optional connection, `joint_state@v0.2`\
Publishes an immutable pool sample of the declared type.

**`snapshot`**, output, optional connection, `robot_snapshot@v0.1`\
Combines the latest observations from 1–16 named status pools. Connect the same output to EI Observations and Execute on `snapshot`. Observations forwards context to Environment and Execute checks the same source for fresh evidence.

## Types

The registered EOS datatypes define JSON encoding. The examples illustrate fields in protobuf text notation, with JSON-style arrays and nulls.

**`data`** on `export`, EOS `arm_monitor_state@v0.2`. [Arm monitor payload contract][doc:types.hardware.armmonitorstatev02]

```textproto
run_id: "run_1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
source_node: "eos/hardware/mock/arm_observer"
sequence: 1
sampled_at_monotonic_ns: 1000000000
joint_names: ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"]
joint_positions_rad: [0, 0, 0, 0, 0, 0]
state: "ready"
reason_code: null
```

**`data`** on `joint_export`, EOS `joint_state@v0.2`. [Joint state payload contract][doc:types.hardware.jointstatev02]

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 7
  frame_id: "arm_base"
}
joint_names: ["shoulder", "elbow"]
position_rad: [0.1, -0.2]
velocity_rad_s: [0, 0]
```

**`snapshot`**, [`robot_snapshot@v0.1`](../../../../../contract/foundation/schemas/node/robot_snapshot.v0.1.schema.json). This diagnostics-only example uses `min_members: 0`. Resource names become stable member IDs. Available members preserve their full typed payload, source clock, cursor, source identity and host receive age.

```textproto
snapshot_id: "snapshot-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
robot_id: "robot-1"
members: []
diagnostics: [{ id: "posture" reason: "observation_unavailable" }]
capabilities {}
```

## Limits and safety

Confirmed Stop cancels waits, seals publication and rejects late results. Apply rejects missing resources, mismatched types and insufficient budgets.

**`data`** on both exporters. Stale, invalid, cancelled, timed-out or source-changed reads produce no output. Cross-core delivery requires separate route admission.

**`snapshot`**. The first admitted result is cached and published when its resources are ready. New evidence, availability or diagnostics produce a new snapshot. Slow readers can miss intermediate states. The full JSON budget is 32,768 bytes and oversize snapshots return `pool_snapshot_size_exceeded`. Resources use latest selection and copy access, with a status pool sample bound of at most 32,768 bytes. Reserve at least 262,144 copy bytes per binding. Diagnostics describe unavailable or stale members, and warm-up and member settings determine whether a partial export is allowed. Media stays in a separate pool. A pool can ingest directly from a hardware output or through `pool.ingest.writer`.

The in-process exporters have no editable settings. The pool read contract owns sample selection and any configured export rate cap.

### Snapshot settings

**Settings.** `capabilities` and `warmup` default to empty objects. `capability_bindings` is optional.

`settings.capabilities` is a bounded object describing the admitted robot controls, physical units, frames, positive directions and their dispatcher bindings. It is descriptive context; command admission remains in EOS Dispatcher. Populate it from the selected verified hardware/controller contract. Never infer a direction from a field name. `settings.min_members` is a nonnegative integer, default 1, at most the resource count. Missing, unavailable or stale members are omitted with a per-member diagnostic, preserving available members. Zero permits a diagnostics-only snapshot. Each member retains its complete typed source payload and source clock, cursor, source identity and measured receive age; receive age is not measurement age.

**Generated capability bindings:** Instead of authoring `settings.capabilities`, set `settings.capability_bindings` to a map of logical control IDs (1–128 UTF-8 bytes, at most 32 entries). Omission retains the existing capability object. Each map value has required `dispatcher` and `part_port` strings selecting an existing same-owner Dispatcher part, plus optional `prerequisites` (default empty, distinct admitted resource names). Unknown keys reject. Do not supply `node`, `schema`, endpoints or permissions: EOS resolves the exact target and registered [Proto command descriptor][doc:sdk.eos.hardware.protobuf-commands]. A nonempty authored `capabilities` object cannot be combined with these bindings. The resolved capability description has a 16384-byte limit, within the complete snapshot limit.

```json
{
  "capability_bindings": {
    "posture": {
      "dispatcher": "eos/dispatcher/parts/control",
      "part_port": "body",
      "prerequisites": ["posture"]
    }
  }
}
```

The generated view has `format:"protobuf_capabilities/1"`, fixed `controls` and live `availability`. Every availability row has `control_id`, `state` (`eligible` or `unavailable`), `reason_code` (null or `observation_unavailable`) and `missing_members`. Eligibility means the selected prerequisite observations were admitted by the pool; it does not grant Dispatcher admission or claim a confirmed Stop. A missing or stale prerequisite keeps the control description visible with an unavailable reason. Availability participates in snapshot identity; descriptor and binding identities remain fixed until Apply.

`settings.warmup` optionally selects `required_members` (an array of admitted resource IDs, with repeated IDs treated as one member) and `timeout_ms` (nonnegative integer, default 0). Before that deadline, missing required members suppress the partial snapshot with `pool_snapshot_warming_up`; the owner never blocks its control lane waiting for a sensor. After the deadline it exports available members subject to `min_members`. Resource `max_age_ms` selects freshness independently. The fast profile uses zero warm-up and latest cached reads; a synchronized application should require its relevant members during warm-up and validate their source clocks and step identities. A snapshot is a bounded latest-value vector, not proof of an atomic simulator step.

## Robot Profile

`eos.pool.status.robot_profile@v0.2` has no settings, inputs or live pool bindings. `robot.profile_node` selects the single required instance in an opted-in graph. The read-only `profile_raw` and `profile_markdown` outputs expose the verified Apply artifact over run-fenced latest-output inspection. Confirmed Stop closes those reads. See the [hardware profile guide][doc:design.isos.robot-profile] for graph placement, control declarations and inspection commands.

## Links and verification

Compare the declared output type with the pool contract for admission, selection, budgets and cross-core delivery. [Pool SDK][doc:sdk.eos.pools]

**Inspection.** An owner-private `POST /v1/observe` with the admitted interface node returns its `outputs[].output.payload`; `latest_output` can read an already published `snapshot`. Both require the active run/revision and preserve existing owner admission. Warm-up reads never cause hardware capture.

<!-- doc-links:start -->
[doc:design.isos.robot-profile]: <../../../core/isos/robot-profile.md>
[doc:node.eos-pool.status-group:zh]: <../../../../../docs_cn/specs/node/eos/pool/status_cn.md>
[doc:nodes.eos.pool]: <../pool.md>
[doc:sdk.eos.hardware.protobuf-commands]: <../../../core/eos/adapters.md#doc-sdk-eos-hardware-protobuf-commands>
[doc:sdk.eos.pools]: <../../../core/eos/pool-sdk.md>
[doc:types.hardware.armmonitorstatev02]: <../../../../api/type/hardware/manipulator.md#doc-types-hardware-armmonitorstatev02>
[doc:types.hardware.jointstatev02]: <../../../../api/type/hardware/manipulator.md#doc-types-hardware-jointstatev02>
<!-- doc-links:end -->
