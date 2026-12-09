<a id="eos-interface-nodes"></a>

# Receive commands and export EOS observations

Ingress nodes bring an activation, a command or a virtual-camera control event into EOS through its declared route. Egress nodes deliver camera frames and read-only snapshots to a selected consumer. For example, a camera monitor receives frames through `camera_flow`, while EI reads an image for inference through `image_snapshot`.

## Detailed references

- [EOS ingress nodes][doc:node.eos-interface.ingress]
- [EOS egress nodes][doc:node.eos-interface.egress]

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Hardware, observations and command dispatch][doc:nodes.eos]

**Read next:**

- [EOS ingress nodes][doc:node.eos-interface.ingress]
- [EOS egress nodes][doc:node.eos-interface.egress]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/node/eos</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Admit commands for robot hardware](dispatcher.md)
  - [Control and observe the mock arm](hardware.md)
  - [Run vision, audio and language inference in EOS](inference.md)
  - [Write and read typed samples in EOS pools](pool.md)
  - [Generate a joint target from a mock-arm activation](skill.md)
- Subfolders:
  - [dispatcher/](dispatcher/)
  - [hardware/](hardware/)
  - [inference/](inference/)
  - [interface/](interface/)
  - [pool/](pool/)
  - [skill/](skill/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:node.eos-interface.egress]: <interface/egress.md>
[doc:node.eos-interface.ingress]: <interface/ingress.md>
[doc:nodes.eos]: <../eos.md>
[doc:project]: <../../../../README.md>
<!-- doc-links:end -->
