<a id="isos-operator-input"></a>

# Submit operator activations and text goals

Use the button to publish a single activation, or the text source to submit an operator goal. Both deliver events for a specific run and graph revision.

<a id="isos-ui-button-group"></a>

## IsOS UI button group

`isos.ui.button.trigger@v0.2` is an IsOS-owned input node at `isos/ui/button/<id>`. Its `activation` output carries `button_activation@v0.2` as an event. An authored edge must lead through the declared EI activation path and EOS dispatcher route before movement can be admitted.

<a id="button"></a><a id="button--button-group-interface"></a><a id="button-group-interface"></a><a id="doc-nodes-isos-ui-input-button-group-interface"></a>

### Button group interface

<a id="ports-timing-and-defaults"></a>
**Ports, timing and defaults:**

| Direction / port | Data type | Carrier / delivery | Cardinality | Timing / default |
| --- | --- | --- | --- | --- |
| Output `activation` | `button_activation@v0.2` | `unix_socket` / `event` | `one`, optional | Event-driven by a click; no declared `frequency_hz` or timer. |

There are no input ports or node settings; the default settings object is empty. The registered protocol is `isos/button-activation/1`, with data class `event`. The workbench lifecycle is internal (`isos.ui.node.v1`, adapter `isos-workbench`); this declaration does not imply a loaded native `.so`. [Node source](../../../../../crates/isos-node/ui/button/trigger.rs) owns the declaration. HTTP submission and result messages are in the [server contract][doc:interfaces.server.isos].

<a id="button_activationv02-payload-schema"></a>

#### `button_activation@v0.2` payload schema

Use a fresh event ID for each distinct click. [Activation event fields and example][doc:types.button-activation]

This is the UI→EI graph port. Its private delivery is the run-fenced IsOS-to-EI Unix socket event. The separate UI→EOS operator control uses the typed primitive request to the EOS loopback bridge and EOS Dispatcher admission. That request is a control endpoint associated with a selected primitive binding, not an executable graph edge or an alternative output of this button.

IsOS accepts an activation only for the active run and exact saved revision. A duplicate event ID returns its recorded status without repeating movement. The client reads the eventual result separately using the same event ID. Invalid paths, stale identities, and missing routes fail before owner delivery. The [server API][doc:interfaces.server.isos] owns exact requests, responses and error codes.

## Detailed references

- [Text input node][doc:node.isos-ui.text]

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [IsOS UI nodes][doc:node.isos-ui]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/node/isos/ui</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Camera control node](control.md)
  - [Model monitor node](model.md)
  - [Monitor cameras and model results in IsOS](monitor.md)
  - [Text input node](text.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:interfaces.server.isos]: <../../../../api/server/isos.md>
[doc:node.isos-ui]: <../ui.md>
[doc:node.isos-ui.text]: <text.md>
[doc:project]: <../../../../../README.md>
[doc:types.button-activation]: <../../../../api/type/catalog.md#doc-types-button-activation>
<!-- doc-links:end -->
