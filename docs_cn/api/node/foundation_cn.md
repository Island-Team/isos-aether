# IsOS 共享基础

[SDK 概览][doc:sdk] · [CPU bridge][doc:sdk.infra] · [日志聚合][doc:design.isos.logger] · [English][doc:sdk.foundation:en]

`isos-foundation` 拥有 IsOS 管理器、EI 和 EOS 共用的 Rust 原语：时钟与时钟域身份、有界诊断记录及本地写入器、有界 I/O、Unix 交换、CPU 共享内存和会话帧。Python `isos_foundation` 包通过同一原生库调用时间、记录处理和仿真时钟对齐。它是各进程中的库，不是第四个 owner、全局时钟守护进程，也不要求本地日志经过管理器。

所属 owner 仍拥有准入、生命周期事件、资源预算、认证策略、节点行为及 Stop 证明。原生节点[插件 ABI][doc:sdk.native] 是另一接口；加载基础库不会注册图端口或授予硬件权限。`isos-infra` 保留给 ML 基础设施，不再拥有这些通用原语；此预留不提供已实现的 ML 服务。

图与发布引用见[部署与数据追踪架构][doc:system.overview.time-trace]，受管 `run_id` 的格式见[管理器部署标识][doc:design.isos.runtime.deployment-id]。

共享 Rust 构建在 JSON 编码和解码时保留有限的 binary64 值。类型化观测经过归属方与管理器的多次传输后，以 `f64` 表示的数值保持一致。

## 选择共享接口

| 任务 | 接口及归属 |
| --- | --- |
| 读取本地时间或格式化 UTC | 下述 Rust `time` 和 Python 时钟门面 |
| 规范化、脱敏、渲染或写入诊断记录 | 下述 Rust `logging` 和 Python 日志门面 |
| 在一个时钟纪元内估计仿真时间 | 下述 Rust 时钟对齐器和原生对齐操作 |
| 使用有界 Unix HTTP、CPU 内存或 owner 数据会话 | [CPU bridge 契约][doc:sdk.infra] |
| 选择日志目录、保留事件、owner 就绪或 Stop 结果 | 所属运行时及[日志收集器][doc:design.isos.logger] |

## 共享索引身份

`identity` 为 IsOS、EI 和 EOS 的新操作／关联身份提供同一不透明表示。值是一个 ASCII 字符串：`id1_<root>` 后接零至四段 `_<index>`。root 恰为操作系统 128 位随机数据编码的 32 个小写十六进制字符；index 为规范正十进制 `u32`（1–4294967295，无前导零）。完整值最多 64 字节；深度或字节上限超限即拒绝，不截断祖先链，也不把它替换成哈希。

| 值 | 含义 |
| --- | --- |
| `id1_0123456789abcdef0123456789abcdef` | 根作用域；此 root 仅为夹具 |
| `id1_0123456789abcdef0123456789abcdef_1` | 显式分配的第一个子身份 |
| `id1_0123456789abcdef0123456789abcdef_1_2` | 已委派作用域下的第二个子身份 |

索引仅表达分配作用域内的稳定祖先关系与顺序，不表达墙钟、执行结果、设备身份或全局执行顺序。状态、时间戳、单位与错误仍属于各自载荷。每个父作用域由一个 owner 分配索引，再向其他进程委派不同子作用域；EI／EOS 在同一收到的父身份下各自从 1 计数会冲突。确定性的 `child(1)` 本身不是唯一分配器。祖先比较按完整解析段进行，子身份 1 不是子身份 10 的祖先。

Rust 和 Python 调用同一原生解析／生成机制。根生成目前使用 Linux 非阻塞 getrandom；其他目标显式拒绝生成，但解析与祖先操作仍可用。操作系统随机源不可用时根分配失败，不回退到 PID、时钟或 Python UUID。本地分配器检查索引并拒绝耗尽。调用方在可能释放命令前保留生成的请求／命令身份，相同重试复用该身份；不能通过生成新身份重放结果不确定的动作。身份无需分配服务器，命令或 Stop 路径也不往返日志收集器。

**兼容性。** 已准入的关联和命令标识保留原值。操作员和机器人命令的版本化接口使用 `event_id` 标识操作。诊断仍使用 `correlation_id` 归集相关日志。祖先关系可以关联事件与子操作，各接口的归属方负责验证准入和结果。

