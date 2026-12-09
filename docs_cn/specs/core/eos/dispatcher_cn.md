<a id="eos-dispatcher"></a>

# 命令准入与分派

[English][doc:design.eos.dispatcher:en] · [EOS 总览][doc:design.eos]

[硬件设计][doc:design.eos.hardware] · [字段接口][doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary]

## 地址与职责

分发层是独立于 HAL 的 Rust 模块。发现操作读取由已校验节点 profile 构成的注册表快照；运动请求指定一个节点和一个类型化模式。分发层只解析该节点一次，并在交给适配器前检查 profile 声明的能力、实测健康、所需样本新鲜度、命令期限、数值限值及安全状态。适配器是物理操作的最后把关者。导航规划、轨迹生成和逆运动学不在该层。

软件包贡献的节点类型与内置类型使用相同的 Dispatcher 准入规则。仅有软件包安全声明而缺少获准的适配器及 Stop 实现，不能取得执行器路由。

## 独立部件节点

单部件图节点和现有多部件图节点都配置同一个 Rust 准入实现。归一化绑定保留选定硬件、命令输入及 Dispatcher 端口；两种形式之间同一硬件节点也只能有一个所有者。各部件节点拥有独立持久准入状态及局部 Stop，而 EOS 所有者和原生硬件工作进程仍可共用。[内置节点契约][doc:nodes.eos.dispatcher] 定义设置与端口身份。

增量转换位于准入后的释放操作内部，在重复与冲突检测之后执行。它读取 ready 且新鲜的关节样本，应用关节方向配置，并在调用硬件前校验绝对目标。持久签名基于原始输入命令，因此重试已完成增量不会根据更新的观测重新计算另一目标。反馈缺失、健康过期、数值溢出及目标越界均拒绝运动。释放结果不确定时仍按现有日志规则保持抑制。

Linux 上，每个分发子进程通过 `/proc/self/exe` 执行当前 EOS owner 的映像。即使重新构建替换了 owner 的可执行文件路径，后续 Run 仍可创建新的准入工作进程，且子进程协议与正在运行的 owner 保持一致。其他平台使用当前可执行文件路径。这不会在同一 Run 内重启结果不确定的分发进程。

## 命令生命周期

每个命令具有调用方提供的 `command_id` 和单调时钟期限。`Dispatcher::new_durable` 独占打开有界日志目录，在调用适配器前先同步写入带版本的预留记录，再写入 `releasing` 记录。重复 ID 返回已保存结果；相同 ID 对应不同命令时拒绝。重启后，未完成记录转为 `outcome_unknown`，绝不自动再次下发。损坏或过大的记录阻止启动。内存构造函数只用于测试与进程内原型；受管 Rust 运行时使用持久构造函数。释放前日志写入失败则拒绝命令；释放后终态写入失败则保留不确定结果。

急停先锁存进程安全状态，再调用各执行器独立的停止方法。分发层不再跨可能阻塞的适配器调用持有释放锁。适配器必须在物理写入边界锁存停止，使延迟的提交无法在停止后重新执行；CXX mock 实现并测试了该规则。mock 测试证明提交阻塞时停止仍能返回，但真实控制器的停止延迟与独立速度看门狗仍须在切换前测量。读取或样本校验失败会使该节点的 Rust 健康状态降级；只有 `refresh_node` 的有效且新鲜的探测才能清除故障。健康、安全和物理停止错误分别可见。

<a id="r03-执行器受治理准入设计"></a>

## 命令准入与持久身份

<a id="准入与持久身份"></a>

**准入与持久身份：** 每个公开运动入口构造规范命令，包含命令 ID、IsOS 部署 `run_id`、调用方角色、服务端证明的入口、保存图活动修订、精确 primitive／版本及 binding 来源、硬件目标、类型化参数和单独校验的单调截止时间。Dispatcher 在可能物理释放前持久预留此身份。凭据与传输请求 ID 不进入持久签名；角色、范围、入口、运行 ID 及修订进入签名。同一 ID 和规范请求返回已保留状态；修订、角色、binding、目标或参数变化产生冲突且绝不释放。新 IsOS 部署轮换运行 ID 与授权，旧结果不能被当作新运行成功。已释放的 `OUTCOME_UNKNOWN` 对该 ID 是终态，绝不自动重试。

停止记录保留角色、运行 ID、停止种类（`MotionStop`、`RobotStop` 或 `SafetyEstop`）、精确目标、所需修订及恢复标记。Get、Watch 和 Cancel 强制校验日志中的调用方范围与运行。预留后，Dispatcher 检查释放屏障、安全锁存及 inhibit、精确 binding 和适配器类型、活动修订、授权、节点生命周期与新鲜健康、所需类型化观测、有限数值与配置单位，以及剩余截止时间。调用适配器前持久写入 `Releasing`。队列过期或释放前日志失败时，适配器调用数为零。物理释放模糊、终态持久化丢失或 `Releasing` 后崩溃会持久记录为 `OUTCOME_UNKNOWN`，并抑制运动，直至显式停止恢复证明安全状态。传输超时或断开不证明完成或取消。

