# 示例

[English][doc:examples:en]

运行示例由所属测试及首次使用指南维护。当前示例见 [IsOS 部署指南][doc:isos.first-use]、[EOS 首次使用][doc:eos.first-use]及 [Rust 技能契约][doc:sdk.eos.rust-skill-executable-contract]。

**SDK 工作进程：** [SDK 图夹具](../tests/fixtures/graph/isos-sdk.nodes.json)选择本地教学软件包 example/isos-sdk@0.2.3 的单文件 isos.ui.example.scale@v0.2 工作进程。使用 examples/isos-sdk/build.sh FRESH_OUTPUT_DIRECTORY 构建可执行文件及本地链接清单；准确的链接、检查和输入／读取命令见 [IsOS 节点编写][doc:sdk.isos.run-the-single-file-example]。它使用独立类型化输入／读取，不包含图边。

**部署演示。** 先使用[纯软件演示](../config/graph-pool/demo.nodes.json)。完成[模拟器配置][doc:isos.first-use.vision-model-robot-graph]后，可选择带仿真硬件的 [MuJoCo 演示](../config/graph-pool/demo-mujoco.nodes.json)。

**类型化硬件能力：** [Protobuf 姿态示例][doc:examples.eos-capability]生成可注册命令描述符，无需手写 JSON Schema，不进行设备 I/O。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [文档地图][doc:docs]

**深入阅读：**

- [EI SDK 示例][doc:ei.examples]
<!-- doc-reading:end -->

<!-- doc-links:start -->
[doc:docs]: <../docs_cn/README_cn.md>
[doc:ei.examples]: <../ei/examples/README_cn.md>
[doc:eos.first-use]: <../docs_cn/start/cli/eos_cn.md>
[doc:examples.eos-capability]: <eos-capability/README_cn.md>
[doc:examples:en]: <README.md>
[doc:isos.first-use]: <../docs_cn/start_cn.md>
[doc:isos.first-use.vision-model-robot-graph]: <../docs_cn/start/cli/mujoco_cn.md#doc-isos-first-use-vision-model-robot-graph>
[doc:project]: <../README_cn.md>
[doc:sdk.eos.rust-skill-executable-contract]: <../docs_cn/specs/core/eos/node-sdk_cn.md#doc-sdk-eos-rust-skill-executable-contract>
[doc:sdk.isos.run-the-single-file-example]: <../docs_cn/specs/core/isos/node-sdk_cn.md#doc-sdk-isos-run-the-single-file-example>
<!-- doc-links:end -->
