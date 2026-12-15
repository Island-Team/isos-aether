<a id="eos-interface-nodes"></a>

# Receive commands and export EOS observations

[中文][doc:nodes.eos.interface:zh] | [System architecture][doc:system.overview] > Receive commands and export EOS observations

EOS interfaces connect qualified producers and consumers across owners. Each route terminates at the node that owns the receiving port.

On ingress, the EI trigger sends activations to the demo skill, while EI Execute sends whole steps to the remote Dispatcher. The skill can generate a command, and Dispatcher admits actuator delivery for both paths. Workbench camera controls go to the selected simulator camera service on a separate route. [Ingress][doc:node.eos-interface.ingress]

On egress, an admitted camera source or Vision export supplies frames to Workbench. The Vision snapshot export can also supply EI Observations, while the Status snapshot export sends named robot observations to EI Observations and Execute. The command path and observation path can use the same robot state while retaining separate admission checks. [Egress][doc:node.eos-interface.egress], [EOS pools][doc:nodes.eos.pool]

<!-- doc-links:start -->
[doc:node.eos-interface.egress]: <interface/egress.md>
[doc:node.eos-interface.ingress]: <interface/ingress.md>
[doc:nodes.eos.interface:zh]: <../../../../docs_cn/specs/node/eos/interface_cn.md>
[doc:nodes.eos.pool]: <pool.md>
[doc:system.overview]: <../../../architecture.md>
<!-- doc-links:end -->
