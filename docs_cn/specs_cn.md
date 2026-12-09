<a id="core-运行机制"></a>

# 运行时实现规格

运行时规格说明 IsOS、EI 和 EOS 如何执行图。

<a id="规格模块"></a>

各核心负责可复用的运行机制。内置节点将具体行为提供给图，供其选用和连接。

**核心模块。** 按[归属方指南][doc:design.core]追踪部署、认知与任务执行，或硬件与命令准入的运行机制。

**内置节点。** 按核心、层与组在[节点目录][doc:nodes]中查找随附组件。各节点参考说明端口、设置、可用性和 Stop 行为。

跨核心数据流见[架构][doc:system.overview]，共享契约见 [API][doc:interfaces]。

<a id="doc-specs-core"></a><a id="核心模块"></a>

## 核心模块

节点类型 ID 的第一段是核心命名空间，用来标识执行归属方。各归属方的指南将运行机制和开发接口对应到具体模块。

- **[Island OS（IsOS）管理器][doc:design.isos]**（`isos`） 验证软件包，将已保存的图转化为受监督的部署。
- **[具身智能（EI，Embodied Intelligence）][doc:design.ei]**（`ei`） 将观测与操作员目标转化为上下文、计划和动作请求。
- **[具身操作系统（EOS，Embodied OS）][doc:design.eos]**（`eos`） 将图连接到设备和模拟器，保留观测并负责执行器命令准入。

<a id="doc-specs-nodes"></a><a id="内置节点"></a>

## 内置节点

内置节点是 IsOS 随附的图组件。先按用途选择节点，再查阅可用性、输入输出、设置和 Stop 行为，最后连线。下列目录分别说明哪些节点由哪个组件托管。

- [工作台控件与监视器][doc:nodes.isos]涵盖操作员触发、文本目标、相机画面和模型结果。
- [认知与任务执行][doc:nodes.ei]涵盖上下文组装、模型推理、任务选择，以及将结果转换为命令提案。
- [硬件、观测与命令分发][doc:nodes.eos]涵盖模拟硬件、资源池、传感数据处理与执行器准入。

要将节点加入图，请先了解[保存的实例如何选择类型和输入][doc:sdk.node.saved-node-instance]。[共享载荷参考][doc:types]定义端口传输的数据。按节点参考确认所支持的路由后，即可[验证并运行图][doc:isos.first-use]。要提供新的实现，请从[软件包与节点开发][doc:sdk]开始。

<a id="doc-specs-nodes-isos"></a><a id="工作台控件与监视器"></a>

### IsOS 节点

<a id="isos-内置节点"></a>

IsOS 管理器托管的图节点将操作员工作台连接到部署。按操作员要发送或查看的内容选择参考页。

<a id="节点层"></a>

**[UI][doc:node.isos-ui]。** [操作员输入][doc:nodes.isos.ui.input]发送激活事件并保留文本目标。[监视器与相机控制][doc:nodes.isos.ui.monitor]显示相机流和模型结果，并控制虚拟相机。

发往物理执行器的命令由 [EOS Dispatcher 准入][doc:nodes.eos.dispatcher]。

<a id="doc-specs-nodes-ei"></a><a id="认知与任务执行"></a>

### EI 节点

<a id="ei-内置节点"></a><a id="readme--bridge"></a><a id="readme--cognition"></a><a id="readme--mission"></a>

EI 托管接收观测与目标、准备模型上下文及处理任务的节点。下面的参考页沿用注册声明中的层名 Bridge、Cognition 和 Mission。

<a id="节点层-1"></a>

**[Bridge][doc:nodes.ei.bridge]。** 接收激活事件与机械臂状态，监测健康并转发结果。[转换器][doc:nodes.ei.bridge.command]将模型结果转换为命令提案。执行器命令由 EOS Dispatcher 准入。

**[Cognition][doc:node.ei-cognition]。** [上下文节点][doc:nodes.ei.cognition.context]组装观测和目标。[模型节点][doc:nodes.ei.cognition.model]运行推理并报告提供方的可用性，包括 llama 和兼容 OpenAI 的接口。

**[Mission][doc:nodes.ei.mission]。** 按优先级选择待处理任务，并报告规划器的可用性。

需要从代码直接调用时，请使用 [Cognition 与 Mission 库接口][doc:sdk.ei.library]。更新旧图时，请查阅[节点替换与迁移记录][doc:versions]。已移除的 ID 没有别名。

