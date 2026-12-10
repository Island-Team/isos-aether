# IsOS UI nodes

[中文][doc:node.isos-ui:zh] | [System architecture][doc:system.overview] > IsOS UI nodes

IsOS UI nodes link the operator to the running graph. Input nodes emit activations, goals, and camera-control intent; monitors display admitted observations and retained model output.

**[Button][doc:nodes.isos.ui.input].** Send an operator activation to the running graph.

**[Text input][doc:node.isos-ui.text].** Retain and deliver the operator’s goal text.

**[Monitor][doc:nodes.isos.ui.monitor].** Display admitted camera and model outputs.

**[Camera control][doc:node.isos-ui.control].** Publish free-camera control intent.

**[Model output][doc:node.isos-ui.model].** Display retained inference results and status.

<!-- doc-links:start -->
[doc:node.isos-ui.control]: <ui/control.md>
[doc:node.isos-ui.model]: <ui/model.md>
[doc:node.isos-ui.text]: <ui/text.md>
[doc:node.isos-ui:zh]: <../../../../docs_cn/specs/node/isos/ui_cn.md>
[doc:nodes.isos.ui.input]: <ui/button.md>
[doc:nodes.isos.ui.monitor]: <ui/monitor.md>
[doc:system.overview]: <../../../architecture.md>
<!-- doc-links:end -->
