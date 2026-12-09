<a id="eos-built-in-hardware"></a>

# Control and observe the mock arm

The mock arm accepts absolute joint targets and publishes observations on a separate sampling path. Use the observer to read that sampler independently and the status pool to expose an admitted resource on demand.

## Detailed references

- [Mock hardware nodes][doc:node.eos-hardware.mock]
- [Hardware status nodes][doc:node.eos-hardware.status]

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Hardware, observations and command dispatch][doc:nodes.eos]

**Read next:**

- [Mock hardware nodes][doc:node.eos-hardware.mock]
- [Hardware status nodes][doc:node.eos-hardware.status]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/node/eos</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Admit commands for robot hardware](dispatcher.md)
  - [Run vision, audio and language inference in EOS](inference.md)
  - [Receive commands and export EOS observations](interface.md)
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
[doc:node.eos-hardware.mock]: <hardware/mock.md>
[doc:node.eos-hardware.status]: <hardware/status.md>
[doc:nodes.eos]: <../eos.md>
[doc:project]: <../../../../README.md>
<!-- doc-links:end -->
