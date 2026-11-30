# 示例

[English][doc:examples:en]

运行示例由所属测试及首次使用指南维护。当前示例见 [IsOS 部署指南][doc:isos.first-use]、[EOS 首次使用][doc:eos.first-use]及 [Rust 技能契约][doc:sdk.eos.rust-skill-executable-contract]。

**推理：** [推理示例](inference.nodes.json)在 mock 机械臂控制路径上增加软件包相机及 eos.inference.vision.objects@v0.2，消费声明的 RoboCasa 相机帧。Apply 前安装本地 MuJoCo 0.2.8 候选、导入其软件包配置并配置 objects provider。参见[推理契约][doc:nodes.eos.inference]与[提供方配置][doc:design.eos.providers]。请求的帧输入速率是交付上限，源采集仍归相机所有。

**池化推理：** `pooled-inference.nodes.json` 声明有界相机资源，并给予推理节点直接访问内部池的能力。pool/vision 导出向现有 Vision 出口供数。它与推理示例需要相同的 MuJoCo 0.2.8 源码候选及私有 objects provider；参见[池契约][doc:sdk.eos.pools]。

**Mock 控制：** 保留的 [mock 控制示例](mock-control.nodes.json)使用内置节点构建按钮到 mock 机械臂的控制路径，以及独立的认知示例：可复用部件格式化、显式上下文编译、HTTP 推理及按请求隔离的语义动作翻译。认知路径止于经过验证的原语提案，只有按钮路径向 mock 机械臂发送命令。未连接的 Mission 队列展示当前声明，不表示模型驱动调度。模型请求需要配置端点处的外部 llama.cpp HTTP 服务；mock 控制路径不依赖相机软件包。参见 [EI 首次使用][doc:ei.first-use.part-context-and-semantic-actions]。

**SDK 工作进程：** [IsOS SDK 图](isos-sdk.nodes.json)选择本地教学软件包 example/isos-sdk@0.2.3 的单文件 isos.ui.example.scale@v0.2 工作进程。使用 examples/isos-sdk/build.sh FRESH_OUTPUT_DIRECTORY 构建可执行文件及本地链接清单；准确的链接、检查和输入／读取命令见 [IsOS 节点编写][doc:sdk.isos.run-the-single-file-example]。它使用独立类型化输入／读取，不包含图边。该可选软件包示例不为独立且无需软件包的 mock 控制示例增加依赖。

**机器人演示：** 当前[演示图](../config/graph-pool/demo.nodes.json)是 MuJoCo System-1 机器人会话：类型化目标、组合状态、一个智能体视觉池、通用 EI 控制及 EOS Dispatcher 准入。只有独立的自由旁观相机向 Vision 提供画面。CLI 初始化和 UI 演示草稿都使用该图，需要配置精确的 MuJoCo 候选。在全新隔离主目录使用 isos config init --template mock 创建无需软件包的示例。参见[机器人配置][doc:isos.first-use.vision-model-robot-graph]。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [文档地图][doc:docs]

**深入阅读：**

- [EI SDK 示例][doc:ei.examples]
<!-- doc-reading:end -->

<!-- doc-links:start -->
[doc:design.eos.providers]: <../docs_cn/core/eos/providers_cn.md>
[doc:docs]: <../docs_cn/README_cn.md>
[doc:ei.examples]: <../ei/examples/README_cn.md>
[doc:ei.first-use.part-context-and-semantic-actions]: <../docs_cn/start/ei_cn.md#doc-ei-first-use-part-context-and-semantic-actions>
[doc:eos.first-use]: <../docs_cn/start/eos_cn.md>
[doc:examples:en]: <README.md>
[doc:isos.first-use]: <../docs_cn/start/isos_cn.md>
[doc:isos.first-use.vision-model-robot-graph]: <../docs_cn/start/isos_cn.md#doc-isos-first-use-vision-model-robot-graph>
[doc:nodes.eos.inference]: <../docs_cn/node/eos/inference_cn.md>
[doc:project]: <../README_cn.md>
[doc:sdk.eos.pools]: <../docs_cn/api/sdk/eos/pools_cn.md>
[doc:sdk.eos.rust-skill-executable-contract]: <../docs_cn/api/sdk/eos_cn.md#doc-sdk-eos-rust-skill-executable-contract>
[doc:sdk.isos.run-the-single-file-example]: <../docs_cn/api/sdk/isos_cn.md#doc-sdk-isos-run-the-single-file-example>
<!-- doc-links:end -->
