<a id="eos-interface-nodes"></a>

# Receive commands and export EOS observations

Ingress nodes bring an activation, a command or a virtual-camera control event into EOS through its declared route. Egress nodes deliver camera frames and read-only snapshots to a selected consumer. For example, a camera monitor receives frames through `camera_flow`, while EI reads an image for inference through `image_snapshot`.

## Detailed references

**[EOS ingress nodes][doc:node.eos-interface.ingress].** Receive activations, commands and virtual-camera controls. **[EOS egress nodes][doc:node.eos-interface.egress].** Export camera frames and retained observations.



<!-- doc-links:start -->
[doc:node.eos-interface.egress]: <interface/egress.md>
[doc:node.eos-interface.ingress]: <interface/ingress.md>
<!-- doc-links:end -->
