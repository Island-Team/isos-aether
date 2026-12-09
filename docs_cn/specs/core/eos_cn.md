<a id="eos-运行时设计"></a>

# 硬件资源与命令准入

具身操作系统（EOS，Embodied OS，节点命名空间为 `eos`）将运行中的图连接到设备和模拟器。适配器采集观测，数据池为读取方保留类型化数据，Dispatcher 在命令到达执行器前负责准入。

[架构][doc:system.overview.eos]定义 EOS 职责；[首次使用][doc:eos.first-use]负责操作。[节点][doc:nodes.eos]负责具体端口、设置和可用性；[节点开发接口][doc:sdk.eos]与[硬件服务端应用程序接口（API）][doc:interfaces.server.eos]负责外部契约。

- **[硬件工作进程的就绪与关闭][doc:design.eos.runtime]** worker 监督、就绪、隔离及关闭。
- **[命令准入与分派][doc:design.eos.dispatcher]** 持久准入、释放屏障与路由调度。
- **[硬件适配器选择与采样][doc:design.eos.hardware]** 适配器选择、采样、写权限及故障。
- **[观测存储、租约与新鲜度][doc:design.eos.pools]** 不可变存储、配额、租约、新鲜度与恢复。
- **[网关传输与请求隔离][doc:design.eos.gateway]** 传输组合、结果及请求隔离。
- **[硬件节点发现与构造][doc:design.eos.sdk]** 编译发现、构造及执行。
- **[推理请求与取消][doc:design.eos.providers]** 有界模型调用及传输取消。
- **[EOS 节点与技能软件开发工具包（SDK）][doc:sdk.eos]** 软件节点声明、原生回调与代理技能。
- **[EOS 硬件适配器][doc:sdk.eos.hardware]** 适配器声明、绑定与设备能力。
- **[EOS 节点直接调用库][doc:sdk.eos.library]** 隔离节点调用与验证。
- **[EOS 池 SDK][doc:sdk.eos.pools]** 节点访问池资源与类型化导出。

开发命令属于[贡献指南][doc:contributing]。兼容性、来源布局和图可用性相互独立：移动声明不能为不支持的路由取得资格。

## 目标 demo 片段

**计划中的首个基准测试里程碑（M1）：** 已验证适配器描述真实能力，snapshot 将 profile 与当前类型化证据和 owner 就绪状态组合；具身智能（EI，Embodied Intelligence）读取这些观测，并通过现有 Dispatcher 路径发送请求。图中的 C1 指硬件能力与可用性契约，C4 指命令、回执与 Stop 契约。

```mermaid
flowchart TB
  Package[已验证适配器元数据与显式绑定] --> Profile[EOS SDK 中的 C1 profile 验证]
  Hardware[选定硬件观测节点] --> Pools[既有状态与图像池]
  Profile --> Snapshot[status_snapshot: profile 与实时可用性]
  Pools --> Snapshot
  Pools --> Image[image_snapshot: 选定图像]
  Snapshot --> EI[EI context 与命令桥]
  Image --> EI
  EI -->|C4 robot_command| Ingress[interface.ingress.command]
  Ingress --> Dispatcher[Dispatcher 准入]
  Dispatcher -->|精确类型化命令| Adapter[选定硬件命令输入]
  Adapter --> Hardware
  Dispatcher -->|C4 receipt 分发给 context 和 bridge| EI
```

Profile 验证是可复用 SDK/owner 机制，不是新图节点或执行器权限。Availability 反映必要反馈与合格 Stop 能力。第二机器人改变显式 adapter/profile 绑定，共用 EI harness 保持相同接口。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [核心模块][doc:design.core]

**深入阅读：**

- [EOS 节点与技能 SDK][doc:sdk.eos]
- [EOS 硬件适配器][doc:sdk.eos.hardware]
- [EOS 直接调用节点库][doc:sdk.eos.library]
- [EOS 池资源与导出节点][doc:sdk.eos.pools]
- [命令准入与分派][doc:design.eos.dispatcher]
- [网关传输与请求隔离][doc:design.eos.gateway]
- [硬件适配器选择与采样][doc:design.eos.hardware]
- [观测存储、租约与新鲜度][doc:design.eos.pools]
- [推理请求与取消][doc:design.eos.providers]
- [硬件工作进程的就绪与关闭][doc:design.eos.runtime]
- [硬件节点发现与构造][doc:design.eos.sdk]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/core</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [上下文、推理与任务执行](ei_cn.md)
  - [图部署与进程监督](isos_cn.md)
- 下级目录：
  - [ei/](ei/)
  - [eos/](eos/)
  - [isos/](isos/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing]: <../../contributing_cn.md>
[doc:design.core]: <../core_cn.md>
[doc:design.eos.dispatcher]: <eos/dispatcher_cn.md>
[doc:design.eos.gateway]: <eos/gateway_cn.md>
[doc:design.eos.hardware]: <eos/hardware_cn.md>
[doc:design.eos.pools]: <eos/pools_cn.md>
[doc:design.eos.providers]: <eos/providers_cn.md>
[doc:design.eos.runtime]: <eos/hardware-runtime_cn.md>
[doc:design.eos.sdk]: <eos/node-host_cn.md>
[doc:eos.first-use]: <../../start/cli/eos_cn.md>
[doc:interfaces.server.eos]: <../../api/server/eos_cn.md>
[doc:nodes.eos]: <../node/eos_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:sdk.eos]: <eos/node-sdk_cn.md>
[doc:sdk.eos.hardware]: <eos/adapters_cn.md>
[doc:sdk.eos.library]: <eos/library_cn.md>
[doc:sdk.eos.pools]: <eos/pool-sdk_cn.md>
[doc:system.overview.eos]: <../../architecture_cn.md#doc-system-overview-eos>
<!-- doc-links:end -->