<a id="验证边界"></a>

**验证边界：**

[冻结用例](../../../../tests/fixtures/r03_admission_revision/cases.json)覆盖受管理修订来源、缺失及过期修订、调用方授权、精确 binding、类型化限制、假时钟健康与截止时间、阻塞队列复查、重复 ID、日志故障、重启、并发 Stop 和旧绕过路径。单元测试使用假时钟及单次调用适配器；集成测试使用真实 Rust listener、私有 socket 和桩适配器。物理控制器去重与所选服务子进程停止／回收时序须单独完成所有者资格验证，不能从这些 mock 推断。

<a id="eos-本地日志"></a><a id="doc-design-eos-dispatcher-eos-local-logs"></a>

## EOS 本地日志

EOS owner 与机械臂工作进程追加到[共享启动日志布局][doc:design.isos.logger]选择的实例诊断文件。IsOS 读取运行状态日志页更新面板。所有者 API 返回生命周期和激活结果；日志记录留在本地。

每条记录包含 UTC RFC 3339 时间戳、小写级别、来源及消息。属于一次运行的记录还包含运行 ID。模拟机械臂来源是 `eos.hardware.mock.arm@aether-v0.2.3`；工作进程系统事件使用 `eos.aether_runtime.worker@aether-v0.2.3`。所有者观察到工作进程丢失时只记录一次，并记录失败的 Run 或 Stop 结果。命令的终态由激活回复证明，不能只依赖日志。

## 路线调度

图契约 · [运行时基础][doc:design.eos.runtime.eos-runtime-foundation]

**传递：** 图连线指定一个生产者输出及消费者输入。IsOS 拥有已保存的 `priority` 和推导得到的 `frequency_hz`；两个端点准入后，EOS 拥有传递。IsOS 从目标实例输入的 `desired_rate_hz.max` 推导连线上限。已注册来源输出的 `frequency_hz` 声明预期生产频率，本身不限制交付。[硬件接口][doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary]定义目标状态字段及界限。

<a id="scheduling-传递算法"></a><a id="传递算法"></a>

**传递算法：** 可选有限正数 `frequency_hz` 从一个传递令牌开始。消耗后须经过正数的单调纳秒才可补充：若 `rate <= 1e9`，比较 `(elapsed_ns as f64) * rate >= 1e9`；`u64` 最大经过时间下乘积仍小于 `1.85e28`。若 `rate > 1e9`，到下一个不同的纳秒刻度才可补充一个。不得计算 `1 / rate` 或将周期转换为整数时长：G06 允许正次正规数和最大有限 `f64`。时钟向后观测不移动上次消耗时间戳。每次消费者尝试（包括失败）都消耗令牌，并以尝试时间重置消耗时间戳；最多存一个令牌，停顿后不突发。缺失字段表示无连线级限速。排队项无令牌时访问增加 `cap_wait_count`，不增加 `gap_count`。生产者自身采样上限和适配器安全边界仍独立生效；只聚合诊断，不逐样本记录。

就绪路线按字节序路由键加权亏额轮询。一个**服务片段**最多访问 64 条不同路线并执行 64 次传递尝试；下一片段从上次访问后方的持久游标继续，预算耗尽不得回到首键。完整一轮是每条就绪路线各访问一次，可以跨多个片段。nice 式 `priority` 在 `[-20,19]` 中，正权重为 `weight = 20 - priority`（`40..1`）。访问时给就绪路线增加 `weight` 单位信用，上限 1024；每单位为 64 KiB 序列化载荷，每次传递成本为 `max(1,ceil(bytes/65536))`，上限 1024。只要仍有信用和片段尝试预算，该路线可连续尝试多项；访问后即使有剩余信用或预算已尽，游标仍前进。未用信用保留到下轮，空队列清除信用。无令牌路线访问一次并增加一次 `cap_wait_count`，不消耗信用，等待下轮。65 或 256 条持续就绪、权重为一且成本一的路线分别在两个或四个片段内全部获得访问；任意正权重下，每个持续就绪路线最多 256 个片段便获得一次访问，因为每个非空片段至少前进一条不同路线。权重为一且载荷最大的路线最多访问 1024 次后积累足够信用；高权重路线可执行更多尝试。图优先级不改变操作系统线程优先级，也不保证实时性。合成 state/event 测试公平性，但不注册新图路线。

