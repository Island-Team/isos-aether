# Model monitor node

<a id="isos-model-monitor"></a>

`isos.ui.model.monitor@v0.2` is an IsOS-owned read-only monitor at `isos/ui/model/<id>`. Its two required inputs, `result` and `info`, both carry `model_result@v0.2` over Unix socket event delivery. Both must connect to the matching outputs of one `ei.bridge.output.model_monitor@v0.2` transfer; that transfer must consume the matching outputs of one `ei.cognition.model.infer@v0.2` or `ei.cognition.model.llama@v0.2` instance. The monitor grants no inference request or actuator authority.

For example, the [demo graph](../../../../../config/graph-pool/demo-mujoco.nodes.json) connects the llama node’s `result` and `info` to `ei/bridge/output/model_monitor`, then connects the same two ports to `isos/ui/model/monitor`.

The result contains the inference snapshot and generated text. Info contains the same request/run identity and available status, model, finish reason, token usage, elapsed milliseconds, error code and HTTP status, without generated text. Missing metrics remain absent; elapsed time uses EI's monotonic clock. Correlate the two inputs by request ID, run ID and revision.

The [IsOS server contract][doc:interfaces.server.isos] owns the active-run projection and read admission. Stop fences subsequent reads and publications.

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
  - [Monitor cameras and model results in IsOS](monitor.md)
  - [Text input node](text.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:interfaces.server.isos]: <../../../../api/server/isos.md>
[doc:node.isos-ui]: <../ui.md>
[doc:project]: <../../../../../README.md>
<!-- doc-links:end -->
