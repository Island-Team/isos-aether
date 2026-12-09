# 日志聚合设计

[图部署与进程监督][doc:design.isos] · [日志协议][doc:interfaces.server.isos] · [查找日志][doc:isos.first-use]

使用受管 `run_id` 字段中的[部署标识][doc:design.isos.runtime.deployment-id]选择部署，再用记录时间戳定位事件。对于 EOS 池交付，可通过[发布来源][doc:interfaces.server.eos.pool-origin]识别保留的数据。

## 生产者与收集器归属

[基础库][doc:sdk.foundation] 提供共享记录规范化、脱敏、时间戳格式化和本地写入机制。IsOS 收集及 EI/EOS 事件策略仍属于 owner 服务：共用写入器不会授权生命周期事件，也不会将日志行变为就绪证明。每个核心在所选根数据目录拥有可读 `.log` 运行日志及 JSONL 调试配套文件。可读文件仅记录每次实际发生的进程里程碑、运行状态变化、警告和错误；详细数据及流观察仅进入 JSONL。显式调试级别可启用可读调试状态。共享策略控制最低严重性、细节预设和逐流采样。从组件目录启动不得创建嵌套的数据树。IsOS 通过私有套接字获取有界归属方日志页，并保存持久分核心池及源字节游标。独立生产文件便于 IsOS 不可用时诊断，持久池为稍后连接的 UI 保留历史。管理器 tracing 错误字段及消息一并保留在已脱敏 JSONL 诊断中；可读运行记录使用经审核的摘要。浏览器诊断使用相同信封与可读头部；浏览器保留有界本地缓冲，并经 IsOS 批量写入部署日志。失败批次不重放，属于尽力交付；UI 记录不能证明 owner 就绪或 Stop。

收集器每 250 ms 以有界批次并发请求归属方日志页，规范化严重性标签，验证有界记录，并选择运行 INFO 记录及警告、错误。缺少运行身份的记录绑定当前 manager 或运行范围。日志池按配置轮转，默认每文件 8 MiB、五份备份。收集器跳过无效记录，保留同页后续有效记录，并报告跳过数量。

机器人观测、图像及记录使用各自的数据接口与存储。诊断日志只保留有界元数据和消息，不存储机器人或模型原始载荷。

内置节点和软件包节点可写入开发者诊断，所属核心同时记录观察到的生命周期、交付和健康状态变化。生产者将记录归入已准入的节点与运行。可读文件显示节点指针，JSONL 使用 `node_path` 支持精确筛选。IsOS 工作台节点记录按钮与文本的交付结果，以及相机和模型监视的可用性，省略操作员文本和运行载荷。

## 会话与运行选择

IsOS 为一次管理器启动选择唯一的具体诊断目录，并将目录、生产者文件名及已解析策略传递给 EI/EOS 及其工作进程。默认替换模式将 `isos.*`、`ei.*` 和 `eos-<instance>.*` 直接写入 `data/log/`。`logging.replace = false` 时创建 `data/log/<UTC-launch-time>/`，并原子发布相对符号链接 `data/log/latest`。写入器使用具体目录，不经符号链接写入。配置及边界归[首次使用][doc:isos.first-use]，共享策略归[基础库][doc:sdk.foundation]。

仅在前次运行不存在或已确认停止、且没有存活 owner 仍可写入时，新管理器启动才执行一次替换。管理器重新附着及不确定 Stop 保留当前目录和历史。贯穿进程生命周期的启动锁排除竞争管理器。只读 CLI/API 请求不会替换日志或创建启动文件夹。归档按数量及大小移除旧的、仅含已识别诊断文件的启动文件夹；不清理当前启动或无关文件。逐文件轮转也约束八小时连续运行的大小。独立 owner 工具追加到 `data/log/` 或显式日志根目录，不清除其他 owner 的日志，也不独立分配平台启动会话。

owner 记忆、命令日志、回执和录制保留原有归属。管理器目录选择、签名密钥、游标状态及持久 owner 池位于诊断树之外的 `data/isos/state/logging/<deployment>/`。首次归档管理器选择前的启动器记录先写扁平根目录，再跟随该选择；复用管理器时保持其已选择目录。

空闲工作台读取 manager 会话范围，包括保留的归属方启动历史。运行期间三个来源均限制在所选运行。当前运行锚点独立于详情筛选选择，因此严重性或节点筛选不会隐藏首次就绪或失败记录。不透明游标保持范围和筛选身份；丢失与轮转显式展示，不会静默切换运行。

## 可用性与限制

生命周期命令串行执行。状态及监控读取在 manager 命令预算内等待，避免将启动误报为不可用。等待中关闭的只读客户端不成为 manager 故障；生命周期命令断开仍产生诊断。客户端每类最多一个待完成轮询，并在恢复前合并重复连接消息。

