# Hardware status nodes

<a id="hardware_status"></a><a id="hardware-status-pool"></a><a id="doc-nodes-eos-hardware-hardware-status-pool"></a><a id="eoshardwarestatuspoolv02"></a>

## `eos.hardware.status.pool@v0.2`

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
**Read before this:** [Project README][doc:project] → [Control and observe the mock arm][doc:nodes.eos.hardware]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/node/eos/hardware</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Mock hardware nodes](mock.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:interfaces.server.eos.eos-mock-arm-observation]: <../../../../api/server/eos.md#doc-interfaces-server-eos-eos-mock-arm-observation>
[doc:nodes.eos.hardware]: <../hardware.md>
[doc:project]: <../../../../../README.md>
<!-- doc-links:end -->