<a id="doc-specs-nodes-eos"></a><a id="硬件观测与命令分发"></a>

### EOS 节点

<a id="eos-内置节点"></a>

EOS 托管观测硬件和准入执行器命令的节点。在命令路径上，接口接收输入，可选的技能准备目标，Dispatcher 决定是否将命令交给硬件。

<a id="节点层-2"></a>

**[接口][doc:nodes.eos.interface]。** 接收命令，导出只读的相机和状态数据。

**[技能][doc:nodes.eos.skill]。** 通过演示技能生成关节位置目标。

**[Dispatcher][doc:nodes.eos.dispatcher]。** 检查执行器命令，通过部件和控制节点分发已准入的操作。

**[硬件][doc:nodes.eos.hardware]。** 观测内置模拟机械臂，并提供最近状态。

**[池][doc:nodes.eos.pool]。** 写入样本并导出只读资源。

**[推理][doc:nodes.eos.inference]。** 通过配置的提供方处理视觉、音频和语言请求。

由软件包提供的相机、底盘、机械臂、夹爪、躯干与云台，请参阅[硬件适配器扩展接口][doc:sdk.eos.hardware]。

<!-- doc-navigation:start -->
<details>
<summary>目录：docs_cn</summary>

浏览本目录的文档及下级目录。

- [仓库](../README_cn.md)
- 同级文档：
  - [文档地图](README_cn.md)
  - [API](api_cn.md)
  - [系统架构](architecture_cn.md)
  - [仓库变更记录](changelog_cn.md)
  - [贡献指南](contributing_cn.md)
  - [代码与文档规范](conventions.v2.0.3_cn.md)
  - [IsOS 统一发布](release_cn.md)
  - [IsOS 首次使用](start_cn.md)
- 下级目录：
  - [api/](api/)
  - [specs/](specs/)
  - [start/](start/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.core]: <specs_cn.md#doc-specs-core>
[doc:design.ei]: <specs/core/ei_cn.md>
[doc:design.eos]: <specs/core/eos_cn.md>
[doc:design.isos]: <specs/core/isos_cn.md>
[doc:interfaces]: <api_cn.md>
[doc:isos.first-use]: <start_cn.md>
[doc:node.ei-cognition]: <specs/node/ei/cognition_cn.md>
[doc:node.isos-ui]: <specs/node/isos/ui_cn.md>
[doc:nodes]: <specs_cn.md#doc-specs-nodes>
[doc:nodes.ei]: <specs_cn.md#doc-specs-nodes-ei>
[doc:nodes.ei.bridge]: <specs/node/ei/bridge_cn.md>
[doc:nodes.ei.bridge.command]: <specs/node/ei/bridge/command_cn.md>
[doc:nodes.ei.cognition.context]: <specs/node/ei/cognition/context_cn.md>
[doc:nodes.ei.cognition.model]: <specs/node/ei/cognition/model_cn.md>
[doc:nodes.ei.mission]: <specs/node/ei/mission_cn.md>
[doc:nodes.eos]: <specs_cn.md#doc-specs-nodes-eos>
[doc:nodes.eos.dispatcher]: <specs/node/eos/dispatcher_cn.md>
[doc:nodes.eos.hardware]: <specs/node/eos/hardware_cn.md>
[doc:nodes.eos.inference]: <specs/node/eos/inference_cn.md>
[doc:nodes.eos.interface]: <specs/node/eos/interface_cn.md>
[doc:nodes.eos.pool]: <specs/node/eos/pool_cn.md>
[doc:nodes.eos.skill]: <specs/node/eos/skill_cn.md>
[doc:nodes.isos]: <specs_cn.md#doc-specs-nodes-isos>
[doc:nodes.isos.ui.input]: <specs/node/isos/ui/button_cn.md>
[doc:nodes.isos.ui.monitor]: <specs/node/isos/ui/monitor_cn.md>
[doc:sdk]: <api/node/authoring_cn.md>
[doc:sdk.ei.library]: <specs/core/ei/library_cn.md>
[doc:sdk.eos.hardware]: <specs/core/eos/adapters_cn.md>
[doc:sdk.node.saved-node-instance]: <api/node/saved-instances_cn.md#doc-sdk-node-saved-node-instance>
[doc:system.overview]: <architecture_cn.md>
[doc:types]: <api_cn.md#doc-api-datatypes>
[doc:versions]: <changelog_cn.md>
<!-- doc-links:end -->
