# 日志聚合设计

[English][doc:design.isos.logger:en] | [图部署与进程监督][doc:design.isos] > 日志聚合设计

运行时所有者写入各自的日志文件。IsOS 管理器在操作员或客户端查看部署时，直接从这些文件提供有界日志页。

使用受管 `run_id` 字段中的[部署标识][doc:design.isos.runtime.deployment-id]选择部署，再用记录时间戳定位事件。对于 EOS 池交付，可通过[发布来源][doc:interfaces.server.eos.pool-origin]识别保留的数据。

## 生产者与读取者归属

[基础库][doc:sdk.foundation] 提供共享记录规范化、脱敏、时间戳格式化和本地写入机制。EI 和 EOS 分别拥有各自的事件策略。共用写入器不会授权生命周期事件，也不会将日志行变为就绪证明。每个核心在所选根数据目录拥有可读 `.log` 运行日志及 JSONL 调试配套文件。可读文件仅记录每次实际发生的进程里程碑、运行状态变化、警告和错误；详细数据及流观察仅进入 JSONL。显式调试级别可启用可读调试状态。共享策略控制最低严重性、细节预设和逐流采样。从组件目录启动不得创建嵌套的数据树。客户端请求日志时，IsOS 直接读取生产者文件。IsOS 不可用时仍可检查这些文件。管理器 tracing 错误字段及消息一并保留在已脱敏 JSONL 诊断中；可读运行记录使用经审核的摘要。浏览器诊断使用相同信封与可读头部；浏览器保留有界本地缓冲，并经 IsOS 批量写入部署日志。失败批次不重放，属于尽力交付；UI 记录不能证明 owner 就绪或 Stop。

IsOS 不会将所有者记录复制到第二个日志存储。

机器人观测、图像及记录使用各自的数据接口与存储。诊断日志只保留有界元数据和消息，不存储机器人或模型原始载荷。

内置节点和软件包节点可写入开发者诊断，所属核心同时记录观察到的生命周期、交付和健康状态变化。生产者将记录归入已准入的节点与运行。可读文件显示节点指针，JSONL 使用 `node_path` 支持精确筛选。IsOS 工作台节点记录按钮与文本的交付结果，以及相机和模型监视的可用性，省略操作员文本和运行载荷。

## 会话与运行选择

IsOS 为一次管理器启动选择唯一的具体诊断目录，并将目录、生产者文件名及已解析策略传递给 EI/EOS 及其工作进程。默认替换模式将 `isos.*`、`ei.*` 和 `eos-<instance>.*` 直接写入 `data/log/`。`logging.replace = false` 时创建 `data/log/<UTC-launch-time>/`，并原子发布相对符号链接 `data/log/latest`。写入器使用具体目录，不经符号链接写入。覆盖文件的选择方式见[配置指南][doc:start.cli.configuration]。

**管理器默认配置。** IsOS 从 `isos.toml` 读取 `[logging]`。`level` 设置最低严重级别，`detail` 选择事件详情级别，`flow_interval_ms` 控制标准模式下每个流的采样间隔。归档数量和总字节预算适用于已归档的启动记录。`max_bytes` 和 `backups` 控制每个来源的文件轮换。

**端口吞吐量。** 结构化事件 `port_rate_sample` 记录运行、节点、端口、方向、消息数、实际统计窗口秒数、实测频率和稳定度。空闲窗口的实测频率为 0。稳定度为相邻两次频率的较小值除以较大值，两次均为 0 时取 1，首个窗口取 null。日志记录频率从 `port_rate_initial_seconds` 的倒数逐渐趋近 `port_rate_max_seconds` 的倒数，超出部分每经过 `port_rate_half_life_seconds` 减半。默认值分别为 1、30 和 15 秒。各项接受 1 至 3600 的整数秒，且最长窗口不得短于初始窗口。这些设置控制日志记录间隔。视觉订阅期间，相机监视器的输入频率按 WebSocket 中继发出的帧计算。IsOS 和各 owner 将此类事件写入单独的 `port-rate-*.jsonl` 文件。Web UI 通过 [IsOS 服务器 API][doc:interfaces.server.isos] 读取这些记录。Workbench 在内存中保留各端口的最新样本。

