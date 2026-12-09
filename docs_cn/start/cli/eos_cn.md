# EOS 首次使用

构建 EOS、选择适配器、检查观测并确认 Stop。受管理部署见 [IsOS][doc:isos.first-use]，硬件检查见[贡献指南][doc:contributing]；[服务器][doc:interfaces.servers]和 [SDK][doc:sdk] 定义接口。EOS 使用只读 Apply 投影。独立诊断不授予运行或执行器权限。

<a id="arm64-build"></a>

对于池中的观测，使用[发布来源][doc:interfaces.server.eos.pool-origin]追踪多次交付中的同一份数据，并用返回的游标继续读取目标池。

**支持站立的底盘：** 选择显式提供站立能力的软件包声明，并将真实姿态观测纳入机器人快照。命令投递回执不证明已站立，须等待更新的设备证据。[硬件适配器 SDK][doc:sdk.eos.hardware] 定义联合底盘运动接口。现场看护测试前，遵守所选软件包的姿态转换与 Stop 说明。

## EOS 构建与 ARM64 设置

从仓库根目录构建并检查：

```sh
cargo build -p aether-runtime --bins --lib -p aether-server
cargo test -p aether-runtime --bin aether-profile --bin aether-runtime --test arm_activation
isos tui # 检查已应用的部署。
```

IsOS 使用 `aether-profile` 所有者 socket 进行设置，并以同目录的 `aether-runtime` 二进制文件启动工作进程。在 ARM64 上，使用受支持的 Rust 工具链和 CXX 硬件适配器边界所需的平台 C/C++ 编译器构建 Rust 工作区。运行时可执行文件为 `aether-runtime`、`aether-profile`、`aether-server`；IsOS 将其作为私有归属程序启动。实体适配器在部署前须通过类型化样本、健康、命令边界、取消及 Stop 的硬件集成测试。

## EOS 命令参考

这些是所属进程与工作进程入口，通常由 IsOS 使用已验证投影和启动输入调用，不能替代托管 Apply、Run 或 Stop。与 IsOS CLI 不同，这些二进制使用固定参数形式，不提供通用 `--help` 接口。

| 调用 | 用途 |
| --- | --- |
| `aether-profile --capabilities`; `aether-server --capabilities` | 输出支持的版本与功能。 |
| `aether-profile catalog` | 输出合并后的节点、数据类型、适配器与路由目录。 |
| `aether-profile validate --file <graph>` | 验证仅含 EOS 的图，不启动工作进程。 |
| `aether-profile setup --json` | 从标准输入读取一次性设置请求并返回 JSON 回复。 |
| `aether-profile owner --socket <absolute-path>` | 提供持久的私有所属进程套接字服务。 |
| `aether-runtime dispatcher-worker` | 内部 Dispatcher 子进程；从标准输入接收所属进程提供的配置。 |
| `aether-runtime --probe-adapter <absolute-library>` | 在隔离进程中探测原生适配器 ABI。 |
| `aether-runtime --native-graph <socket> <run-id> <revision>` | 内部原生图工作进程；从标准输入读取配置。 |
| `aether-runtime --serve <socket> --run-id <id> --revision <sha256> --joint-limit <rad> --source-node <path> --observer-node <path> --observation-source-node <path> --joint-names <csv> --sample-interval-ms <ms> --freshness-timeout-ms <ms> [--admission-token <token>]` | 内部模拟机械臂工作进程；参数必须按此顺序提供。 |
| `aether-server --profile <file> --catalog-listen <address>` | 在回环地址提供仅设置目录服务。 |
| `aether-server --socket <path> --listen <address> [--run-id <id>] [--profile <file> --catalog-listen <address>]` | 提供运行时桥接，可附带设置目录。 |

`aether-profile` 接受可重复的 `--node-types <sidecar>` 贡献。`owner` 还接受可重复的 `--adapter-library <family=path@sha256>` 和一个 `--package-process <file>`；其他操作拒绝后两项。`aether-server` 也接受可重复的 `--node-types <sidecar>`；`--profile` 与 `--catalog-listen` 必须同时提供。桥接与目录监听器必须使用回环地址；省略 `--run-id` 时生成本地运行标识。[EOS 服务契约][doc:interfaces.server.eos]定义请求结构、准入和生命周期；私有套接字与准入令牌应留在所属部署内。

<a id="configure-eos"></a>

## EOS 适配器与技能

Rust 软件节点见[单文件节点编写][doc:sdk.eos]。C++ 软件节点使用[软件包脚手架][doc:sdk.package.scaffolds]及[原生 v1 封装][doc:sdk.native]。再执行经过验证的软件包及 Apply 流程。池和执行器仍须遵守现有所有者准入要求。

