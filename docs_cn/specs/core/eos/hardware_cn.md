<a id="eos-硬件"></a>

# 硬件适配器选择与采样

[English][doc:design.eos.hardware:en] · [EOS 总览][doc:design.eos]

[硬件契约][doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary] · [Dispatcher][doc:design.eos.dispatcher]

## 所有权与数据流

IsOS 管理保存的图修订、已验证的软件包资源及 Apply。保存的 `0.2.1` 图包含独立的 `isos`、`ei` 和 `eos` core，并显式标识各 EOS 实例。EOS 只读取所有者本地的 `0.2.1` 投影，并在每次工作进程运行时创建一次声明的 `eos.hardware.mock.arm@v0.2` 适配器。软件包摄像头观测使用已验证软件包声明的注册摄像头类型。注册类型决定位置、设置、端口、能力和生命周期；实例提供身份和值。EOS 管理实时状态与健康，Dispatcher 管理命令准入和安全。

Rust 硬件层传递类型化的摄像头、底盘和机械臂采样及命令。内置与软件包适配器通过各自声明的实现进入同一准入边界。IsOS 验证所选软件包的字节与资源；EOS 验证适配器、管理实时健康，并在确认 Stop 前关闭 Dispatcher 准入。软件包服务端点仅供选定运行私用，不能形成第二条命令路由。

## 准入与故障

EOS 在就绪前校验节点位置、适配器族、设置、图引用、类型化边、健康时序、坐标系 ID、运动模式与界限。畸形或过期样本仅降级所属节点。后端不能创建第二条执行器路线。所有运动携带活动修订、绑定、类型化载荷、期限与持久命令 ID 经 Dispatcher 准入。

Stop 关闭运动准入，请求已准入执行器停止，记录确认或未知结果，再终止并回收选定的服务子进程。适配器或子进程丢失会降级依赖节点并禁止运动。实体适配器须执行写入边界停止及看门狗行为；mock 测试不能替代硬件资格验证。

## 后端选择

当前 Rust 运行时准入 CXX mock 硬件适配器、已验证的 v1 软件包摄像头观测节点，以及通过 Dispatcher 命令准入并提供运行绑定 Stop 证明的选定 v2 软件包服务设备。IsOS 安装或链接精确 `v0.2.x` 软件包，在图格式 `0.2.1` 中选定进程及摄像头节点，并验证可执行文件、资源和共享库。EOS 只读已应用图，直接监督软件包进程，并通过私有观测路线运行声明的摄像头适配器。软件包底盘、机械臂、夹爪和躯干命令在就绪前必须具备已验证的 v2 服务移交、Dispatcher 准入及实体 Stop 证明。

v2 原生工作进程在图路线计划之外处理 Dispatcher 命令回执。所有者准入命令后，工作进程仅调用目标执行器回调，并将唯一且经校验的 `command_result` 返回所有者。图输出和观测回调不能使用这个保留端口，避免回执形成第二条执行器或图路线。

注册节点类型决定位置、能力、设置、端口及生命周期；实例提供身份和选定值。IsOS 在 Apply 前检查精确软件包固定版本与类型化边；EOS 在就绪前检查适配器设置与健康。Dispatcher 准入所有执行器命令，并负责安全与 Stop。Run、观测与 Stop 见[软件包观测契约][doc:interfaces.server.eos.package-observer-runtime]。软件包专属设置属于该软件包仓库。

当前演示图使用已注册的 EOS 模拟机械臂适配器和[激活契约][doc:interfaces.server.eos.eos-demo-arm-activation]。六关节状态只属于当前工作进程运行；Dispatcher 在更新前准入技能产生的标准绝对目标。

所有者将只读 `ArmObserver` 实例绑定到图中零输入的硬件层观测源路径，并将该路径传给工作进程。所有者采样线程通过该实例读取，并将[类型化机械臂观测][doc:interfaces.server.eos.eos-mock-arm-observation]发布到独立的[硬件状态池][doc:nodes.eos.hardware.hardware-status-pool]。状态读取无需图回传路线。

