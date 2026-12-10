<a id="eos-interface-nodes"></a>

# Receive commands and export EOS observations

[中文][doc:nodes.eos.interface:zh] | [System architecture][doc:system.overview] > Receive commands and export EOS observations

EOS ingress brings activation, command, and virtual-camera control events into the owner through declared routes. Egress delivers observations to selected consumers. For example, a camera monitor receives frames through `camera_flow`, while EI reads an image for inference through `image_snapshot`.

## Detailed references

**[EOS ingress nodes][doc:node.eos-interface.ingress].** Receive activations, commands and virtual-camera controls.

**[EOS egress nodes][doc:node.eos-interface.egress].** Export camera frames and retained observations.

<!-- doc-links:start -->
[doc:node.eos-interface.egress]: <interface/egress.md>
[doc:node.eos-interface.ingress]: <interface/ingress.md>
[doc:nodes.eos.interface:zh]: <../../../../docs_cn/specs/node/eos/interface_cn.md>
[doc:system.overview]: <../../../architecture.md>
<!-- doc-links:end -->
