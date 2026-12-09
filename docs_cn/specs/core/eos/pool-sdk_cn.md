# EOS 池资源与导出节点

[English][doc:sdk.eos.pools:en] · [EOS 节点][doc:nodes.eos] · [核心存储与租约][doc:design.eos.pools] · [保存图][doc:sdk.node]

EOS 池是运行范围内的类型化资源。内部 EOS 节点由宿主注入资源绑定，不需要读取节点或订阅边。`pool` 节点层提供明确的类型化导出输出，供另一节点传输或核心获取样本。池不授予执行器命令权限。源节点拥有采集和处理，核心负责准入、不可变存储、生命周期及访问。

私有读取返回的样本同时提供[发布来源][doc:interfaces.server.eos.pool-origin]和目标池游标。

## 声明与归属

保存图 `0.2.1` 允许在 `eos_instances` 项中添加可选 `pools` 和 `pool_budget_bytes`。编辑及 Apply 保留这些字段；EOS 只收到自身池，生产者路径投影为归属服务本地路径。其他核心不能声明 EOS `resources` 访问。这些声明参与图修订哈希；不准入运行时创建池或替换模式。

池键是最长 48 字符的规范标识。每池选择一个精确生产节点／输出及注册类型。多个池可用不同获准保留策略引用同一来源；即使兼容发布共用不可变物理存储，各自逻辑容量预留仍分别记账。多个传感器不会覆盖单个全局视觉或点云资源。

| 池字段 | 类型／单位 | 验证及缺省行为 |
| --- | --- | --- |
| `kind` | 枚举／— | 必需，`status`、`vision`、`point_cloud` 或 `custom`。 |
| `source_node` | 字符串／节点身份 | 同一 EOS 实例内已存在生产者；保存五段路径，归属投影四段路径。 |
| `source_port` | 字符串／端口身份 | 必需的声明输出；拒绝命令及不透明数据类别。 |
| `type_id` | 字符串／精确类型 | 必需，与输出注册类型相同。视觉为 `image_frame@v0.2`，状态接受已注册 observation/state 类型，点云为 `point_cloud@v0.2`；自定义保留精确注册模式。 |
| `max_sample_bytes` | 整数／字节 | 必需正数，须在配置的 EOS 预算及平台分配范围内。非图像类型不能超过注册描述符上限；`image_frame@v0.2` 可明确超过建议的 20 MiB。没有固定 64 MiB 或分辨率上限。 |
| `capacity_bytes` | 整数／字节 | 必需的平台安全正数，须在配置的 EOS 预算内；覆盖编译后的暂存、最新、历史及固定数据额度。 |
| `max_age_ms` | 整数／毫秒 | 1–60000，默认 1000；最大接收年龄，消费者可收紧。 |
| `require_source_age` | 布尔／— | 默认 false；为 true 时拒绝未知测量年龄。接收新鲜度不能证明源测量新鲜度。 |
| `history.max_samples` | 整数／样本 | 0–4096，默认 0；零表示不保留历史。 |
| `history.max_bytes` | 整数／字节 | 默认 0；启用历史时至少容纳一个最大样本，并同时遵守数量／字节／年龄上限。按预留物理槽位计费，小载荷也不例外；历史读取的字节上限按实际交付载荷计算。 |
| `history.max_age_ms` | 整数／毫秒 | 默认 0；启用历史时须为正数，最多 60000。 |
| `pool_budget_bytes` | 整数／字节 | EOS 实例字段，须为平台分配范围内的正数，默认 1 GiB。完整编译计划必须符合此配置上限，包含显式及兼容存储、规范缓存、副本、记账及有界所有者回复工作区；不施加固定 1 GiB 最大值，以受检算术拒绝溢出。 |

图像的来源／写入器／导出规范上限取默认建议值与该直通路线已准入池／来源观测需求的最大值。较窄的目标池仍独立执行自己的样本上限。较大帧还需要足够的读取借用／副本授权与池容量；仅增加总内存不会提高每项授权。节点卡片提供样本字节、池容量及 EOS 总预算，超过建议值时显示警告。Apply 与 Run 执行编译后的完整总额，警告不授权无界分配。

