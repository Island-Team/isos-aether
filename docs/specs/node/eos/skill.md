<a id="eos-demo-skill"></a>

# Generate a joint target from a mock-arm activation

One activation prepares one target for the mock arm. The demo skill reads the current six-joint snapshot, adds its fixed offsets and sends the resulting absolute joint positions to Dispatcher for admission.

## Detailed references

**[Demo skill nodes][doc:node.eos-skill.demo].** Turn one admitted activation and current joint state into one target.

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/node/eos</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Admit commands for robot hardware](dispatcher.md)
  - [Control and observe the mock arm](hardware.md)
  - [Run vision, audio and language inference in EOS](inference.md)
  - [Receive commands and export EOS observations](interface.md)
  - [Write and read typed samples in EOS pools](pool.md)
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
[doc:node.eos-skill.demo]: <skill/demo.md>
<!-- doc-links:end -->
