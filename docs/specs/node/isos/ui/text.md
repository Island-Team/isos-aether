# Text input node

<a id="isos-ui-text-input"></a>

`isos.ui.text.input@v0.2` is an IsOS-owned operator text source at `isos/ui/text/<id>`. It has no inputs or settings. Its single optional `text` output uses `text_message@v0.1`, JSON over `unix_socket`, event delivery, cardinality one, protocol `shared/text_message/0.1`. The canonical [payload schema](../../../../../contract/schemas/node/text_message.v0.1.schema.json) owns fields and bounds. The text must contain a non-whitespace character and at most 16384 Unicode code points; its complete encoded payload must fit 65536 bytes.

The demo connects `text` to `ei.cognition.context.robot@v0.2.goal`; the legacy robot node remains compatible. Text ports share the context/inference text contract rather than a role-specific type. A typed goal changes retained intent. It does not start a robot session. The graph card and Vision command dock offer **Send goal**, **Start**, and **Stop control** separately. Editing a draft emits nothing. The dock isolates text keyboard events from graph and camera shortcuts. Deployment Stop remains available in the Vision toolbar, including Fill window and browser fullscreen.

IsOS assigns source identity, UTC source time and sequence at first accepted submission, and persists the exact payload before forwarding to EI. A retry with the same message ID and text reuses that attribution; different text under that ID fails. Ordering is scoped to deployment/run/revision/source. Each source accepts at most 256 distinct messages per run, with no eviction that could turn an old retry into a new goal. Run replacement creates a new scope. EI owns goal lifetime and session behavior; observation freshness limits do not expire a retained operator goal.

There is no periodic publication. An inactive or stale run rejects submission. Stop fences delivery through the active run; stopping the text source does not itself establish physical robot Stop. Use the deployment Stop outcome for that proof.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [IsOS UI nodes][doc:node.isos-ui]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/node/isos/ui</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Submit operator activations and text goals](button.md)
  - [Camera control node](control.md)
  - [Model monitor node](model.md)
  - [Monitor cameras and model results in IsOS](monitor.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:node.isos-ui]: <../ui.md>
[doc:project]: <../../../../../README.md>
<!-- doc-links:end -->