| 引用 | 归属契约 |
| --- | --- |
| `event_id` 标识一次请求、触发或可独立执行的命令，相关操作可使用子标识。 | [机器人命令流][doc:design.isos.robot] |
| `run_id` 标识一次部署尝试，`session_id` 标识该运行中的活动核心实例。 | [IsOS 运行时][doc:design.isos.runtime] |
| 保存的节点路径与声明的端口名标识图端点。设置归属于指定图修订中的保存节点。 | [保存的节点实例][doc:sdk.node.saved-node-instance] |
| `robot_id` 和 `hardware_id` 选择托管硬件绑定。 | [EOS 硬件 SDK][doc:sdk.eos.hardware] |
| 发布来源标识同一份样本，即使它在池中有多个别名。目标游标用于推进对应池的读取位置。 | [EOS 发布来源][doc:interfaces.server.eos.pool-origin] |

**诊断失败：** 关联元数据分配失败不能阻塞取消／Stop，也不能替代真实操作结果。仅诊断生产者省略不可用关联元数据；现有 HTTP 错误信封要求字符串，因此分配失败时以显式 `correlation_unavailable` 哨兵保留真实 HTTP 错误／状态。此哨兵不唯一、不属于规范身份，也不提供因果分组。真正需要 command／operation 身份的准入必须在生成失败时于出站前拒绝；owner Run／命令栅栏与实际回执仍为权威。

**库 API：** Rust `identity::Id` 提供 `random`、`parse`、`as_str`、`indices`、`child`、`parent`、`root` 和严格祖先比较 `is_ancestor_of`；serde 编码为一个经过验证的字符串。`IdAllocator::random()` 或 `IdAllocator::new(parent)` 通过线程安全的 `next()` 检查并分配子身份。Python `isos_foundation.identity` 提供 `new_id`、`parse_id`、`child_id`、`parent_id`、`root_id`、`is_ancestor_id` 及单 owner 线程安全 `IdAllocator`。Python 分配器仅保存锁和计数器；解析、构造与随机源均由原生 Rust 拥有。不能在已有分配的同一父作用域下重新构造另一个独立分配器。

```python
from isos_foundation.identity import IdAllocator, child_id, parse_id

operation = IdAllocator.random().next()
command = child_id(operation, 1)
print(parse_id(command))
```

示例分配一个新作用域，再显式委派 command 子身份 1。把这些身份与真实操作状态一起保留，重试时不要再次运行分配。

## 时钟域

UTC 标识持久事件并支持人工关联。主机单调时间测量耗时、传输预算、watchdog 和 Stop 截止时间。仿真时间标识物理步及仿真观测。时间戳携带来源域、时钟 ID 和重置纪元；只有声明的域及身份允许时才能相减或对齐。统一 API 不会让不同主机上的时钟可直接比较。

Rust `time::Clock` 提供 `monotonic_ns() -> u64` 和 `unix_timestamp_ns() -> Option<i64>`。`SystemClock` 读取主机时钟，`ManualClock` 支持测试中的显式注入时间。`before_deadline(now_ns, deadline_ns)` 仅在 `now_ns < deadline_ns` 时为真，不延长相等时刻的截止时间。读取时钟不会修改主机时间。

Linux 单调读数使用 `CLOCK_MONOTONIC`，域为 `steady_boot`，时钟 ID 为 `steady_boot:<boot-id>:time_ns:<namespace-inode>`；匹配的域和时钟 ID 标识同一次主机启动与时间命名空间；进程存活期间不得切换时间命名空间。无法确定该身份或在其他平台上时使用显式进程本地域，不声称可跨进程比较。UTC 可用性显式提供；调用者不得将不可用的墙钟转为有效事件时间戳。

现有观测来源时间戳保持不变。生命周期超时始终使用主机单调时间，包括仿真暂停、重置或快于实时运行时。Python 时钟门面使用原生时钟契约，不保留独立的回退实现。

## 仿真时钟对齐

对齐器根据权威仿真样本估计仿真时间。它不推进物理、改变仿真速率、改写来源时间戳或设置主机时钟。所属 owner 可以组合使用此库接口；它不会增加图时钟节点，也不会将时钟源自动接入当前演示。仿真生产者仍需声明并实现经 owner 批准的时间交换。