```toml
[logging]
default_source = "all"
level = "info"
detail = "standard"
flow_interval_ms = 1000
port_rate_initial_seconds = 1
port_rate_max_seconds = 30
port_rate_half_life_seconds = 15
replace = true
keep_launches = 20
max_total_bytes = 1073741824
max_bytes = 8388608
backups = 5
```

| `[logging]` 设置 | 边界与含义 |
| --- | --- |
| `level`、`detail`、`flow_interval_ms` | 严重性、细节及逐流间隔遵循[共享策略][doc:sdk.foundation]。 |
| `replace` | 布尔值，选择扁平替换或按启动时间分目录。 |
| `max_bytes`、`backups` | 单文件轮转阈值 65536–100000000 字节；保留 1–10 个轮转文件。 |
| `keep_launches` | 保留 1–1000 次归档启动，包含当前归档文件夹。 |
| `max_total_bytes` | 受管归档总量 65536–1099511627776 字节；不清理当前启动。 |
| `default_source` | CLI 来源选择，不是写入过滤。 |

对应环境覆盖为 `ISOS_LOG_LEVEL`、`ISOS_LOG_DETAIL`、`ISOS_LOG_FLOW_INTERVAL_MS`、`ISOS_LOG_REPLACE`、`ISOS_LOG_MAX_BYTES`、`ISOS_LOG_BACKUPS`、`ISOS_LOG_KEEP_LAUNCHES`、`ISOS_LOG_MAX_TOTAL_BYTES` 和 `ISOS_LOG_DEFAULT_SOURCE`。IsOS 向子进程传递具体 `ISOS_LOG_DIR` 和生产者文件名。显式注入的绝对 `ISOS_LOG_DIR` 选择调用者管理的现有会话，不触发替换或另建归档。存储文本不含颜色控制码；`isos logs` 在终端为严重性着色并遵循 `NO_COLOR`。

启用替换时，新管理器确认没有存活的写入方后清理受管扁平诊断日志。准入新部署运行前，IsOS 从生产者文件及其备份中移除前次运行记录，并保留本次管理器会话的初始化记录。禁用替换时，新运行追加到所选管理器归档，先前运行按配置的保留策略保存。管理器重新附着及不确定 Stop 保留当前目录和历史。贯穿进程生命周期的启动锁排除竞争管理器。只读 CLI/API 请求不会替换日志或创建启动文件夹。归档按数量及大小移除旧的、仅含已识别诊断文件的启动文件夹；不清理当前启动或无关文件。逐文件轮转也约束八小时连续运行的大小。独立 owner 工具追加到 `data/log/` 或显式日志根目录，不清除其他 owner 的日志，也不独立分配平台启动会话。Workbench 将本次管理器会话的初始化记录与当前运行日志一起显示，新运行记录不会挤掉初始化记录。刷新页面或重新连接后，工作台读取生产者文件中仍保留的初始化记录。上一轮运行记录不进入当前日志流。

owner 记忆、命令日志、回执和录制保留原有归属。管理器目录选择、签名密钥、游标状态位于诊断树之外的 `data/isos/state/logging/<deployment>/`。首次归档管理器选择前的启动器记录先写扁平根目录，再跟随该选择；复用管理器时保持其已选择目录。

空闲工作台读取 manager 会话范围，包括保留的归属方启动历史。运行期间，当前视图包含管理器初始化记录和所选运行的记录。当前运行锚点独立于详情筛选选择，因此严重性或节点筛选不会隐藏首次就绪或失败记录。不透明游标保持范围和筛选身份；丢失与轮转显式展示，不会静默切换运行。

## 可用性与限制

生命周期命令串行执行。状态及监控读取在 manager 命令预算内等待，避免将启动误报为不可用。等待中关闭的只读客户端不成为 manager 故障；生命周期命令断开仍产生诊断。客户端每类最多一个待完成轮询，并在恢复前合并重复连接消息。

日志历史是诊断证据，不是权威健康或停止证明。UI 必须区分收集失败、保留缺口、无匹配事件和等待启动。记录不能包含秘密、原始媒体和无界载荷。保留及字段定义归 [API 契约][doc:interfaces.server.isos]。历史检查见[验证记录][doc:versions]。