对于 EOS 软件包适配器，在 IsOS 图中选择其精确固定版本、声明的资源 ID 和所属核心提供的选项。EOS 通过与内置适配器相同的[硬件接口][doc:nodes.eos.hardware.hardwaremock-group]验证系列、设备身份、命令端口和 Stop 能力。IsOS 在 Apply 时渲染仅含 EOS 的投影；EOS 只读已应用图。对于已打包的 Rust 技能，通过 EOS 进程节点的 `settings.skill_executables` 选择已验证的 `.skill` 可执行文件；编写方式见 [SDK][doc:sdk]。IsOS 检查精确字节；EOS 在受限工作进程中执行，并通过 Dispatcher 代理原语调用。参见 [Rust 技能编写指南][doc:sdk.eos.rust-skill-executable-contract]。

<a id="debug-eos"></a>

## 配置独立部件

为每个独立控制的硬件部件，从节点库添加 `eos.dispatcher.parts.part@v0.2`。在节点卡片选择同一 EOS 实例的硬件及其已声明命令输入，卡片会在草稿中建立硬件绑定。direct 模式使用硬件已有命令表示；delta 模式用于支持关节位置反馈的硬件。首个增量实现支持内置模拟机械臂。控制器正方向与模拟关节约定不同时可配置关节方向。精确设置、默认值与限值见[部件节点参考][doc:nodes.eos.dispatcher]。

内置演示在 direct 模式将关节位置技能输出连接到部件命令输入。其他生产者路线需要明确运行时支持，端口类型匹配本身不会启用软件包命令生产者。修改硬件或输入模式可能移除不兼容的输入连线；检查结果后保存、Validate、Apply，再 Run。输出位置的演示技能不能在未修改输出契约时连接 delta 输入。仅使用 API 的部件可以不连接图输入，所有者命令仍须指定准确的 Dispatcher 身份与命令端口。现有多部件节点可在同一图中保留，但硬件所有权不得重叠。使用局部 Dispatcher Stop 停止选定部件，或使用普通生命周期停止整个部署。

## EOS 检查、故障与 Stop

检查活动图修订与所有者状态：

```sh
isos status --json
```

对于起始图，EOS 有一个持久的 `aether-profile` 所有者及一个 `aether-runtime` 机械臂工作进程。受管 EOS 在 [IsOS 启动策略][doc:isos.first-use]选择的具体目录写入 `eos-<instance>.log` 及其 JSONL 配套文件。独立 EOS 安全追加到 `data/log/eos.log` 和 `eos.jsonl`。路径解析到所选根数据目录，从组件目录启动不会创建嵌套数据树；绝对路径 `ISOS_LOG_DIR` 可选择其他目录，已解析的 `EOS_LOG_STEM` 区分 owner 实例。IsOS 通过私有所有者日志接口获取有界记录，并保存到持久 EOS 日志池供日志面板读取。所有者回复传递 Run、Status、激活和 Stop 结果。每条 JSONL 记录包含 UTC `timestamp`、小写 `level`、`source`、`event_code` 和 `message`；来源包括 `eos.aether_profile.owner@aether-v0.2.3`、`eos.aether_runtime.worker@aether-v0.2.3` 及 `eos.hardware.mock.arm@aether-v0.2.3`。应比较同一次运行的状态与日志；单条日志不能证明就绪。

> **提示：** **Activate** 失败时，先比较事件 ID、运行修订与所有者状态。过时身份在移动前被拒绝。

| 错误 | 检查或恢复 |
| --- | --- |
| `invalid_eos_graph` | 补全图中所需链或连线，再次 Apply。 |
| `joint_limit` | 检查下一个绝对目标是否超过模拟机械臂配置限值或 ±3.14 rad。 |
| `outcome_unknown` | 工作进程可能已经执行动作；查询同一事件，不能以新事件 ID 自动重试。 |

成功结果返回六个以弧度计的模拟关节位置。不同的已接受激活根据当前快照计算连续的绝对目标；重复同一事件 ID 不会再次移动。EOS 独立于 UI 读取者采样模拟机械臂，并通过运行期状态池提供最新观测。精确值由[机械臂控制][doc:interfaces.server.eos.eos-demo-arm-activation]和[机械臂监控][doc:interfaces.server.eos.eos-mock-arm-observation]契约定义。

> **提示：** 私有所有者连接超时时，先检查所有者健康状态及匹配的运行身份。请求尚未收全的客户端不会占住生命周期处理器，连接队列满时按[所有者传输限制][doc:interfaces.server.eos.eos-owner-lifecycle]及时失败。命令回复丢失后仍须查询结果，不能重放可能已经准入的运动。

