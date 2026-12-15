<a id="eos-interface-nodes"></a>

# Receive commands and export EOS observations

[中文][doc:nodes.eos.interface:zh] | [System architecture][doc:system.overview] > Receive commands and export EOS observations

EOS serves qualified cross-owner routes over its owner connection. The graph connects producers and consumers directly. Cameras stream to the IsOS monitor, pool nodes export retained snapshots, and typed actuator requests go through Dispatcher.

**[Direct EOS inputs][doc:node.eos-interface.ingress].** Demo activation, Dispatcher requests and virtual-camera controls.

**[EOS observation delivery][doc:node.eos-interface.egress].** Direct Vision streaming and pool snapshots.

<!-- doc-links:start -->
[doc:node.eos-interface.egress]: <interface/egress.md>
[doc:node.eos-interface.ingress]: <interface/ingress.md>
[doc:nodes.eos.interface:zh]: <../../../../docs_cn/specs/node/eos/interface_cn.md>
[doc:system.overview]: <../../../architecture.md>
<!-- doc-links:end -->