日志历史是诊断证据，不是权威健康或停止证明。UI 必须区分收集失败、保留缺口、无匹配事件和等待启动。记录不能包含秘密、原始媒体和无界载荷。保留及字段定义归 [API 契约][doc:interfaces.server.isos]。历史检查见[验证记录][doc:versions]。

[English][doc:design.isos.logger:en]

**游标恢复：** IsOS 按时间合并已接受的管理器及 owner 记录。签名不透明游标绑定过滤、运行、文件身份及字节偏移；轮转或运行变化在安全边界恢复并报告缺口。owner 池及其来源游标跨管理器会话诊断重置保留。读取拒绝符号链接、无效或超大记录和来源核心不符。空闲范围保留旧 owner 历史，但管理器记录限当前会话；部署范围跨核心只选精确运行。

**验证：** 使用 `cargo test -p isos runtime::logs -- --test-threads=1`、`cargo test -p isos --test log_layout_cli -- --test-threads=1` 和 `ei/.venv/bin/python -m pytest crates/isos/tests/test_launcher_stop.py -q` 复现布局、保留、重新连接和 Stop 检查。真实进程布局测试只启动空闲 owner，不应用图或控制硬件。本地证据保留在被忽略的 `data/test/runtime-logging/` 和 `data/test/logging-cleanup/`；轮转与采样使用有界夹具验证，而非八小时硬件运行。

**目录故障检查：** `cargo test -p isos --bin isos node_options` 通过 15 项前提条件与锁定选择测试；`cargo test -p isos --bin isos manager_log` 通过嵌套错误与脱敏回归；`cargo test -p isos-foundation --lib` 通过 61 项共享原语测试。管理器单元测试通过 550 项，另有三项显式依赖环境的跳过项。此次修复的命令与输出保留在被忽略的 `data/test/demo-runtime-repair/`。

**节点诊断检查。** 运行 `cargo test -p isos --bin isos runtime::logs`、`cargo test -p isos --bin isos runtime::manager::isos_external` 和 `cargo test -p isos --test log_layout_cli -- --test-threads=1`。检查通过，覆盖两种文件格式的节点归属、无效记录隔离、所属服务自动启动、日志轮换，以及其他工作进程故障和恢复期间正常外部工作进程的持续交付。结果保留在被忽略的 `data/test/node-logging/`。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [图部署与进程监督][doc:design.isos]

**深入阅读：**

- [P06 统一 JSONL 事件夹具][doc:crates.isos.tests.fixtures.jsonl-events]
- [P07 当前运行日志游标固定样例][doc:crates.isos.tests.fixtures.log-cursors]
- [EI P06 事件夹具][doc:ei.tests.fixtures.jsonl-events]
- [P06 EOS 事件设计夹具][doc:tests.fixtures.jsonl-events]
- [P07 IsosUI 日志游标夹具][doc:ui.tests.fixtures.log-cursors]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/core/isos</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [图准入与部署生命周期](deployment_cn.md)
  - [IsOS 构建与部署准备](init_cn.md)
  - [内置节点发现与外部工作进程托管](node-host_cn.md)
  - [IsOS 节点 SDK 与外部工作进程](node-sdk_cn.md)
  - [软件包管理器设计](packages_cn.md)
  - [模型控制仿真机器人](robot_cn.md)
  - [工作台设计](workbench_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:crates.isos.tests.fixtures.jsonl-events]: <../../../../crates/isos/tests/fixtures/jsonl_events/README_cn.md>
[doc:crates.isos.tests.fixtures.log-cursors]: <../../../../crates/isos/tests/fixtures/log_cursors/README_cn.md>
[doc:design.isos]: <../isos_cn.md>
[doc:design.isos.logger:en]: <../../../../docs/specs/core/isos/logs.md>
[doc:design.isos.runtime.deployment-id]: <deployment_cn.md#doc-design-isos-runtime-deployment-id>
[doc:ei.tests.fixtures.jsonl-events]: <../../../../ei/tests/fixtures/jsonl_events/README_cn.md>
[doc:interfaces.server.eos.pool-origin]: <../../../api/server/eos_cn.md#doc-interfaces-server-eos-pool-origin>
[doc:interfaces.server.isos]: <../../../api/server/isos_cn.md>
[doc:isos.first-use]: <../../../start_cn.md>
[doc:project]: <../../../../README_cn.md>
[doc:sdk.foundation]: <../../../api/node/foundation_cn.md>
[doc:tests.fixtures.jsonl-events]: <../../../../tests/fixtures/jsonl_events/README_cn.md>
[doc:ui.tests.fixtures.log-cursors]: <../../../../ui/tests/fixtures/log_cursors/README_cn.md>
[doc:versions]: <../../../changelog_cn.md>
<!-- doc-links:end -->