类型及编解码器来自经验证的注册表。自定义池目前支持严格 `json_v1`／`application/json` 描述，要求有界载荷、对象模式、必需字段及拒绝未知字段。描述符本身不提供传感器或处理实现。二进制自定义编解码器及 GPU 内存需另行验证。

## 节点资源绑定

EOS 节点可在普通 `inputs` 和 `settings` 旁声明 `resources`。资源名选择获准池，并匹配精确资源要求或兼容类型化输入，不能同时存在同名图输入。来源发布独立于消费者，读取不会触发采集。

自动历史调度仅对旧 JSON 来源的池导出节点获资格。来源链包含 ABI3 二进制媒体（包括经直通写入器或导出转发）的图像导出仅支持 latest／newer；Apply 拒绝其自动 history 选择。标量推理与原生输入回调支持 latest／newer 调度，Apply 拒绝其明确自动历史配置；私有有界历史检查仍可使用同一资源授权。

## 导出到 EI

四个视觉推理节点具有可选 `frame` 资源要求。没有已编写帧边或明确资源时，Apply 自动绑定唯一兼容的已声明图像池；多个候选因歧义拒绝。没有声明池时保留现有请求／边驱动行为。池导出节点必须绑定 `data`，自定义类型化导出贡献采用相同规则。

| 绑定字段 | 类型／单位 | 验证及缺省行为 |
| --- | --- | --- |
| `pool` | 字符串／本地池身份 | 必需，同一 EOS 实例内的池。 |
| `access` | 枚举／— | `auto`（默认）、`borrow` 或 `copy`；不支持的明确借用在执行前拒绝。自动模式使用宿主支持的模式；当前原生／JSON 推理回调使用复制。 |
| `selection` | 枚举／— | `latest`（默认）、`newer` 或 `history` 自动调度策略；历史读取需要已保留历史。私有明确读取可在同一资源授权及边界内使用全部三种方法。 |
| `max_age_ms` | 整数／毫秒 | 正数且不超过池策略，默认 1000；自动绑定收紧到来源策略。 |
| `lease_ms` | 整数／毫秒 | 1–60000，默认 100；借用最长生命周期，与任务耗时及样本年龄分离。 |
| `release_grace_ms` | 整数／毫秒 | 0–60000，默认 100；升级监管恢复前的取消宽限。 |
| `timeout_ms` | 整数／毫秒 | 0–60000，默认 0；有限等待额度，不承诺硬实时调度。 |
| `max_handles` | 整数／句柄 | 1–64，默认 1；获准借用句柄额度。 |
| `max_borrowed_bytes` | 整数／字节 | 默认 24 MiB，至少容纳选定最大样本；自动绑定按来源大小配置。 |
| `max_copy_bytes` | 整数／字节 | 默认 24 MiB；目标／副本预留，包含获准宿主处理需求。 |
| `max_copy_handles` | 整数／句柄 | 1–4096，默认 1；独立限制自有副本数量。历史批次需足够句柄及字节。 |
| `max_tasks` | 整数／任务 | 1–64，默认 1；有界活动工作额度。 |
| `max_waiters` | 整数／等待者 | 0–64，默认 1；有界异步等待注册。 |
| `max_rate_hz` | 数值／Hz | 可选，有限正数，最多 1000；不设置则不增加消费者上限，不改变来源采集频率。 |

节点具有多个绑定时，字节、句柄及等待者预留合并为节点级额度；任务数量、租约时长及释放宽限采用最严格绑定。选择、频率和新鲜度仍针对所选资源。节点因此只有一个有界执行预算，而非每个绑定各自增加无限工作预算。

Apply 解析身份、兼容类型、授权、依赖及循环、访问支持、源年龄策略及完整预算。缺失生产者、歧义来源、错误类型、不支持借用或预留不足在 Apply 拒绝。Run 从精确应用字节重新编译相同计划。

## 通用池写入器

`eos.pool.ingest.writer@v0.2` 有一个图连接的 `data` 输入及同类型 `data` 输出。Apply 从同一 EOS 实例中恰好一个已注册进程内 image、observation、state 或 event 来源派生完整描述符。command、opaque、多义输入及环路均拒绝。设置为空，不选择固定硬件，也不绑定写入器读取资源。目标池通过普通 `source_node`／`source_port` 声明选择写入器输出，仍校验池 kind 和精确类型；现有机械臂状态导出保持原类型。