普通受管 Stop 使用 `isos deployment stop`，随后检查 `isos status --json`。EOS 关闭准入、等待工作进程退出，并为匹配的运行 ID 与修订提供终态证据；已失败的子进程仍会被回收。超时、断连、取消或未经确认的 Stop 都使物理结果保持未知，直到 EOS 提供终态结果。仅在先前的所有者运行停止后再次 Run。`isos stop` 是独立的工作区紧急停止命令。模拟机械臂不连接实体硬件。

<a id="scheduling-检查-eos-证据连线"></a><a id="doc-eos-first-use-inspect-observation-delivery"></a>

## 检查观测交付

1. 安装相机软件包，在图中连接帧输出和 Vision 输入。
2. 验证并 Apply 图，然后启动部署以检查相机健康与帧交付。
3. 在停止前检查当前运行的 `route_status`，随后通过 IsOS 查看 Stop 状态。

IsOS 负责图准入和 Apply。EOS 准入已声明的相机帧 → `eos.interface.egress.camera_flow@v0.2` 路线。仅限所有者的套接字提供当前运行时代的 `route_status`。

安装并验证相机软件包，在 IsOS 图中选择其帧输出与 Vision 出站输入，然后按[快速入门][doc:isos.first-use]校验并应用。相机输出可声明官方 `frequency_hz`；Vision 输入可用 `desired_rate_hz.max` 声明交付上限。原生 Vision 采集优先使用节点声明的 `settings.capture_frequency_hz` 值或注册默认值；没有此设置声明的节点类型使用旧的 `node.adapter.settings.frequency_hz`，范围为 `(0, 1000]` Hz。软件包输出端口的官方频率本身不会调度采集。优先级详见[采集设置][doc:nodes.eos.interface]。图作者设置的边 `frequency_hz` 会被拒绝。Apply 成功表示声明已准入；Run 时再检查相机健康和帧交付。

检查过载时，在同一个运行时代比较 `delivered_count`、`cap_wait_count`、`replaced_count`、`overflow_count`、`consumer_error_count`、`cancelled_count` 和 `gap_count`。限速可能增加等待但不造成丢失。新图像替换保留图像会增加替换及间断计数。停止时关闭证据准入，在等待证据线程前调用 Dispatcher 紧急停止，并取消排队证据、记录间断。停机期间及结束后所有者套接字不再提供 `route_status`；停止前检查计数，之后使用 IsOS 状态和运行事件。命令结果、健康和停止由原有所有者负责，不进入这些队列。用 IsOS 的当前运行日志找到首个就绪或故障事件，再与所有者状态关联；不能从路线行推断健康。运行时重启后计数重置；即使投影摘要不变，也须用 IsOS 运行及进程身份区分不同代。

> **提示：** 若路线为 `not_routed`，按[契约][doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary]检查精确的源和目标类型 ID、端口、数据类型及传输。相似或贡献类型不会自动获得传递。缺少已编译端点或实时路线过多导致启动被拒绝时，查看 IsOS 的所有者故障报告，改图期间保持已保存字节不变。[调度设计][doc:design.eos.dispatcher]解释有界队列和公平性规则。

声明的激活边缺失时，模拟机械臂工作进程仍可提供观测。Run 时所有者记录命令链与观测链的绑定是否完整；相应链断开时，它会在联系工作进程前拒绝激活或监控读取。已应用图保持只读；重新连接须再次 Apply 和 Run。

## 将观测写入池

在选定 EOS 实例添加 `eos.pool.ingest.writer@v0.2`，将硬件或处理输出连接到 `data` 输入。节点卡片派生精确类型，并支持创建或选择目标池。保存、Validate、Apply 后 Run。采集频率仍设置在硬件适配器；写入器处理到达数据，读取不会触发采集。为读取绑定匹配的消费者或导出节点；兼容机械臂监视器仍为机械臂专用。

较大图像可在写入器卡片打开“样本与内存预算”，配置有限的最大样本、池容量及 EOS 总预算；必要时增加匹配读取者的借用／副本授权。1920×1080 RGB8 原始约 5.93 MiB，base64 约 7.91 MiB（未计 JSON 元数据）；4K 编码约需 32 MiB，8K 约需 127 MiB。还须为元数据、暂存、最新、固定／历史代次及完整所有者／工作进程计划留出空间。超过 20 MiB 图像建议值会显示警告，不因固定分辨率拒绝；Apply 仍拒绝授权或总预算不足。采集、编解码及传输支持单独校验。见[写入器参考][doc:nodes.eos.pool]及[池预算][doc:sdk.eos.pools]。

