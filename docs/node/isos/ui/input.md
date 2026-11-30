# IsOS operator input

<a id="isos-ui-button-group"></a>

## IsOS UI button group

`isos.ui.button.trigger@v0.2` is an IsOS-owned input node at `isos/ui/button/<id>`. Its `activation` output carries `button_activation@v0.2` as an event. The payload has a fresh `event_id` and `kind:"activate"`; it contains no movement target. The node has no settings. An authored edge must lead through the declared EI activation path and EOS dispatcher route before movement can be admitted.

This is the UI→EI graph port. Its private delivery is the run-fenced IsOS-to-EI Unix socket event. The separate UI→EOS operator control uses the typed primitive request to the EOS loopback bridge and EOS Dispatcher admission. That request is a control endpoint associated with a selected primitive binding, not an executable graph edge or an alternative output of this button.

IsOS accepts an activation only for the active run and exact saved revision. A duplicate event ID returns its recorded status without repeating movement. The client reads the eventual result separately using the same event ID. Invalid paths, stale identities, and missing routes fail before owner delivery. The [server API][doc:interfaces.server.isos] owns exact requests, responses and error codes.

<a id="button"></a><a id="button--button-group-interface"></a><a id="button-group-interface"></a><a id="doc-nodes-isos-ui-input-button-group-interface"></a>

### Button group interface

<a id="button_activationv02-payload-schema"></a>

#### `button_activation@v0.2` payload schema

The registered JSON v1 payload has a 1024-byte limit. Its executable definition is [`builtin_data_schema`](../../../../eos/core/profile/src/registry.rs). The required fields are listed below.

| Field | Type / unit | Purpose and validation | Absence/default |
| --- | --- | --- | --- |
| `event_id` | string / — | Correlates one activation; 1–64 ASCII letters, digits, `_`, `.`, or `-`. Use a fresh ID for a distinct click. | Required; no default. |
| `kind` | literal `activate` / — | Identifies this event as activation, with no movement target. | Required; no default. |

One valid output payload is:

```json
{
  "event_id": "click-1",
  "kind": "activate"
}
```

<a id="ports-timing-and-defaults"></a>
**Ports, timing and defaults:**

| Direction / port | Data type | Carrier / delivery | Cardinality | Timing / default |
| --- | --- | --- | --- | --- |
| Output `activation` | `button_activation@v0.2` | `unix_socket` / `event` | `one`, optional | Event-driven by a click; no declared `frequency_hz` or timer. |

There are no input ports or node settings; the default settings object is empty. The registered protocol is `isos/button-activation/1`, with data class `event`. The workbench lifecycle is internal (`isos.ui.node.v1`, adapter `isos-workbench`); this declaration does not imply a loaded native `.so`. [Node source](../../../../crates/isos-node/ui/button/trigger.rs) owns the declaration. HTTP submission and result messages are in the [server contract][doc:interfaces.server.isos].

<a id="isos-ui-text-input"></a>

## IsOS UI text input

`isos.ui.text.input@v0.2` is an IsOS-owned operator text source at `isos/ui/text/<id>`. It has no inputs or settings. Its single optional `text` output uses `text_message@v0.1`, JSON over `unix_socket`, event delivery, cardinality one, protocol `shared/text_message/0.1`. The canonical [payload schema](../../../../contract/schemas/node/text_message.v0.1.schema.json) owns fields and bounds. The text must contain a non-whitespace character and at most 16384 Unicode code points; its complete encoded payload must fit 65536 bytes.

The demo connects `text` to `ei.cognition.context.robot@v0.2.goal`; the legacy robot node remains compatible. Text ports share the context/inference text contract rather than a role-specific type. A typed goal changes retained intent. It does not start a robot session. The graph card and Vision command dock offer **Send goal**, **Start**, and **Stop control** separately. Editing a draft emits nothing. The dock isolates text keyboard events from graph and camera shortcuts. Deployment Stop remains available in the Vision toolbar, including Fill window and browser fullscreen.

IsOS assigns source identity, UTC source time and sequence at first accepted submission, and persists the exact payload before forwarding to EI. A retry with the same message ID and text reuses that attribution; different text under that ID fails. Ordering is scoped to deployment/run/revision/source. Each source accepts at most 256 distinct messages per run, with no eviction that could turn an old retry into a new goal. Run replacement creates a new scope. EI owns goal lifetime and session behavior; observation freshness limits do not expire a retained operator goal.

There is no periodic publication. An inactive or stale run rejects submission. Stop fences delivery through the active run; stopping the text source does not itself establish physical robot Stop. Use the deployment Stop outcome for that proof.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [IsOS built-in nodes][doc:nodes.isos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: node/isos/ui</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Documents in this folder:
  - [IsOS monitors and camera control](monitor.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:interfaces.server.isos]: <../../../api/server/isos.md>
[doc:nodes.isos]: <../README.md>
[doc:project]: <../../../../README.md>
<!-- doc-links:end -->