Stop首先原子地关闭证据准入并阻止执行中项迟到发布。在清理可能很大的队列或等待任何证据线程之前，运行时调用 Dispatcher `emergency_stop` 停止已准入执行器，并记录停止故障；然后取消排队项。每条路线至多有一个执行中的消费者接受；该操作携带取消令牌，必须在 100 ms 内完成或超期。取消前接受计入传递；取消或超期只计一次取消与间断。代数隔离阻止取消后迟到的发布，包括本会出现在 `VisionService::capture` 中的帧。`queue_depth` 不含执行中项。证据线程加入期限为 1 s；超期是可见停止故障，不能报告为完成。路由检查此本地顺序和计数。外层直接工作进程停止、终止及回收有独立验证；路由检查本身不证明物理安全停止。

100 ms 接受期限适用于使用可取消槽锁的 gate 消费者。相机适配器采集是独立的同步生产者调用，可能阻塞；停机阻止其迟到发布，证据线程最多等待 1 s，若仍阻塞则以失败退出。Rust 无法杀死该阻塞线程，也不能声称它已经加入。现有适配器宿主超时及直接工作进程停止／回收仍属独立的所有者边界。

Gate 消费者先在不修改可见帧槽的情况下准备帧。最终期限与取消检查在调度器锁内完成；同一把锁也用于停机封闭准入，帧槽、传递代数、计数和接受时间戳在该决定中一并提交。停机先封闭调度器，再调用 Dispatcher `emergency_stop`，之后才清理队列；暂停的生产者在封闭后不能再入队。相机采样对每个已准入的有限正数 `max_rate_hz`（包括次正规数）计算饱和 `Duration`，等待时每 100 ms 检查停止。

<a id="scheduling-visionservice-集成位置"></a><a id="visionservice-集成位置"></a>

**VisionService 集成位置：** 旧 `VisionService` 采集宿主已移除。具体图像验证属于 `eos/node/interface/egress/camera_flow.rs`；原生来源回调与媒体传递属于 System 所有者。当前支持的传递与 Stop 边界见[视觉传输][doc:nodes.eos.interface.eosinterfaceegresscameraflowv02]及[池运行时][doc:design.eos.pools]。上述调度不变量不代表已移除采集宿主仍通过资格验证。

<a id="scheduling-诊断与验收"></a><a id="诊断与验收"></a>

**诊断与验收：** 仅限所有者的运行时套接字目标 `route_status` 按键顺序返回已验证 EOS 本地连线声明，不包含载荷。实时路线暴露 QoS、队列深度、传递／等待／丢失计数及最后成功的单调传递时间；本地仅供设计及固定路线的调度字段为 null、`routed:false`，不推断健康；跨 core 声明不返回。IsOS 仍是部署状态权威。测试覆盖精确路线、相似但未路由的类型、假时钟限速（包括极端有限值）和时钟后退、65／256 路线游标进度、最新项替换、FIFO／全局饱和、消费者错误、有界执行中停止与紧急停止顺序，以及连线不能产生第二条执行器路径。[首次使用][doc:eos.first-use.inspect-observation-delivery]说明已实现行为与仍需资格验证的工作。

## 图命令投递

机器人演示将 `robot_command@v0.2` 从 EI 送入 EOS 命令入口，再由普通 `command` 输出边进入 Dispatcher 的 `request`。入口校验并转发封装，不调用 Dispatcher。封装保留目标绑定、命令身份及命令／Stop 操作。Dispatcher 校验归属方分配的自身身份和已选硬件绑定，再将内部准入工作延迟交给归属方，避免同步工作进程回调等待自身归属方而死锁。现有持久化准入与物理释放路径保持权威。配置的部件输出必须匹配硬件输入边，不允许普通软件任意向执行器发布。实际结果由 Dispatcher 的 `receipt` 产生，并通过合格 EOS→EI 反馈边返回。断开入口与 `request` 的边不会产生准入意图。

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
  - [网关传输与请求隔离](gateway_cn.md)
  - [硬件工作进程的就绪与关闭](hardware-runtime_cn.md)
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
[doc:design.eos.dispatcher:en]: <../../../../docs/specs/core/eos/dispatcher.md>
[doc:design.eos.hardware]: <hardware_cn.md>
[doc:design.eos.pools]: <pools_cn.md>
[doc:design.eos.runtime.eos-runtime-foundation]: <hardware-runtime_cn.md#doc-design-eos-runtime-eos-runtime-foundation>
[doc:design.isos.logger]: <../isos/logs_cn.md>
[doc:eos.first-use.inspect-observation-delivery]: <../../../start/cli/eos_cn.md#doc-eos-first-use-inspect-observation-delivery>
[doc:nodes.eos.dispatcher]: <../../node/eos/dispatcher_cn.md>
[doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary]: <../../node/eos/hardware/mock_cn.md#doc-nodes-eos-hardware-eos-mock-arm-hardware-boundary>
[doc:nodes.eos.interface.eosinterfaceegresscameraflowv02]: <../../node/eos/interface/egress_cn.md#doc-nodes-eos-interface-eosinterfaceegresscameraflowv02>
[doc:project]: <../../../../README_cn.md>
<!-- doc-links:end -->
