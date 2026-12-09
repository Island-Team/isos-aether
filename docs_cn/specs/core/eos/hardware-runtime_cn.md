<a id="eos-运行时"></a>

# 硬件工作进程的就绪与关闭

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

**节点诊断与恢复。** Run 成功后，所有者记录每个所选节点的准入，确认 Stop 后记录退役。原生工作进程记录 SDK 节点、池实现、推理工作进程和原生软件包节点的启动、回调和健康状态变化，以及 Stop。Mock 工作进程记录机械臂和观测节点的生命周期，以及机械臂采样状态变化。所有者将已验证软件包服务丢失的诊断归属到绑定节点。仅列入目录的定义不产生运行记录。

节点诊断共用所有者所选的轮转 EOS JSONL 文件。记录包含运行 ID、EOS 实例及所有者投影中的节点指针。工作进程每秒检查一次托管节点的状态，并在状态变化时记录。原生 v1 和 v2 节点的状态取自现有的所有者健康探测及回调结果。有界后台队列将文件写入移出节点回调。队列饱和或存储故障可能导致诊断丢失，存储可用时写入汇总丢失记录。原生工作进程限制等待中的套接字请求数量，并让未完成的请求过期，其他请求仍能处理。

观测源失败时，其数据被标为不可用。工作进程以 100 毫秒到 2 秒的指数退避调度新观测，同时遵守所配置的采样间隔。观测成功清除退避状态。可恢复的软件和推理故障可接收后续输入，其他路由在交付契约允许时继续运行。结果不确定的执行器命令继续受围栏约束。进程内原生回调挂起或终止进程时，仍需隔离工作进程并重新准入 Run。

已准入的原生 v2 服务型机械臂向状态池提供关节观测时，所有者根据设备声明的观测频率下发周期性只读 Observe 调度，最高 1 kHz。该调度可与图输入边并存。显式观测和 Dispatcher 命令准入继续使用各自的既有路径。

运行 `cargo build -p eos-node-sdk --example single_file_native`，再运行 `cargo test -p aether-runtime --test sdk_node --test inference_graph` 验证持久化与隔离。软件包测试验证 EOS JSONL 文件中的开发者消息与生命周期记录，以及原生工作进程的未完成请求不会阻塞 Stop。推理测试覆盖提供方故障与后续恢复。

<a id="rust-skill-worker"></a>

**Rust skill worker：** 运行时只加载 IsOS 选中并验证的原生 Rust `.skill` 可执行文件。它私有暂存已验证字节，每次检查或调用都启动新的受限 `aether-runtime --skill-worker` 子进程。worker 接收私有协议 socket 与暂存可执行文件描述符，然后施加资源限制、Landlock 和 seccomp。Primitive 调用经宿主 broker 和 Dispatcher 返回；worker 不持有直接适配器句柄。EOS 负责取消、有界回收和实时执行状态。详见 [Rust skill 契约][doc:sdk.eos.rust-skill-executable-contract]。

<a id="托管例行关闭与持久安全状态"></a><a id="问题与边界"></a><a id="状态转换"></a>

## 内置演示技能

[EOS 架构][doc:design.eos] · [机械臂控制][doc:interfaces.server.eos.eos-demo-arm-activation]

当前 EOS 工作进程执行一个内置演示技能：已准入的按钮激活使技能在内部计算小幅变化，并输出共用机械臂契约定义的标准绝对关节位置目标。该技能编译在工作进程中，不加载软件包提供的 Rust 技能。其输出只有一条执行器路径，经过机械臂调度器到模拟适配器。通用技能宿主仍不属于当前图。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [硬件资源与命令准入][doc:design.eos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/core/eos</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [EOS 硬件适配器](adapters_cn.md)
  - [命令准入与分派](dispatcher_cn.md)
  - [网关传输与请求隔离](gateway_cn.md)
  - [硬件适配器选择与采样](hardware_cn.md)
  - [EOS 直接调用节点库](library_cn.md)
  - [硬件节点发现与构造](node-host_cn.md)
  - [EOS 节点与技能 SDK](node-sdk_cn.md)
  - [EOS 池资源与导出节点](pool-sdk_cn.md)
  - [观测存储、租约与新鲜度](pools_cn.md)
  - [推理请求与取消](providers_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.eos]: <../eos_cn.md>
[doc:design.isos.runtime]: <../isos/deployment_cn.md>
[doc:interfaces.server.eos]: <../../../api/server/eos_cn.md>
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:interfaces.server.eos.runtime-service-invocation]: <../../../api/server/eos_cn.md#doc-interfaces-server-eos-runtime-service-invocation>
[doc:interfaces.server.eos.startup-and-local-control-fields]: <../../../api/server/eos_cn.md#doc-interfaces-server-eos-startup-and-local-control-fields>
[doc:project]: <../../../../README_cn.md>
[doc:sdk.eos.rust-skill-executable-contract]: <node-sdk_cn.md#doc-sdk-eos-rust-skill-executable-contract>
[doc:sdk.package.package-release-contract]: <../../../api/package/manifest_cn.md#doc-sdk-package-package-release-contract>
[doc:sdk.package.verified-package-admission]: <../../../api/server/package-admission_cn.md#doc-sdk-package-verified-package-admission>
<!-- doc-links:end -->