每个样本必须包含以下字段；整数均为非负 `u64`。

| 样本字段 | 类型 / 单位 | 含义 |
| --- | --- | --- |
| `clock_id` | string / — | 权威仿真时钟身份，1–128 个 UTF-8 字节且无控制字符；一次请求中的样本使用同一 ID。 |
| `host_clock_id` | string / — | 采集时钟身份，1–128 个 UTF-8 字节且无控制字符；所有样本使用同一个匹配的主机单调时钟 ID。 |
| `epoch` | integer / — | 重置代次；较新纪元丢弃旧映射。 |
| `step` | integer / — | 纪元内的仿真步顺序。 |
| `simulation_ns` | integer / ns | 采集时的权威仿真时间戳。 |
| `host_monotonic_ns` | integer / ns | 同一匹配主机单调域内的采集时间。 |
| `paused` | Boolean / — | 样本是否报告仿真暂停。 |
| `uncertainty_ns` | integer / ns | 生产者提供的样本不确定性上限。 |

调用者显式提供所有配置；对齐操作没有隐式环境覆盖。

| 配置字段 | 类型 / 单位 | 含义及范围 |
| --- | --- | --- |
| `max_sample_age_ns` | integer / ns | 最新权威样本允许的正数最大年龄。 |
| `min_rate` | number / 仿真 ns 每主机 ns | 可接受的有限最小速率，不小于零。 |
| `max_rate` | number / 仿真 ns 每主机 ns | 可接受的有限最大速率，范围为 `min_rate` 至 `1000000`。 |
| `max_uncertainty_ns` | integer / ns | 返回估计允许的最大不确定性。 |

一次操作接受 1–64 个有序样本。样本及对齐配置拒绝未知字段，`now_ns` 不能早于最新采集时间，并且必须读取自 `host_clock_id`。混用采集时钟身份会被拒绝。同一纪元内，主机采集时间必须递增，步号和仿真时间不能回退；纪元不得减少。最后一个样本为暂停时冻结估计；恢复后需要两个活动样本才能建立速率。映射在当前纪元内使用速率和偏移；不确定性包括样本不确定性、拟合残差及随年龄累计的速率不确定性。陈旧样本或过大不确定性会被拒绝，不会伪造新鲜时间戳。

结果包含 `clock_id`、`host_clock_id`、`epoch`、估计的 `simulation_ns`、权威 `source_simulation_ns`、`host_reference_ns`、`rate`、`uncertainty_ns`、`paused` 和 `sample_age_ns`。时间戳及耗时字段使用纳秒，速率无量纲。结果是用于关联的估计，不证明观测足够新鲜以通过硬件准入。

## 诊断记录与本地写入

[日志接口][doc:interfaces.server.isos] 拥有复用事件字段及收集语义。基础库提供通用规范化、有界脱敏及可读／JSONL 格式化。EI/EOS 审核的事件代码允许列表、准入节点路径和生命周期证据仍属于 owner 策略；通用记录语法有效不代表生命周期声明合格。

Rust `logging::normalize_event(&Value)` 返回规范记录或有界校验错误。`render_readable(&Value)` 为已规范化记录返回一行可读内容，显示已有的节点指针并转义控制字符。`append_record(directory, stem, record, WriteConfig, &LogPolicy)` 将已规范化记录写入本地生产文件并保留其字段与时间戳。渲染将控制字符转义为一行可读内容，但渲染和写入不再次执行通用秘密脱敏。除非 owner 已提供经审核的记录，否则先进行规范化；append 仍要求规范事件字段。写入器独立于管理器收集器；管理器不可用不能阻止其他 owner 的本地诊断。

规范记录最大 64 KiB、64 个顶层键。通用值清理器保留每个字符串最多 1024 个字符、集合前 32 项及小于六层的深度，并加入截断／深度标记。文本清理器去除控制字符、清理常见内联凭据／URL 标记，并将消息限制为 4096 个 UTF-8 字节。结构化秘密键变为 `<redacted>`，排除的原始载荷／媒体键变为 `<excluded>`，URL 值变为 `<redacted-url>`。调用者显式提供文件位置及有效配置；基础库不自行发现节点运行设置，也不在调用者背后读取私有配置。