宿主执行写入器，无需库或独立节点进程，保留源时间戳及原始接收年龄，来源故障使下游池失效。拒绝 API 直接注入写入器。游标标识配置的写入器及池代次，不额外暴露原始硬件代次。见[内置行为][doc:nodes.eos.pool]及[运行时限制][doc:design.eos.pools]。

## 导出节点

| 类型 ID | 必需资源 | 输出 | 执行 |
| --- | --- | --- | --- |
| `eos.pool.vision.export@v0.2` | `data`：`image_frame@v0.2` | `data`：同图像类型，图像类别 | 内建宿主导出。 |
| `eos.pool.status.export@v0.2` | `data`：`arm_monitor_state@v0.2` | `data`：同臂类型，观测类别 | 内建宿主导出。 |
| `eos.pool.point_cloud.export@v0.2` | `data`：`point_cloud@v0.2` | `data`：同点云类型，观测类别 | 内建宿主导出。 |

保存位置为 `eos/<instance>/pool/<kind>/<id>`。内建导出节点没有设置或图输入。输出为进程内事件，携带精确 EOS 类型契约及版本 `0.2`；跨核心仍需声明兼容出口／桥接。类型化导出不是通用未认证 HTTP 池端点，只开放声明输出及获准传输。现有 `camera_flow` 和 `hardware.status.pool` 身份保持兼容。IsOS starter 专用的机械臂监视器继续使用 `hardware.status.pool`；其端点不是通用状态导出监视器。新的状态导出面向兼容且已准入的类型化图路由。

经验证软件包可贡献 `eos.pool.custom.<name>@v0.2`，其 `implementation` 为 `{"kind":"host_pool","interface":"pool_export","version":"1"}`。它必须是内部软件节点，没有设置、输入、桥接、库或 ABI，恰好一个获准非命令类型的 `data` 输出。EOS 执行通用宿主导出，包提供精确模式／描述而非在代理中执行任意代码。不支持的标记组合拒绝，正常包契约继续验证选定精确包及贡献。

借用与复制不改变输出语义。样本字段保留生产者领域载荷，运行／来源／代次元数据属于宿主信封。中继不进行转换、过滤、坐标变换或推理。

## 点云载荷

精确字段与范围见[共享点云类型][doc:types.hardware]。

## 生命周期与失败

选择支持最新值、游标更新及有界历史。[读取 API 返回的游标][doc:interfaces.server.eos.pool-origin]绑定池、代理代次、生产者纪元和发布序列。明确报告缺口，来源重启后必须获取新游标。池内容易失，不提供无损事件日志。

获资格的短宿主操作可借用不可变样本，长操作及当前原生 ABI 回调使用自有副本。自动历史读取默认复制；明确且获资格的 `borrow` 会保留整个有界批次，句柄与字节额度须覆盖全部样本。私有历史检查始终复制。借用不能仅因到期被覆盖或回收。到期禁用新获取，取消／拒绝工作，并在支持时触发有界监管恢复；映射在实际释放／销毁证明前保持记账。核心所有权和强制机制见[池设计][doc:design.eos.pools]。

过期、无效、不可用、取消、超时、来源变化及耗尽均不能伪造数据。Stop 取消等待、封闭发布并拒绝迟到结果。池健康和读取权限不能准入命令或解除急停禁止。

Apply 仅在绑定的来源池声明 `max_sample_bytes` 不超过 32768 字节时准入池导出到 EI 的路由。该限制为身份、路径和请求字段预留空间，以满足 EI 现有的 64 KiB 输入传输上限。限制适用于所有数据类别；小图像样本仍可准入，更大的图像使用 Vision 传输路由。

跨 EI 导出支持 `latest` 和 `newer` 选择。所有者通过一个有界共享 IO 槽转发最新的导出值；中间值可能被丢弃，不保证恰好一次交付。在跨该传输的有界历史排空获得验证之前，自动 `history` 导出到 EI 的路由会在 Apply 时拒绝。EOS 内部的历史导出和有界私有历史读取仍然受支持。

<a id="doc-sdk-eos-pools-binary-image-resources"></a>

## 二进制图像资源

