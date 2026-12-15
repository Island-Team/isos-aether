# IsOS UI nodes

[中文][doc:node.isos-ui:zh] | [System architecture][doc:system.overview] > IsOS UI nodes

IsOS UI nodes connect operator actions and Workbench panels to the running graph. Each panel appears according to its selected graph bindings.

**Activation.** Button emits one event to EI Mission Trigger. Trigger can forward it to the EOS demo skill, and Workbench can look up the correlated result. [Button][doc:nodes.isos.ui.input], [Mission input][doc:node.ei-bridge.input]

**Chat.** Speak Text sends operator text to Environment. After inference, EOS Speak publishes the reply to Hear Text. When both nodes are connected, Workbench displays the two directions in one chat panel. [Text][doc:node.isos-ui.text], [Context][doc:nodes.ei.cognition.context], [Speech output][doc:node.ei-bridge.output]

**Monitoring.** Camera Monitor receives frames from the selected EOS source. Its optional view control goes to the matching MuJoCo camera controller. Model Monitor receives result and info together through the EI model transfer. The camera and model panels can work independently of chat. [Camera monitor][doc:nodes.isos.ui.monitor], [Model monitor][doc:node.isos-ui.model], [EI model transfer][doc:node.ei-system.transfer]

<!-- doc-links:start -->
[doc:node.ei-bridge.input]: <../ei/mission/input.md>
[doc:node.ei-bridge.output]: <../eos/hardware/speech.md>
[doc:node.ei-system.transfer]: <../ei/system/transfer.md>
[doc:node.isos-ui.model]: <ui/model.md>
[doc:node.isos-ui.text]: <ui/text.md>
[doc:node.isos-ui:zh]: <../../../../docs_cn/specs/node/isos/ui_cn.md>
[doc:nodes.ei.cognition.context]: <../ei/cognition/context.md>
[doc:nodes.isos.ui.input]: <ui/button.md>
[doc:nodes.isos.ui.monitor]: <ui/monitor.md>
[doc:system.overview]: <../../../architecture.md>
<!-- doc-links:end -->