对于已验证的二进制相机／处理包，选择其声明的 `isos_node_v3` 实现，并将来源接入同一个 writer。处理节点通过复制的图像池资源绑定，选择 latest／newer。样本限制应覆盖原始图像字节和数据包元数据；JSON 快照／导出客户端仍需要 base64 转换工作区。v3 相机／软件节点没有运动权限。见[媒体 ABI][doc:sdk.native.binary-media-abi-v3]与[资源预算][doc:sdk.eos.pools.binary-image-resources]。

新软件节点参见[单文件节点编写][doc:sdk.eos]，再遵循普通包验证与 Apply 流程。池和执行器需求仍须通过现有所有者准入。

**新增或更新包动作：** 遵循 [Proto payload 生命周期][doc:sdk.node.protobuf]和[命令注册][doc:sdk.eos.hardware.protobuf-commands]。

1. 构建并验证包含生成描述符的适配器包。按软件包资格与发布流程完成后，才能视为正式发行版。
2. 安装并选择精确发行版，配置 Dispatcher 和快照绑定，保存图后 Check。独立的软件包配置检查见[软件包配置][doc:packages.configure-and-compose]。
3. Apply 已检查的选择后 Run。提交任务前，检查所有者就绪状态及所选能力的可用性。
4. 检查同一次 Run 的命令结果和所需效果证据，然后通过普通部署生命周期确认 Stop。

修改声明需要对应的新产物与部署选择。重启加载已应用描述符，不会根据本地 Proto 编辑重新生成。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [IsOS 命令行指南][doc:isos.commands]

**深入阅读：**

- [EOS 源码][doc:eos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：start/cli</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [IsOS 命令参考](commands_cn.md)
  - [CLI 配置与本地文件](configuration_cn.md)
  - [通过 CLI 调试节点](debug_cn.md)
  - [EI 首次使用](ei_cn.md)
  - [MuJoCo 视觉模型演示](mujoco_cn.md)
  - [IsOS 软件包管理器](packages_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing]: <../../contributing_cn.md>
[doc:design.eos.dispatcher]: <../../specs/core/eos/dispatcher_cn.md>
[doc:eos]: <../../../eos/README_cn.md>
[doc:interfaces.server.eos]: <../../api/server/eos_cn.md>
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:interfaces.server.eos.eos-mock-arm-observation]: <../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-mock-arm-observation>
[doc:interfaces.server.eos.eos-owner-lifecycle]: <../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-owner-lifecycle>
[doc:interfaces.server.eos.pool-origin]: <../../api/server/eos_cn.md#doc-interfaces-server-eos-pool-origin>
[doc:interfaces.servers]: <../../api/server_cn.md>
[doc:isos.commands]: <../cli_cn.md>
[doc:isos.first-use]: <../../start_cn.md>
[doc:nodes.eos.dispatcher]: <../../specs/node/eos/dispatcher_cn.md>
[doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary]: <../../specs/node/eos/hardware/mock_cn.md#doc-nodes-eos-hardware-eos-mock-arm-hardware-boundary>
[doc:nodes.eos.hardware.hardwaremock-group]: <../../specs/node/eos/hardware/mock_cn.md#doc-nodes-eos-hardware-hardwaremock-group>
[doc:nodes.eos.interface]: <../../specs/node/eos/interface_cn.md>
[doc:nodes.eos.pool]: <../../specs/node/eos/pool_cn.md>
[doc:packages.configure-and-compose]: <packages_cn.md#doc-packages-configure-and-compose>
[doc:project]: <../../../README_cn.md>
[doc:sdk]: <../../api/node/authoring_cn.md>
[doc:sdk.eos]: <../../specs/core/eos/node-sdk_cn.md>
[doc:sdk.eos.hardware]: <../../specs/core/eos/adapters_cn.md>
[doc:sdk.eos.hardware.protobuf-commands]: <../../specs/core/eos/adapters_cn.md#doc-sdk-eos-hardware-protobuf-commands>
[doc:sdk.eos.pools]: <../../specs/core/eos/pool-sdk_cn.md>
[doc:sdk.eos.pools.binary-image-resources]: <../../specs/core/eos/pool-sdk_cn.md#doc-sdk-eos-pools-binary-image-resources>
[doc:sdk.eos.rust-skill-executable-contract]: <../../specs/core/eos/node-sdk_cn.md#doc-sdk-eos-rust-skill-executable-contract>
[doc:sdk.native]: <../../api/node/native_cn.md>
[doc:sdk.native.binary-media-abi-v3]: <../../api/node/native_cn.md#doc-sdk-native-binary-media-abi-v3>
[doc:sdk.node.protobuf]: <../../api/node/protobuf_cn.md>
[doc:sdk.package.scaffolds]: <../../api/package/scaffolds_cn.md>
<!-- doc-links:end -->