**游标恢复。** IsOS 按时间合并已接受的管理器及 owner 记录。签名不透明游标绑定过滤、运行、文件身份及字节偏移；轮转或运行变化在安全边界恢复并报告缺口。owner 池及其来源游标跨管理器会话诊断重置保留。读取拒绝符号链接、无效或超大记录和来源核心不符。空闲范围保留旧 owner 历史，但管理器记录限当前会话；部署范围跨核心选择精确运行，并保留管理器初始化记录。

**验证。** 使用 `cargo test -p isos-server runtime::logs -- --test-threads=1`、`cargo test -p isos-server --test log_layout_cli -- --test-threads=1` 和 `ei/.venv/bin/python -m pytest tests/rust/isos/test_launcher_stop.py -q` 复现布局、保留、重新连接和 Stop 检查。真实进程布局测试只启动空闲 owner，不应用图或控制硬件。本地证据保留在被忽略的 `data/test/runtime-logging/` 和 `data/test/logging-cleanup/`；轮转与采样使用有界夹具验证，而非八小时硬件运行。

**日志替换验证。** 运行 `cargo test -p isos-server --bin isos runtime::logs -- --test-threads=1` 和 `cargo test -p isos-server --test log_layout_cli -- --test-threads=1`。每种替换设置均通过两次隔离的纯软件演示运行，各次运行均达到就绪，Stop 均已确认。文件及 HTTP 检查验证了初始化记录保留、首次运行记录按配置保留或替换，以及直接读取文件且无归属方日志池。隔离的 MuJoCo 图在缺少本机配置时 Apply 返回 HTTP 422，日志使用相同请求 ID 记录了软件包字段路径。

**目录故障检查。** `cargo test -p isos-server --bin isos node_options` 通过 15 项前提条件与锁定选择测试；`cargo test -p isos-server --bin isos manager_log` 通过嵌套错误与脱敏回归；`cargo test -p island-foundation --lib` 通过 61 项共享原语测试。管理器单元测试通过 550 项，另有三项显式依赖环境的跳过项。此次修复的命令与输出保留在被忽略的 `data/test/demo-runtime-repair/`。

**节点诊断检查。** 运行 `cargo test -p isos-server --bin isos runtime::logs` 和 `cargo test -p isos-server --test log_layout_cli -- --test-threads=1`。检查通过，覆盖两种文件格式的节点归属、无效记录隔离、所属服务自动启动、日志轮换，以及其他工作进程故障和恢复期间正常外部工作进程的持续交付。结果保留在被忽略的 `data/test/node-logging/`。

## 日志验证夹具

- [P06 统一 JSONL 事件夹具][doc:crates.isos.tests.fixtures.jsonl-events]
- [P07 当前运行日志游标固定样例][doc:crates.isos.tests.fixtures.log-cursors]
- [EI P06 事件夹具][doc:ei.tests.fixtures.jsonl-events]
- [P06 EOS 事件设计夹具][doc:tests.fixtures.jsonl-events]
- [P07 IsosUI 日志游标夹具][doc:ui.tests.fixtures.log-cursors]

<!-- doc-links:start -->
[doc:crates.isos.tests.fixtures.jsonl-events]: <../../../../tests/rust/isos/fixtures/jsonl_events/README_cn.md>
[doc:crates.isos.tests.fixtures.log-cursors]: <../../../../tests/rust/isos/fixtures/log_cursors/README_cn.md>
[doc:design.isos]: <../isos_cn.md>
[doc:design.isos.logger:en]: <../../../../docs/specs/core/isos/logs.md>
[doc:design.isos.runtime.deployment-id]: <deployment_cn.md#doc-design-isos-runtime-deployment-id>
[doc:ei.tests.fixtures.jsonl-events]: <../../../../tests/ei/fixtures/jsonl_events/README_cn.md>
[doc:interfaces.server.eos.pool-origin]: <../../../api/server/eos_cn.md#doc-interfaces-server-eos-pool-origin>
[doc:interfaces.server.isos]: <../../../api/server/isos_cn.md>
[doc:sdk.foundation]: <../../../api/node/foundation_cn.md>
[doc:start.cli.configuration]: <../../../start/configuration_cn.md>
[doc:tests.fixtures.jsonl-events]: <../../../../tests/fixtures/jsonl_events/README_cn.md>
[doc:ui.tests.fixtures.log-cursors]: <../../../../tests/ui/fixtures/log_cursors/README_cn.md>
[doc:versions]: <../../../changelog_cn.md>
<!-- doc-links:end -->
