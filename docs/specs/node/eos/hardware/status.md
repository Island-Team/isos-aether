# Hardware status

[中文][doc:node.eos-hardware.status:zh] | [Control and observe the mock arm][doc:nodes.eos.hardware] | [pool](../../../../../crates/eos-builtin-nodes/hardware/status/pool.rs)

The built-in `eos.hardware.status.pool@v0.2` reads retained mock-arm observations on demand from the same EOS instance and active run.

<a id="hardware_status"></a><a id="hardware-status-pool"></a><a id="doc-nodes-eos-hardware-hardware-status-pool"></a><a id="eoshardwarestatuspoolv02"></a>

## Ports

The node has no graph input. A direct read returns the result through the in-process event contract `eos/arm-monitor-local/1`. Reads require neither a return edge nor a hardware sample.

**`observation`**, output, no graph connection required, `arm_monitor_state@v0.2`\
Returns the latest validated immutable snapshot, preserving source identity and freshness.

## Types

The examples use illustrative protobuf text notation. Each registered datatype defines its JSON v1 encoding. The explicit `null` represents a required nullable JSON field.

**`observation`**, EOS hardware type. [Arm monitor state][doc:types.hardware.armmonitorstatev02]

```textproto
run_id: "run_1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
source_node: "eos/hardware/mock/arm_observer"
sequence: 1
sampled_at_monotonic_ns: 1000000000
joint_names: ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"]
joint_positions_rad: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
state: "ready"
reason_code: null
```

<a id="timing"></a>

## Limits and safety

The pool is read-only. Start clears old run state. Stop fences publication and reads for the ended run.

**`observation`**. Reads return a sample matching the exact node, port and type for the active run, or report unavailable or stale. The producer controls sampling cadence. Readers share the snapshot and leave its source sequence unchanged.

| Setting | Requirement |
| --- | --- |
| `source_node` | Required. Exact hardware producer path in the same EOS instance. |
| `source_port` | Required. Declared observation output of that producer. |
| `max_age_ms` | Optional integer, 1–5000 ms, default 50 ms. |

## Links and verification

Verify the read envelope and rejection behavior against the server contract. [Arm monitor API][doc:interfaces.server.eos.eos-mock-arm-observation]

<!-- doc-links:start -->
[doc:interfaces.server.eos.eos-mock-arm-observation]: <../../../../api/server/eos.md#doc-interfaces-server-eos-eos-mock-arm-observation>
[doc:node.eos-hardware.status:zh]: <../../../../../docs_cn/specs/node/eos/hardware/status_cn.md>
[doc:nodes.eos.hardware]: <../hardware.md>
[doc:types.hardware.armmonitorstatev02]: <../../../../api/type/hardware/manipulator.md#doc-types-hardware-armmonitorstatev02>
<!-- doc-links:end -->
