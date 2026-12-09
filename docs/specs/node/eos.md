# Hardware, observations and command dispatch

<a id="eos-built-in-nodes"></a>

EOS hosts the nodes that observe hardware and admit actuator commands. On the command path, an interface receives input, an optional skill prepares a target, and Dispatcher decides whether to pass a command to hardware.

- [Receive commands and expose read-only camera or status outputs][doc:nodes.eos.interface] at the EOS interface.
- [Prepare joint-position targets][doc:nodes.eos.skill] with the demo skill.
- [Check actuator commands and dispatch admitted work][doc:nodes.eos.dispatcher] through the parts and control nodes.
- [Observe a mock arm and read its latest status][doc:nodes.eos.hardware] through the built-in hardware adapter and status pool.
- [Ingest samples and export read-only resources][doc:nodes.eos.pool] through pool nodes.
- [Process vision, audio or language requests][doc:nodes.eos.inference] using software inference nodes with a configured provider.

For package-supplied cameras, bases, manipulators, grippers, torsos and gimbals, see [hardware adapter contributions][doc:sdk.eos.hardware].

## Node layers

- [Dispatcher][doc:nodes.eos.dispatcher]
- [Hardware][doc:nodes.eos.hardware]
- [Inference][doc:nodes.eos.inference]
- [Interface][doc:nodes.eos.interface]
- [Pool][doc:nodes.eos.pool]
- [Skill][doc:nodes.eos.skill]

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Built-in nodes][doc:nodes]

**Read next:**

- [Admit commands for robot hardware][doc:nodes.eos.dispatcher]
- [Control and observe the mock arm][doc:nodes.eos.hardware]
- [Run vision, audio and language inference in EOS][doc:nodes.eos.inference]
- [Receive commands and export EOS observations][doc:nodes.eos.interface]
- [Write and read typed samples in EOS pools][doc:nodes.eos.pool]
- [Generate a joint target from a mock-arm activation][doc:nodes.eos.skill]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/node</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Cognition and task execution](ei.md)
  - [Workbench controls and monitors](isos.md)
- Subfolders:
  - [ei/](ei/)
  - [eos/](eos/)
  - [isos/](isos/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:nodes]: <../node.md>
[doc:nodes.eos.dispatcher]: <eos/dispatcher.md>
[doc:nodes.eos.hardware]: <eos/hardware.md>
[doc:nodes.eos.inference]: <eos/inference.md>
[doc:nodes.eos.interface]: <eos/interface.md>
[doc:nodes.eos.pool]: <eos/pool.md>
[doc:nodes.eos.skill]: <eos/skill.md>
[doc:project]: <../../../README.md>
[doc:sdk.eos.hardware]: <../core/eos/adapters.md>
<!-- doc-links:end -->