写入器要求不含父级遍历的绝对目录，以及 1–64 个 ASCII 字母、数字、`_` 或 `-` 组成的文件 stem。`WriteConfig` 默认为 `max_bytes:8388608`、`backups:5`，允许范围分别是 1–1073741824 字节和 0–16 份备份。`max_bytes` 是轮转触发值：单条记录可超过触发值，但不超过 64 KiB 记录上限，下次成功追加时轮转。JSONL 细节和可读严重性遵循下述已解析策略。目录／文件使用私有 `0700`／`0600` 权限。No-follow 处理拒绝符号链接祖先，以及符号链接、非普通文件、FIFO、硬链接或其他所有者的目标。建议锁使用单调时钟 100 ms 总截止时间；超时返回 I/O 错误，不会无限阻塞 Stop。所属 owner 的更严格预算仍适用。日志失败向调用者可见，但不证明领域操作失败或完成。JSONL 与可读追加不构成同一事务；写入错误前可能已经产生部分本地输出，因此重试仍由调用者决定。

**细节策略：** `LogPolicy { level, detail, flow_interval_ms }` 默认值为 `info`、`standard` 和 1000 ms。严重性可选 trace/debug/info/warn/error；细节可选 minimal/standard/verbose；间隔为 100–60000 ms。`append_record` 要求显式传入已解析策略，不读取配置。Minimal 保留状态，standard 还采样显式标为 `fields.log_kind:"flow"` 的记录并省略 `detail`，verbose 保留逐事件细节。满足严重性下限的 WARN/ERROR 不受细节或采样影响，仍写入 JSONL。显式 flow/detail 记录从不进入可读文件，owner 单独发出运行故障状态。未标记记录视为状态。可选 `fields.stream_id` 是非空、无控制字符且不超过 256 UTF-8 字节的字符串，与来源、事件码、节点和运行一起区分采样窗口。采样输出在发生抑制时包含 `fields.flow_suppressed`；高基数溢出使用有界汇总窗口并标记 `fields.flow_overflow:true`，其计数不能归于单一流。每进程状态最多保留 256 个流键及 64 个写入目标身份。`RecordFilter` 支持注入经过时长用于确定性测试。采样不能证明交付成功或执行器结果。

可读格式为 `<module>@IsOS-aether-v0.2.3[LEVEL][UTC timestamp]: message`，不展开元数据，也不增加事件码方括号；结构化字段留在 JSONL。JSON 规范来源身份保留 `@aether-v0.2.3`。`color_readable` 仅为严重性标记着色：错误红色、警告黄色、信息绿色、调试蓝色；调用者只在终端启用。文件写入器从不输出 ANSI 颜色。

## 原生 ABI

C 头文件为 [isos_foundation.h](../../../contract/foundation/isos_foundation.h)。ABI 版本 `1` 独立于产品、节点插件和图版本。`isos_foundation_abi_version()` 返回 ABI 身份；客户端在调用其他函数前拒绝不匹配版本。缓冲区及快照存储由调用者拥有，Rust 分配的内存不跨边界转移。

`isos_foundation_clock_read(IsosClockSnapshot *out)` 写入 `monotonic_ns:u64`、`unix_timestamp_ns:i64`、`unix_available:u32` 和 `reserved:u32`。仅在 `unix_available` 为 `1` 时墙钟时间戳有意义，`reserved` 为零。原生调用成功不构成来源时钟映射。

`isos_foundation_call(request, request_len, output, output_capacity, output_len)` 接受最大 65536 字节的 UTF-8 JSON 请求。调用者提供至少 65536 字节的输出缓冲区。较小缓冲区会在执行操作前返回所需容量，调用者无需为了发现回复大小而重复写入。回复为 `{"ok":true,"value":...}` 或 `{"ok":false,"error":...,"message":...}`；即使原生调用成功，也必须检查 JSON 结果。

| 原生返回值 | 含义 |
| --- | --- |
| `0` | 已写入回复，需检查其中 `ok` 字段。 |
| `1` | 指针／参数无效或请求超限。 |
| `2` | 输出容量不足；未执行操作，所需容量为 65536 字节。 |
| `3` | Rust panic 被 ABI 边界捕获；调用者不得推断操作成功。 |

分派器使用下列请求字段，回复在信封中返回所列 `value`。

