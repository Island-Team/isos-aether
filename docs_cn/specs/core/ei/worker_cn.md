# EI worker 与宿主接口

[English][doc:sdk.ei.worker:en] | [上下文、推理与任务执行][doc:design.ei] > EI worker 与宿主接口

EI 归属方在本地运行时执行内置激活和观测回调。已验证软件包声明工作进程时，归属方通过声明的托管接口准入，并按工作进程的生命周期和路由规则运行。

<a id="hosting"></a><a id="node_cn"></a><a id="node_cn--ei-激活节点"></a><a id="hosting-ei-激活节点"></a><a id="doc-sdk-ei-worker-ei-activation-nodes"></a>

## EI 激活节点

节点实例可以省略 `description` 或将其设为空字符串；EI 将其作为可选展示文本保留。

所有者目录以 `ei.owner.stage.v1` 声明边界阶段。实际构造以 `owner_service.py` 为准：内置 trigger、forwarder 与机械臂状态消费节点通过 SDK `Runtime` 执行，声明位于 `ei/node/bridge/<group>/<node>.py`；贡献原生节点遵循 `isos_node_v1` 生命周期。起始图中的 EI 激活节点为 `ei.bridge.input.trigger@v0.2` 与 `ei.bridge.output.forwarder@v0.2`，使用默认执行设置，事件端口承载 `button_activation@v0.2`。规划器图选择仍以 `missing_model_package` 拒绝；隔离认知类型以 `isolated_node_only` 拒绝。

输入通过 `unix_socket` 接收 IsOS 桥接，契约为 `{owner:isos,id:button-activation,version:1}`。输入的输出与转发器输入使用 `in_process`，契约为 `{owner:ei,id:activation-local,version:1}`。转发器输出使用 `unix_socket` 与 `{owner:ei,id:activation-to-eos,version:1}`，直接连接 EOS 入口。有序路径为 IsOS 按钮 → EI 输入 → 意图转发 → EOS，IsOS 验证完整路径。

EI 原样携带 `{event_id,kind:"activate"}`。所有者检查选定运行、修订、工作进程存活、路由与 EOS 端点，并将激活处理与 Stop 串行。EOS 接纳所得命令；不确定结果直接报告，不重试。已移除的安全节点没有兼容别名：旧图须删除该节点，把意图激活直接连接 EOS 入口，再重新验证和 Apply。

保存图的直接路由使用现有 EOS 所有者边界。IsOS [在 EOS 投影中保留规范 EI 激活来源][doc:interfaces.server.isos.ei-to-eos-projection-compatibility]；转发器与入口声明同一路由，无需额外的 EI 安全节点。

<a id="node_cn--只读机械臂监测回传"></a><a id="hosting-ei-机械臂状态消费节点"></a>

### EI 机械臂状态消费节点

`ei.bridge.input.arm_status@v0.2` 与 `ei.bridge.monitor.arm_status@v0.2` 仍可处理显式提供的 `arm_monitor_state@v0.2` 观测。其 `observation` 端口使用本地 `arm-monitor-local` 契约。EI 不为这些节点轮询 EOS，也不向 IsOS 发布内置机械臂状态路由。起始图和公开演示图直接读取 EOS 硬件状态池。

<a id="node_cn--软件包贡献的-ei-节点"></a><a id="hosting-软件包贡献的-ei-节点"></a><a id="doc-sdk-ei-worker-package-contributed-ei-nodes"></a>

### 软件包贡献的 EI 节点

通过 IsOS 验证的软件包可声明 EI 节点类型，使用现有 `@v0.2` 类型标识、精确的 `ei/<layer>/<group>` 放置位置、带类型的端口与设置，并提供 `implementation`。EI 目录只读取设置请求中指定的软件包存储，拒绝重复类型标识，并公布软件包显式声明的 `port_routes` 和 `bridge_adapters`。端口类型相同本身不能证明路由可用。IsOS 在调用 EI 前验证发行元数据和完整存储；EI 再次核对所选发行版身份和本地库字节。

在 Linux 上，`native_plugin` 使用 `abi: "isos_node_v1"` 以及在 `node_contributions.libraries` 中列出 SHA-256 的软件包相对 `.so` 文件。EI 要求导出的 `isos_node_v1` 表报告 ABI 1、完整的表大小和非空的生命周期及数据回调。Run 创建并启动实例、检查健康状态；Stop 要求 `stop` 返回零，随后才销毁实例。`external` 使用版本 `1` 的接口及匹配的 `node_contributions.processes` 条目。EI 将可执行文件作为直接子进程启动，并设置 `ISOS_NODE_SOCKET`、`ISOS_RUN_ID` 和 `ISOS_REVISION`；该进程在私有 Unix 套接字上提供逐行 JSON 请求。请求使用 `{version:1,op:"start"|"input"|"health"|"stop"}`；输入附带 `data`，成功回复使用 `{version:1,ok:true}`。输入回复带有 JSON 对象构成的 `outputs` 数组；健康回复要求 `ready:true`；Stop 回复要求 `quiesced:true`。请求和回复上限各为 1 MiB，超时为五秒。

宿主与 Python 工作进程适配器通过 [IsOS foundation][doc:sdk.foundation] 共享有界流 I/O。宿主连接、写入和读取共用一个截止时间。适配器分别限制请求组装和响应写入的时间，回调执行仍由归属方控制。

