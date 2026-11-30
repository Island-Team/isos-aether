# EOS 运行时

## 进程与工作进程生命周期

进程负责模拟节点的准入、命令历史、健康与关闭。统一 profile 提供身份、位置、能力、限制及适配器选择。Dispatcher 是唯一命令路由，socket 处理器不直接调用适配器。profile 无效、适配器不受支持、准入不完整、日志不可用或 socket 绑定失败都会阻止启动，且不发布 READY。收到信号或关闭请求时，进程停止已准入执行器并移除 socket。

`aether-runtime` 是持久化 EOS 所有者启动的私有 Rust 工作进程。它接收一份已验证的节点 profile，仅构建选定的适配器，打开持久命令日志，并在就绪检查后绑定仅所有者可访问的控制 socket。Dispatcher 始终是唯一命令路由。

本地基础运行时的调用字段见 [SDK][doc:interfaces.server.eos.startup-and-local-control-fields]。

<a id="已验证软件包交接"></a>

**已验证软件包交接：** 保存的图通过精确软件包版本和稳定资源标识选择已验证的发布。IsOS 在 Apply 前以及 Run 或 Restart 前验证所选内容。v2 软件包服务由 IsOS 作为直属子进程监管；EOS 接收绑定到节点的私有服务交接，并报告其就绪和 Stop。旧进程交接中的工作进程仍由 EOS 监管。参见[服务监管][doc:design.isos.runtime]。

对于旧软件包贡献拓扑，节点类型须匹配 `isos.eos_process.<name>@v0.2` 位置和精确软件包固定版本。硬件节点通过自己的设置引用选定的适配器软件包。参见 [IsOS 发布契约][doc:sdk.package.package-release-contract]与[验证契约][doc:sdk.package.verified-package-admission]。

<a id="doc-design-eos-runtime-eos-runtime-foundation"></a><a id="eos-运行时基础"></a>

**EOS 运行时基础：** 本页说明 Rust 进程监管、就绪和停止机制。调用、控制和 gRPC 字段由 [EOS 服务端契约][doc:interfaces.server.eos]定义；例行关闭设计中的未完成工作另行标明。

<a id="边界与故障规则"></a>

**边界与故障规则：**

**权限：** 节点类型定义模式及层级位置；节点实例定义身份和设置。类型化连线声明数据流；只有 dispatcher 可以放行执行器命令并持久记录结果。

**监管：** IsOS 启动 EOS；EOS 启动所选且已验证的工作进程，并等待其私有就绪证明，然后报告自身就绪。必需工作进程故障时 EOS 退出，IsOS 可按有限重启策略重新启动 EOS 组件。

**恢复：** EOS 在绑定控制套接字前取得命令日志的所有权。重启时仅当路径确实是 Unix 套接字且没有进程接受连接时清理旧路径。可能已执行但结果未知的命令不会自动重放。

**停止：** EOS 正常关闭时向所有已准入执行器发送停止。实际硬件部署仍须测量控制器停止时限。

**传输：** HTTP bridge 和只读配置服务仅绑定回环地址。bridge 不直接访问适配器，只转发有界请求。

<a id="0x-运行时设计与后续工作"></a><a id="rust-eos-服务"></a>

**Rust EOS 服务：** 持久化 EOS 所有者监管运行时工作进程。IsOS 提供已验证的图投影和所选软件包交接；EOS 构建声明的适配器，通过 Dispatcher 准入命令，并报告活动运行的健康与 Stop。

调用方式及私有控制字段由 [SDK][doc:interfaces.server.eos.runtime-service-invocation] 定义。

<a id="rust-skill-worker"></a>

**Rust skill worker：** 运行时只加载 IsOS 选中并验证的原生 Rust `.skill` 可执行文件。它私有暂存已验证字节，每次检查或调用都启动新的受限 `aether-runtime --skill-worker` 子进程。worker 接收私有协议 socket 与暂存可执行文件描述符，然后施加资源限制、Landlock 和 seccomp。Primitive 调用经宿主 broker 和 Dispatcher 返回；worker 不持有直接适配器句柄。EOS 负责取消、有界回收和实时执行状态。详见 [Rust skill 契约][doc:sdk.eos.rust-skill-executable-contract]。

<a id="托管例行关闭与持久安全状态"></a><a id="问题与边界"></a><a id="状态转换"></a>

## 内置演示技能

[EOS 架构][doc:design.eos] · [机械臂控制][doc:interfaces.server.eos.eos-demo-arm-activation]

当前 EOS 工作进程执行一个内置演示技能：已准入的按钮激活使技能在内部计算小幅变化，并输出共用机械臂契约定义的标准绝对关节位置目标。该技能编译在工作进程中，不加载软件包提供的 Rust 技能。其输出只有一条执行器路径，经过机械臂调度器到模拟适配器。通用技能宿主仍不属于当前图。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [EOS 运行时设计][doc:design.eos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：core/eos</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README_cn.md)
- 同级文档：
  - [EOS 运行时设计](README_cn.md)
  - [EOS Dispatcher](dispatcher_cn.md)
  - [EOS 网关](gateway_cn.md)
  - [EOS 硬件](hardware_cn.md)
  - [EOS 数据池运行时](pools_cn.md)
  - [EOS 推理提供方](providers_cn.md)
  - [EOS 节点 SDK 运行时](sdk_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.eos]: <README_cn.md>
[doc:design.isos.runtime]: <../isos/runtime_cn.md>
[doc:interfaces.server.eos]: <../../api/server/eos_cn.md>
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:interfaces.server.eos.runtime-service-invocation]: <../../api/server/eos_cn.md#doc-interfaces-server-eos-runtime-service-invocation>
[doc:interfaces.server.eos.startup-and-local-control-fields]: <../../api/server/eos_cn.md#doc-interfaces-server-eos-startup-and-local-control-fields>
[doc:project]: <../../../README_cn.md>
[doc:sdk.eos.rust-skill-executable-contract]: <../../api/sdk/eos_cn.md#doc-sdk-eos-rust-skill-executable-contract>
[doc:sdk.package.package-release-contract]: <../../api/sdk/package_cn.md#doc-sdk-package-package-release-contract>
[doc:sdk.package.verified-package-admission]: <../../api/sdk/package_cn.md#doc-sdk-package-verified-package-admission>
<!-- doc-links:end -->
