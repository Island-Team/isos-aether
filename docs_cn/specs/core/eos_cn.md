<a id="eos-运行时设计"></a>

# 硬件资源与命令准入

[English][doc:design.eos:en] | [系统架构][doc:system.overview] > 硬件资源与命令准入

硬件适配器、类型化池和 Dispatcher 将运行中的图连接到设备和仿真器。具身操作系统（EOS）在 `eos` 节点命名空间内负责这些机制。适配器采集观测，池为读取者保留样本，Dispatcher 在命令送达执行器前执行准入。

[架构][doc:system.overview.eos]定义 EOS 职责；[首次使用][doc:eos.first-use]负责操作。节点负责具体端口、设置和可用性；[节点开发接口][doc:sdk.eos]与[硬件服务端应用程序接口（API）][doc:interfaces.server.eos]负责外部契约。

**运行时。** EOS 从管理器的已验证清单解析软件包类型和适配器绑定。原生回调在 EOS 工作进程内执行。v1 C ABI 用于同步软件节点，v2 用于具备执行器 Stop 证明的硬件适配器，v3 用于准入的二进制图像处理。归属方监督受支持的直属软件包工作进程，并接收 IsOS 为图中所选软件包服务传入的运行绑定私有端点。两种进程拓扑下，Dispatcher 准入与设备 Stop 证明均属于 EOS 硬件路径。

- **[硬件工作进程的就绪与关闭][doc:design.eos.runtime]。** worker 监督、就绪、隔离及关闭。
- **[命令准入与分派][doc:design.eos.dispatcher]。** 持久准入、释放屏障与路由调度。
- **[硬件适配器选择与采样][doc:design.eos.hardware]。** 适配器选择、采样、写权限及故障。
- **[观测存储、租约与新鲜度][doc:design.eos.pools]。** 不可变存储、配额、租约、新鲜度与恢复。
- **[网关传输与请求隔离][doc:design.eos.gateway]。** 传输组合、结果及请求隔离。
- **[硬件节点发现与构造][doc:design.eos.sdk]。** 编译发现、构造及执行。
- **[推理请求与取消][doc:design.eos.providers]。** 有界模型调用及传输取消。

**编写与直接调用。** SDK 提供适配器、原生工作进程及进程内调用方使用的接口。

- **EOS 节点与技能软件开发工具包（SDK）。** 软件节点声明、原生回调与代理技能。
- **[EOS 硬件适配器][doc:sdk.eos.hardware]。** 适配器声明、绑定与设备能力。
- **[EOS 节点直接调用库][doc:sdk.eos.library]。** 隔离节点调用与验证。
- **[EOS 池 SDK][doc:sdk.eos.pools]。** 节点访问池资源与类型化导出。

开发命令属于[贡献指南][doc:contributing]。兼容性、来源布局和图可用性相互独立：移动声明不能为不支持的路由取得资格。

## 目标 demo 片段

**计划。** 首个基准测试里程碑（M1）中，已验证适配器描述真实能力，snapshot 将 profile 与当前类型化证据和 owner 就绪状态组合；具身智能（EI，Embodied Intelligence）读取这些观测，并通过现有 Dispatcher 路径发送请求。图中的 C1 指硬件能力与可用性契约，C4 指命令、回执与 Stop 契约。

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

<!-- doc-links:start -->
[doc:contributing]: <../../contributing_cn.md>
[doc:design.eos.dispatcher]: <eos/dispatcher_cn.md>
[doc:design.eos.gateway]: <eos/gateway_cn.md>
[doc:design.eos.hardware]: <eos/hardware_cn.md>
[doc:design.eos.pools]: <eos/pools_cn.md>
[doc:design.eos.providers]: <eos/providers_cn.md>
[doc:design.eos.runtime]: <eos/hardware-runtime_cn.md>
[doc:design.eos.sdk]: <eos/node-host_cn.md>
[doc:design.eos:en]: <../../../docs/specs/core/eos.md>
[doc:eos.first-use]: <../../start/eos_cn.md>
[doc:interfaces.server.eos]: <../../api/server/eos_cn.md>
[doc:sdk.eos]: <eos/node-sdk_cn.md>
[doc:sdk.eos.hardware]: <eos/adapters_cn.md>
[doc:sdk.eos.library]: <eos/library_cn.md>
[doc:sdk.eos.pools]: <eos/pool-sdk_cn.md>
[doc:system.overview]: <../../architecture_cn.md>
[doc:system.overview.eos]: <../../architecture_cn.md#doc-system-overview-eos>
<!-- doc-links:end -->