| `op` | 其他字段 | 返回的 `value` |
| --- | --- | --- |
| `limits` | 无。 | 整数边界：`abi_version:1`、`buffer_bytes:65536`、`value_chars:1024`、`collection_items:32`、`value_depth:6`、`record_bytes:65536`；字节数量以字节计，字符／条目／深度按名称计。 |
| `id_new` | 无 | 由操作系统随机源生成的新规范 root 字符串。 |
| `id_parse` | 必需字符串 `id`。 | `{id,root,indices,parent}`；root 的 parent 为 null。 |
| `id_child` | 必需规范 `id` 与正整数 `index`，满足 u32。 | 规范子字符串；bool／小数／溢出／超限均拒绝。 |
| `id_parent` | 必需规范 `id`。 | 父字符串；root 返回 null。 |
| `id_root` | 必需规范 `id`。 | 规范 root 字符串。 |
| `id_is_ancestor` | 必需规范 `id` 与 `other`。 | 按完整段比较的严格祖先关系布尔值；相同身份为 false。 |
| `clock_info` | 无。 | `clock_id`、`domain`、`monotonic_ns` 和可为 null 的 `unix_timestamp_ns`。 |
| `sanitize_value` | 必需 `value`；可选 `key`（默认空字符串）和 `depth`（默认零）。 | 清理后的 JSON 值。 |
| `sanitize_text` | 必需字符串 `text`；可选 `max_bytes`（默认 4096，上限 65536）。 | 清理后的字符串。 |
| `normalize_event` | 必需 `event` 对象。 | 规范记录。 |
| `render_event` | 必需不可信 `event` 对象。 | 通用规范化／脱敏后的一行可读内容。 |
| `render_record` | 必需已规范化 `event` 对象。 | 保留已准入字段并转义控制字符的一行可读内容。 |
| `append_event` | 必需 `directory`、`stem`、不可信 `event`、`max_bytes` 和 `backups`，以及必需已解析 `policy` 对象。 | 规范化及本地写入成功后为 null。 |
| `append_record` | 字段相同，`event` 为 owner 已准入的规范记录。 | 校验并精确本地写入成功后为 null，不进行通用重新规范化。 |
| `align_clock` | 上述必需 `samples`、`config` 和 `now_ns`。 | 时钟对齐估计。 |

`normalize_event` 要求非空 `source`、`event_code` 和 `message`；缺失 `timestamp` 使用原生 UTC，缺失 `level` 使用 `info`。级别规范为小写 `trace`、`debug`、`info`、`warn` 或 `error`，`warning` 转为 `warn`。规范 source／code／timestamp 字符串的字节上限为 256／128／64，且不能包含控制字符。可选 `run_id`、`correlation_id` 和 `node_path` 为 null 或最多 512 字节的非空字符串；owner 接口可以施加更严格身份／路径规则。`fields` 为对象或 null。

未知操作或必需值无效时返回 `ok:false,error:"operation_failed"`，消息清理后最多 512 字节。编码／输出失败使用 `response_invalid` 或 `response_too_large`。错误消息用于诊断，不是稳定分支选择器。对齐器 `now_ns` 必须属于样本的主机单调域。拒绝的操作不会选择回退时钟、传输或目标。

已准入记录拒绝超过 64 层的嵌套；精确记录接口对无效输入报错，不截断有类型的字段。

## 构建、迁移与验证

Python 包提供 `isos_foundation.clock.{Clock,SystemClock,SYSTEM_CLOCK,utc_timestamp,clock_info}`、`isos_foundation.logging.{sanitize_value,sanitize_text,normalize_event,render_event,render_record,append_event,append_record}` 和 `isos_foundation.alignment.{AlignmentConfig,ClockSample,align_clock}`。`Clock` 提供 `utc_now() -> datetime`、单位为秒的 `monotonic() -> float` 和 `monotonic_ns() -> int`；`utc_timestamp(clock=SYSTEM_CLOCK)` 要求有时区的 datetime 并返回 UTC 毫秒。`align_clock(samples, config, *, now_ns)` 以字典返回原生估计；配置／样本 dataclass 使用与原生请求相同的必需字段。

