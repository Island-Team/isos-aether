# 示例

[English][doc:examples:en] | [系统架构][doc:system.overview] > 示例

使用这些示例部署图、运行 SDK worker，或查看带类型的硬件能力。各示例链接到所属指南，其中包含命令和前提条件。

**SDK 工作进程。** [SDK 图夹具](../tests/fixtures/graph/isos-sdk.nodes.json)选择本地教学软件包 `example/isos-sdk@0.2.3` 的单文件 `isos.ui.example.scale@v0.2` 工作进程。使用 `examples/isos-sdk/build.sh FRESH_OUTPUT_DIRECTORY` 构建可执行文件及本地链接清单；准确的链接、检查和输入／读取命令见 [IsOS 节点编写][doc:sdk.isos.run-the-single-file-example]。它使用独立类型化输入／读取，不包含图边。

**部署模板。** 维护中的模板见[根 README][doc:project]。

**类型化硬件能力。** [Protobuf 姿态示例][doc:examples.eos-capability]生成可注册命令描述符，无需手写 JSON Schema，不进行设备 I/O。

继续阅读 [EI SDK 示例][doc:ei.examples]。

<!-- doc-links:start -->
[doc:ei.examples]: <../ei/examples/README_cn.md>
[doc:examples.eos-capability]: <eos-capability/README_cn.md>
[doc:examples:en]: <README.md>
[doc:project]: <../README_cn.md>
[doc:sdk.isos.run-the-single-file-example]: <../docs_cn/specs/core/isos/node-sdk_cn.md#doc-sdk-isos-run-the-single-file-example>
[doc:system.overview]: <../docs_cn/architecture_cn.md>
<!-- doc-links:end -->
