# EOS built-in hardware

<a id="hardware_mock"></a><a id="hardware_mock--hardwaremock-group"></a><a id="hardwaremock-group"></a><a id="doc-nodes-eos-hardware-hardwaremock-group"></a>

## hardware/mock group

<a id="hardware_mock--arm"></a><a id="arm"></a><a id="hardware_mock--eos-mock-arm-hardware-boundary"></a><a id="eos-mock-arm-hardware-boundary"></a><a id="doc-nodes-eos-hardware-eos-mock-arm-hardware-boundary"></a>

### EOS mock arm hardware boundary

`eos.hardware.mock.arm@v0.2` is a six-joint Manipulator/Adapter. Its control port uses the same contract as the standard manipulator:

| Direction | Port | Exact type | Behavior |
| --- | --- | --- | --- |
| Input | `command` | `joint_position_command@v0.2` | Accepts absolute named joint targets through Dispatcher admission |
| Output | `observation` | `arm_monitor_state@v0.2` | Publishes run-scoped arm observations independently of control |

See the [standard joint-position command][doc:types.hardware.jointpositioncommandv02] for fields, units, validation, and a complete example. The input uses the standard `isos/joint_position_command@v0.2/1.0` port contract and command data class. The former `delta` input and mock-specific delta control payload are rejected.

The mock assigns absolute positions instantaneously; it models neither velocity nor trajectories. It does not advertise or accept `max_joint_speed_rad_s` and has no velocity control port. A manipulator requiring speed enforcement must use an adapter that implements that capability.

The `mock-arm` adapter declares six ordered joints, `joint_positions` capability, health timing, and movement limits. It starts at zero for each run; setting a target does not accumulate it. Dispatcher validates the active run and admission; the worker checks the admission token, joint names and count, finite values, health, and position limits again at its write boundary. Repeated command IDs do not execute twice; changed payloads under the same ID reject. An uncertain release is not retried automatically.

The demo skill may compute a small increment internally from current state, but it converts that result to a standard absolute target before the control port. Direct standard commands do not require a button activation first. Stop closes admission before stopping the part and worker. Sampling retains its existing observation contract; see the [status pool](hardware.md) and [EOS control API][doc:interfaces.server.eos.eos-demo-arm-activation].

<a id="hardware_mock--arm-observer"></a><a id="arm-observer"></a><a id="hardware_mock--eoshardwaremockarmobserverv02"></a><a id="eoshardwaremockarm_observerv02"></a>

### eos.hardware.mock.arm_observer@v0.2

<a id="hardware_mock--node-behavior"></a><a id="node-behavior"></a>
**Node behavior:** Reads the sole mock-arm sampler independently.

**Input:** No graph input.

**Output:** `observation`: `arm_monitor_state@v0.2`, in process.

<a id="hardware_mock--owner-and-lifecycle"></a><a id="owner-and-lifecycle"></a>
**Owner and lifecycle:** The observation source follows the active run; it cannot admit or move an actuator.

See [arm-monitor][doc:interfaces.server.eos.eos-mock-arm-observation].

<a id="sampling-settings-and-health"></a>

### Sampling, settings and health

The optional Advanced node settings default to:

```json
{
  "sample_interval_ms": 10,
  "freshness_timeout_ms": 50
}
```

`sample_interval_ms` accepts 1–1000 ms (10 ms is 100 Hz); `freshness_timeout_ms` accepts 2–5000 ms and must be at least twice the sampling interval. The mock samples and validates its six joints at that interval. Its initial sample is six zeros; each admitted movement samples immediately after updating the joints. A sample older than the configured freshness timeout is `stale`; a nonfinite or out-of-bounds joint sample is `degraded`. Both block movement until a fresh valid sample restores `ready`. Stop closes movement admission and reports `stopped`. Only a `ready` observation includes positions.

<a id="carrier-and-default-configuration"></a>
**Carrier and default configuration:** The arm command and observation ports use `in_process` and registered JSON payloads. `command` is command-class data; `observation` is observation-class data. The observer declares no settings or independent sampling frequency: it reads the arm sampler. Unknown settings reject. The configured position limit is capped at 3.14 rad; the instant-position mock advertises no speed or trajectory guarantee. Observation schema and non-ready omission rules are in [arm monitor state][doc:types.hardware.armmonitorstatev02].

<a id="hardware_status"></a><a id="hardware-status-pool"></a><a id="doc-nodes-eos-hardware-hardware-status-pool"></a>

## Hardware status pool

<a id="eoshardwarestatuspoolv02"></a>

### `eos.hardware.status.pool@v0.2`

The built-in status pool reader lives at `eos/hardware/status/<id>` and belongs to one EOS instance, robot, and active run. It has no graph input. Its `observation` output is `arm_monitor_state@v0.2`, in process, with the standard observation contract. The output describes the value returned by a direct status read; a graph edge is not required. This first built-in reader supports the mock arm observation. Other hardware observation types require their own exact registered output contract; the reader does not erase type, frame, or device identity.

| Setting | Requirement | Meaning |
| --- | --- | --- |
| `source_node` | Required string | Exact producing hardware node path in the same EOS instance. |
| `source_port` | Required string | Declared observation output on that node. |
| `max_age_ms` | Optional integer, 1–5000; default 50 | Maximum age of a snapshot accepted as fresh. |

EOS samples the declared hardware producer independently of readers and keeps only the latest validated observation for each exact run, node, port, and type. A read returns that immutable snapshot with its source identity and freshness, or an explicit unavailable or stale result. It never presents an older run, an undeclared port, or a stale value as fresh. Multiple readers do not trigger additional hardware samples, block sampling, or compete for the snapshot. Start clears old run state. Stop fences publication and reads for the ended run.

The status pool is read only and grants no actuator capability. Dispatcher admission and Stop use their authoritative checks. A custom graph may still route observations through processing nodes; hardware status does not depend on that route. The current [arm monitor API][doc:interfaces.server.eos.eos-mock-arm-observation] defines the read envelope and rejection behavior.

<a id="timing"></a>
**Timing:** Reads are on demand; this node has no periodic sampler or default output rate. The configured producer controls publication frequency. `max_age_ms` limits accepted age independently of that frequency, and no read advances the source sequence.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [EOS built-in nodes][doc:nodes.eos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: node/eos</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Documents in this folder:
  - [EOS built-in nodes](README.md)
  - [EOS Dispatcher nodes](dispatcher.md)
  - [EOS inference nodes](inference.md)
  - [EOS interface nodes](interface.md)
  - [EOS resource nodes](pool.md)
  - [EOS demo skill](skill.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../../api/server/eos.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:interfaces.server.eos.eos-mock-arm-observation]: <../../api/server/eos.md#doc-interfaces-server-eos-eos-mock-arm-observation>
[doc:nodes.eos]: <README.md>
[doc:project]: <../../../README.md>
[doc:types.hardware.armmonitorstatev02]: <../../api/type/hardware.md#doc-types-hardware-armmonitorstatev02>
[doc:types.hardware.jointpositioncommandv02]: <../../api/type/hardware.md#doc-types-hardware-jointpositioncommandv02>
<!-- doc-links:end -->