```python
from pathlib import Path
from isos_foundation.clock import clock_info, utc_timestamp
from isos_foundation.logging import append_event, normalize_event

record = normalize_event({
  "source": "example.foundation", "event_code": "foundation_example",
  "message": "Foundation example completed", "timestamp": utc_timestamp(),
  "fields": {"clock_domain": clock_info()["domain"]},
})
append_event(
    Path("data/test/foundation-example").resolve(), "example", record,
    policy={"level": "info", "detail": "standard", "flow_interval_ms": 1000},
)
```

Python `append_event(directory, stem, event, *, max_bytes=8388608, backups=5, policy)` 在写入前规范化；`append_record` 签名相同，校验后精确保留 owner 已准入的记录。两者均提供显式原生写入配置及必需已解析策略。`EventStream(directory, stem, *, max_bytes=8388608, backups=5, policy)` 将 owner 已准入 JSONL 文本写入适配到同一原生写入器，不引入另一事件权威。原生操作拒绝时抛出 `isos_foundation.FoundationError`；超过 65536 字节的 ABI 请求在原生调用前拒绝。Python 将非 JSON／循环输入转换为有界元数据后交给通用清理器；这是输入适配，不是另一份脱敏策略。

启动消费者前先构建工作区原生组件；日志或时钟调用不会触发运行时构建。`./install_dev.sh` 将已构建库放入 Python 包，即使构建使用配置的自定义 Cargo 目标目录；打包时同样放入。EI 环境声明本地 foundation 包依赖。运行时先选择包内 `_native/libisos_foundation.so`，源码工作区随后可选择其标准 `target/debug` 或 `target/release` 构建；不搜索任意工作目录，也不在导入时构建。Wheel 包含对应平台原生库。原生库缺失或不兼容时抛出带安装提示的 `FoundationError`，不会静默改用 Python 时钟／日志。源码与打包消费者使用同一 ABI。EI 时钟／观测门面保留应用注入及 EI 策略，委托共用机制；EOS 保留 owner 门面及事件策略。IsOS 管理器的收集、运行范围和 Stop 证据与生产原语分开。

```sh
cargo build --locked -p isos-foundation
cargo test --locked -p isos-foundation
```

[共享一致性夹具](../../../contract/fixtures/foundation/conformance.json) 使用 `isos.foundation@v1` 身份，由 Rust 和 Python 读取器共同验证。通过[源码检查][doc:contributing.verify-the-changed-boundary]验证 Rust/Python 一致性、时钟暂停／重置／陈旧性、有界输出、失败及 owner 集成。本地库构建不等于软件包发布。基础迁移与之后的 EOS 源目录重构相互独立；此接口不要求移动 EOS crate 目录。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [编写节点与软件包扩展][doc:sdk]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：api/node</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [编写节点与软件包扩展](authoring_cn.md)
  - [节点端口连接](data-and-connections_cn.md)
  - [节点声明](declaration_cn.md)
  - [共享 CPU 桥接基础设施](infra_cn.md)
  - [原生插件 C ABI](native_cn.md)
  - [Protobuf 包数据类型](protobuf_cn.md)
  - [节点注册表与检查](registry-and-inspection_cn.md)
  - [保存的节点实例](saved-instances_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:design.isos.logger]: <../../specs/core/isos/logs_cn.md>
[doc:design.isos.robot]: <../../specs/core/isos/robot_cn.md>
[doc:design.isos.runtime]: <../../specs/core/isos/deployment_cn.md>
[doc:design.isos.runtime.deployment-id]: <../../specs/core/isos/deployment_cn.md#doc-design-isos-runtime-deployment-id>
[doc:interfaces.server.eos.pool-origin]: <../server/eos_cn.md#doc-interfaces-server-eos-pool-origin>
[doc:interfaces.server.isos]: <../server/isos_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:sdk]: <authoring_cn.md>
[doc:sdk.eos.hardware]: <../../specs/core/eos/adapters_cn.md>
[doc:sdk.foundation:en]: <../../../docs/api/node/foundation.md>
[doc:sdk.infra]: <infra_cn.md>
[doc:sdk.native]: <native_cn.md>
[doc:sdk.node.saved-node-instance]: <saved-instances_cn.md#doc-sdk-node-saved-node-instance>
[doc:system.overview.time-trace]: <../../architecture_cn.md#doc-system-overview-time-trace>
<!-- doc-links:end -->
