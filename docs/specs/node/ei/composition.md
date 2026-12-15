<a id="ei-bridge-nodes"></a>

# Receive and forward EI observations and events

[中文][doc:nodes.ei.bridge:zh] | [System architecture][doc:system.overview] > Receive and forward EI observations and events

EI exchanges observations, events and results through coordinated nodes in Cognition, Mission and System.

## How the nodes work together

**From EOS to EI.** Arm observation input passes a typed sample to the arm monitor. Gateway carries explicitly supplied EOS discovery, operation and health records. The health monitor presents owner-supplied health separately from arm observations. [Arm observation input][doc:node.ei-cognition.input], [Gateway][doc:node.ei-bridge.link], [Monitors][doc:node.ei-bridge.monitor]

**From Workbench to EOS.** A button event enters EI through Trigger. Trigger sends the admitted activation to the EOS demo skill, and Dispatcher admits any resulting actuator command. [Trigger][doc:node.ei-bridge.input], [EOS ingress][doc:node.eos-interface.ingress]

**From EI to Workbench.** The EI model extracts text from a completed reply and sends it to EOS Speak for delivery to Workbench. Model transfer receives the result and companion info from the same model and exposes the pair to Workbench for inspection. [Speech output][doc:node.ei-bridge.output], [Model transfer][doc:node.ei-system.transfer]

<!-- doc-links:start -->
[doc:node.ei-bridge.input]: <system/transfer/trigger.md>
[doc:node.ei-bridge.link]: <cognition/link.md>
[doc:node.ei-bridge.monitor]: <cognition/monitor.md>
[doc:node.ei-bridge.output]: <../eos/hardware/speech.md>
[doc:node.ei-cognition.input]: <cognition/input.md>
[doc:node.ei-system.transfer]: <system/transfer.md>
[doc:node.eos-interface.ingress]: <../eos/interface/ingress.md>
[doc:nodes.ei.bridge:zh]: <../../../../docs_cn/specs/node/ei/composition_cn.md>
[doc:system.overview]: <../../../architecture.md>
<!-- doc-links:end -->