Python 工作进程使用 `lifecycle_adapter: "ei-python-worker-v1"` 和 `interface: "ei.owner.stage.v1"`，并要求 EI 所属方能力 `ei-python-worker-v1`。进程声明指定经验证的包内相对路径 `<module>.py`，参数、资源声明和主机输入为空。所属方使用自身的 CPython 3.12 或更新版本及已安装的 EI SDK 启动精确的源文件，并禁用用户目录及环境变量给出的导入路径。可使用标准库以及所选 EI 环境提供的依赖。安装软件包时无需运行 Python 或获取 Python 依赖。Run 校验进程的启动回复，导入缺失或加载失败时不会进入就绪状态。SDK 导出器只接受具有直接 EI 本地输入和同步输出的单个装饰器节点。

所属方边界测试在可执行文件搜索路径为空的情况下构建并安装归档，验证缺少能力时拒绝，然后验证就绪、类型输入拒绝、有效回复和 Stop 确认。请在仓库根目录使用准备好的 EI 环境运行。

```sh
ISOS_EI_TEST_PYTHON="$PWD/ei/.venv/bin/python" cargo test -p isos-server --test package_python_authoring_cli -- --ignored
```

v1 原生 host 的 `log` 回调每次接收不超过 2,048 字节的 UTF-8 消息，级别 0 至 4 依次对应 trace、debug、info、warn、error。外部工作进程可在回复的 `logs` 数组中加入最多 16 条记录，每条记录包含 `level`、`event_code`、`message` 和 `fields`。Python 工作进程适配器通过该数组传送 `self.logger` 记录，并为其预留最多 8 KiB 的回复预算。EI 所属服务标注节点和运行标识，通过有界队列写入诊断文件。无效诊断记录或队列已满不影响节点请求。健康探测恢复后可接收新请求，遭拒或超时的输入记录保留原结果或不确定状态。工作进程退出后仍需显式恢复运行。Python 适配器的清理回调失败时仍关闭输入准入，并接受随后显式请求的 Stop。

[通用本地发布路由器][doc:sdk.node.graph-edges]用于在 EI owner 内执行的 SDK 运行时，不扩展上述原生／外部软件包接口。特别是 `ei.owner.stage.v1` 仍为同步请求／回复，输出位于输入回复中，没有异步发布通道。软件包节点保留精确路由准入；宿主实现该能力前，软件包对 `publication_router_v1` 的声明会被拒绝，不能仅凭元数据启用通用交付。

**计划。** worker 对齐需要版本化异步协议、有界流控及取消，然后才能支持定时／后台发布或合并排队输入。

缺少必需输入属于 IsOS 图警告。EI 接受所选投影，但断开的激活路径无法通过所有者激活路径检查，也不会向 EOS 转发。未连接的机械臂状态消费节点不会收到观测。

<a id="direct-stage-calls"></a><a id="doc-sdk-ei-worker-direct-stage-calls"></a>

## 直接阶段调用

ei/core/system/node_runtime.py 中的处理器接受进程内 input 调用，其值为 port 与 payload（也可用 data）。下列调用不建立图路由，不替代持久 Mission 服务，也不授予执行器权限。

**GatewayStage。** 接收所有者注入的资源、健康和操作结果记录。直接调用 `GatewayStage` 时，输入必须是对象，包含 `owner:"eos"`、距当前时间不超过五分钟且未来不超过一秒的带时区 `source_time`。以选定的 `run_id` 构造 `GatewayStage` 时，输入必须与之匹配；未提供时不检查运行身份。整个 JSON 记录上限为 65,536 字节。有效记录在对应类型端口原样输出；所有者、运行、时间、大小错误或停止状态均被拒绝。读取不会触发 EOS 操作。

**QueueStage。** QueueStage 从待处理意图中选择最高优先级任务。意图要求 mission_id（1–128 字符）、text（1–4096 字符），priority 为可选整数，默认 0，范围 −100 至 100。直接调用者可设置 capacity（默认 8，范围 1–256）；重复 ID 或容量耗尽被拒绝。result 必须指向队列中的任务，state 为 completed、failed 或 cancelled；处理器发出 lifecycle 记录并选择下一任务。相同优先级保持插入顺序。Stop 清空本地队列并关闭输入。

**PlannerStage。** 直接 `PlannerStage` 处理器接受带非空 `mission_id` 的选中任务，以及 `text` 不超过 65,536 字节的上下文快照。缺少已验证模型提供者时，它输出 `state:"abstained"`、`reason:"missing_model"` 的 `plan_state`，绝不伪造运动。注入提供者必须附带精确模型文件和 SHA-256 摘要；构造及每次调用前均检查。提供者必须返回非空 `plan_id`、1 到 `max_steps` 条短步骤字符串，以及含非空 `backend`、`device`、`primitive`、`version`、`target_id`、对象 `arguments` 和未来带时区 `expires_at` 的提议。`max_steps` 默认 8（范围 1–64），`deadline_ms` 默认 1000（范围 1–30000）。无效或超时输出在发出前被拒绝。`ei-config` 将此目录类型标为需要已验证模型，并以 `missing_model_package` 拒绝图选择；此独立阶段不声称包到图的规划器接线。Stop 关闭输入。

<!-- doc-links:start -->
[doc:design.ei]: <../ei_cn.md>
[doc:interfaces.server.isos.ei-to-eos-projection-compatibility]: <../../../api/server/isos_cn.md#doc-interfaces-server-isos-ei-to-eos-projection-compatibility>
[doc:sdk.ei.worker:en]: <../../../../docs/specs/core/ei/worker.md>
[doc:sdk.foundation]: <../../../api/node/foundation_cn.md>
[doc:sdk.node.graph-edges]: <../../../api/node/data-and-connections_cn.md#doc-sdk-node-graph-edges>
<!-- doc-links:end -->