工作进程默认以 100 Hz 采样，并在每次准入运动后立即采样。图可通过模拟机械臂的高级设置覆盖 10 ms 采样间隔及 50 ms 新鲜度阈值。每个观测携带观测源路径、运行隔离、单调采样时间、序号、按图排列的关节名称和状态。所有者通过只读私有路由公开最新样本；样本过期或无效时阻止新运动，直到有效样本恢复就绪。

## 异步演示执行与监控

EOS 工作进程在按运行 ID 命名的日志中同步记录命令保留后返回接收回执。单一执行线程按序执行已接收命令；结果查询使用事件 ID 取得当前或最终结果。重复事件 ID 不会产生第二次运动。Stop 关闭新准入并等待执行线程退出；进程丢失后的未确认结果保持不确定，不自动重放。机械臂采样线程独立维护最新观测及序号，多个读取者只读取该快照，不驱动采样。详细字段见[机械臂控制契约][doc:interfaces.server.eos.eos-demo-arm-activation]。

<a id="读取器预检设计"></a>

## 读取器预检设计

EOS 公布每个所选二进制文件接受的图版本、注册节点类型与功能。IsOS 使用这些精确观测决定保存的部署能否运行。profile 工具、runtime 与 config server 从同一个注册表取得内建类型 ID。包贡献类型仅通过传给 setup 的已验证 sidecar 加入；二进制探针不宣称包已经安装。

Validate 与 Apply 时，IsOS 固定保存图的修订，验证包锁定与所选二进制文件，根据图节点和边推导所需功能，并直接调用每个二进制文件。它在归属方渲染或进程变化前检查精确身份、类型 ID 与所需功能。Run 与 Restart 再次检查不可变代和所选二进制文件的哈希。Apply 选择新一代。

所有者最多等待两秒，以接收完整原生工作进程 Stop 证明，响应上限为 512 字节。它组装分段读取，并区分否定证明与端点不可用、格式错误、超限或超时。仅有子进程退出或终止不能替代成功证明。

**类型化包命令：** Build 将 Protobuf 类型投影到既有 SDK 描述符注册表；Apply 经真实 Dispatcher part 解析所选控制别名，固定包与类型绑定；Run 验证 owner 特性并在 worker 启动前按相同固定输入解析；Runtime 把声明 JSON 送入既有已准入适配器回调，并组合固定说明与观测可用性。Core 提供通用解析，快照节点拥有投影，EI 拥有任务记录。详见[所属命令契约][doc:sdk.eos.hardware.protobuf-commands]。

**声明状态采样：** 对使用服务的 native v2 执行器，如果命令输入采用 IsOS `1.1` 契约，且至少一个已声明的进程内观测输出直接作为匹配状态池的来源，owner 启动时会启用周期观测。频率来自已 Apply 的节点 `observation.max_rate_hz`，上限为 1000 Hz。仅以 ingest writer 作为池来源不满足此启动条件。使用这条采样路径时，将状态池直接绑定到硬件声明输出；健康就绪本身不证明下游快照已经有样本。Run 后还须检查来源游标推进。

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
  - [硬件工作进程的就绪与关闭](hardware-runtime_cn.md)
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
[doc:design.eos.dispatcher]: <dispatcher_cn.md>
[doc:design.eos.hardware:en]: <../../../../docs/specs/core/eos/hardware.md>
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:interfaces.server.eos.eos-mock-arm-observation]: <../../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-mock-arm-observation>
[doc:interfaces.server.eos.package-observer-runtime]: <../../../api/server/eos_cn.md#doc-interfaces-server-eos-package-observer-runtime>
[doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary]: <../../node/eos/hardware/mock_cn.md#doc-nodes-eos-hardware-eos-mock-arm-hardware-boundary>
[doc:nodes.eos.hardware.hardware-status-pool]: <../../node/eos/hardware/status_cn.md#doc-nodes-eos-hardware-hardware-status-pool>
[doc:project]: <../../../../README_cn.md>
[doc:sdk.eos.hardware.protobuf-commands]: <adapters_cn.md#doc-sdk-eos-hardware-protobuf-commands>
<!-- doc-links:end -->