EOS 原生 `isos_node_v3` 图像生产者与消费者使用[二进制媒体 ABI][doc:sdk.native.binary-media-abi-v3]。注册类型仍为 `image_frame@v0.2`；私有进程内载体将有界 JSON 元数据与原始图像字节分开。池样本与输出限制覆盖完整宿主数据包，包括头部和元数据。RGB8 应在宽 × 高 × 3 之上预留余量，仅配置原始字节数不足。此实现不提供通用二进制自定义编解码、GPU 句柄或远程传输。

未获借用资格的原生消费者使用 `copy`。每个 v3 节点同时执行一个回调，最多保留一个活动输入和一个有界完成结果，空闲时才获取更新代次。latest／newer 允许跳过中间代次；慢消费者的回调时长不会阻塞另一个 v3 消费者。来源频率与消费者 `max_rate_hz` 分别生效。原有 v1／v2 回调保持既有执行方式。

私有副本存储可为每个节点保留一个已释放的分配用于复用。活动副本加缓存容量仍在既有节点复制额度内；其他预留将超额时先淘汰缓存。代理在活动 `copy_bytes` 之外报告 `copy_buffer_allocations`、`reused_copy_buffers` 和 `cached_copy_bytes`。游标未变化时在复制前拒绝。原生插件仍收到私有副本，不能保留回调指针。

JSON 消费者与私有快照在兼容边界构造注册类型的 base64 载荷，需要额外副本和工作区。JSON 生产者也可通过复制的池资源向 v3 消费者供数；转换在回调完成前持续记账。自动宿主兼容额度预留样本上限的六倍加 64 KiB；明确额度必须覆盖实际转换与元数据工作。Apply 另为每条 v3 执行通道预留 6 MiB 栈和有界宿主元数据工作区；不包含插件代码的任意内部内存分配。

Stop 在关闭执行通道前封闭池发布与获取。进程内已运行回调不能被强制中断。宿主为每条通道最多等待 100 ms；仍有回调时 Stop 保持不确定，动态库保持加载直到回调返回。迟到输出会被丢弃。所有者进程监管仍负责确认工作进程最终清理。

## 组合状态接口

使用 [`eos.interface.egress.status_snapshot@v0.2`][doc:nodes.eos.interface.statussnapshot-combined-robot-status] 将多个状态资源暴露为一个有界 `robot_snapshot@v0.1` 输出。Core 组合完整异构载荷，保留各源游标和时钟，并记录不可用成员，不制造数值。预热成员、截止时间及逐资源新鲜度均显式指定。接口在编译池预算中额外预留 192 KiB 工作区和一个复制句柄；返回前释放所有短暂源句柄。这是最新值向量，不能保证同步批次。`joint_channels@v0.1` 用于实际测量的移动关节（`m`）与旋转关节（`rad`），无需把躯干或头部关节错误标记为夹爪。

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
  - [硬件适配器选择与采样](hardware_cn.md)
  - [EOS 直接调用节点库](library_cn.md)
  - [硬件节点发现与构造](node-host_cn.md)
  - [EOS 节点与技能 SDK](node-sdk_cn.md)
  - [观测存储、租约与新鲜度](pools_cn.md)
  - [推理请求与取消](providers_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.eos]: <../eos_cn.md>
[doc:design.eos.pools]: <pools_cn.md>
[doc:interfaces.server.eos.pool-origin]: <../../../api/server/eos_cn.md#doc-interfaces-server-eos-pool-origin>
[doc:nodes.eos]: <../../node/eos_cn.md>
[doc:nodes.eos.interface.statussnapshot-combined-robot-status]: <../../node/eos/interface/egress_cn.md#doc-nodes-eos-interface-statussnapshot-combined-robot-status>
[doc:nodes.eos.pool]: <../../node/eos/pool_cn.md>
[doc:project]: <../../../../README_cn.md>
[doc:sdk.eos.pools:en]: <../../../../docs/specs/core/eos/pool-sdk.md>
[doc:sdk.native.binary-media-abi-v3]: <../../../api/node/native_cn.md#doc-sdk-native-binary-media-abi-v3>
[doc:sdk.node]: <../../../api/node_cn.md>
[doc:types.hardware]: <../../../api/type/hardware_cn.md>
<!-- doc-links:end -->
