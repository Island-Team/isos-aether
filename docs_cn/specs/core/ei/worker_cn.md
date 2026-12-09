# EI worker 与宿主接口

[SDK 架构与阅读顺序][doc:sdk.ei.authoring] · [English][doc:sdk.ei.worker:en]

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

Python 工作进程使用 `lifecycle_adapter: "ei-python-worker-v1"` 和 `interface: "ei.owner.stage.v1"`，并要求 EI 所属方能力 `ei-python-worker-v1`。进程声明指定经验证的包内相对路径 `<module>.py`，参数、资源声明和主机输入为空。所属方使用自身的 CPython 3.12 或更新版本及已安装的 EI SDK 启动精确的源文件，并禁用用户目录及环境变量给出的导入路径。可使用标准库以及所选 EI 环境提供的依赖。安装软件包时无需运行 Python 或获取 Python 依赖。Run 校验进程的启动回复，导入缺失或加载失败时不会进入就绪状态。SDK 导出器只接受具有直接 EI 本地输入和同步输出的单个装饰器节点。

所属方边界测试在可执行文件搜索路径为空的情况下构建并安装归档，验证缺少能力时拒绝，然后验证就绪、类型输入拒绝、有效回复和 Stop 确认。请在仓库根目录使用准备好的 EI 环境运行。

```sh
ISOS_EI_TEST_PYTHON="$PWD/ei/.venv/bin/python" cargo test -p isos --test package_python_authoring_cli -- --ignored
```

v1 原生 host 的 `log` 回调每次接收不超过 2,048 字节的 UTF-8 消息，级别 0 至 4 依次对应 trace、debug、info、warn、error。外部工作进程可在回复的 `logs` 数组中加入最多 16 条记录，每条记录包含 `level`、`event_code`、`message` 和 `fields`。Python 工作进程适配器通过该数组传送 `self.logger` 记录，并为其预留最多 8 KiB 的回复预算。EI 所属服务标注节点和运行标识，通过有界队列写入诊断文件。无效诊断记录或队列已满不影响节点请求。健康探测恢复后可接收新请求，遭拒或超时的输入记录保留原结果或不确定状态。工作进程退出后仍需显式恢复运行。Python 适配器的清理回调失败时仍关闭输入准入，并接受随后显式请求的 Stop。

[通用本地发布路由器][doc:sdk.node.graph-edges]用于在 EI owner 内执行的 SDK 运行时，不扩展上述原生／外部软件包接口。特别是 `ei.owner.stage.v1` 仍为同步请求／回复，输出位于输入回复中，没有异步发布通道。软件包节点保留精确路由准入；宿主实现该能力前，软件包对 `publication_router_v1` 的声明会被拒绝，不能仅凭元数据启用通用交付。**目标设计——尚未实现：** worker 对齐需要版本化异步协议、有界流控及取消，然后才能支持定时／后台发布或合并排队输入。

缺少必需输入属于 IsOS 图警告。EI 接受所选投影，但断开的激活路径无法通过所有者激活路径检查，也不会向 EOS 转发。未连接的机械臂状态消费节点不会收到观测。

<a id="hosting-ei-层迁移"></a>

## EI 层迁移

Bridge 的公开位置为 `bridge/input`、`bridge/output`、`bridge/link`、`bridge/monitor` 及 `bridge/command`；上下文和模型位于 Cognition，队列/规划器/记忆位于 Mission。旧 IO/Evidence/Governance 类型不是别名。迁移时同步修改节点路径、所选类型及全部输入引用，再验证并 Apply。起始及演示文件使用当前身份，贡献包须发布与所选位置匹配的声明；仅改变路径不能重新解释已安装的声明。

进程内阶段身份为 `isos.ei_bridge.gateway`、`isos.ei_bridge.admission`、`isos.ei_cognition.builder`、`isos.ei_mission.queue`、`isos.ei_mission.planner` 与 `isos.ei_bridge.health`，保留 `@v0.2` 后缀。它们区别于公开所有者目录 ID。不注册模型／工具／学习技能／评估器占位。

<a id="hosting-公共阶段值"></a>

## 公共阶段值

```json
{
  "event_id": "01JAZQ3D5Q4N8PK1Y3V6W0M2BS",
  "run_id": "run-20261101-01",
  "backend": "robot-a",
  "observed_at": "2026-11-01T08:00:00Z",
  "kind": "resource",
  "source_node": "isos/ei_bridge/link/gateway",
  "payload": {
    "backend": "robot-a",
    "reference": "camera/front",
    "sample": {
      "text": "arm ready",
      "eos_robot_id": "robot-a"
    }
  }
}
```

| 字段 | 类型 / 单位 | 用途 | 所有者 |
|---|---|---|---|
| `event_id` / `run_id` | 字符串 | 关联证据与运行 | EI 事件生产者 |
| `backend` | 字符串 | EOS 来源身份 | 链路验证 |
| `observed_at` | UTC 时间 | 来源观测时间 | 证据来源 |
| `kind` / `payload` | 枚举 / 类型化值 | 观测分类与内容 | 感知准入 |

<a id="hosting-阶段目录与端口"></a>

## 阶段目录与端口

下表对应 `ei/core/system/stages.py` 的六个已注册阶段。端口名称用于定位内部数据流；可编辑图契约仍由 IsOS 定义。

| 注册类型 | 层 / 组 | 输入 | 输出 |
| --- | --- | --- | --- |
| `isos.ei_bridge.gateway@v0.2` | bridge / link | `gateway`, `proposal` | `discovery`, `resource`, `result`, `health` |
| `isos.ei_bridge.admission@v0.2` | bridge / observations | `resource`, `hearing`, `result` | `observations` |
| `isos.ei_cognition.builder@v0.2` | cognition / context | `observations`, `body`, `memory` | `snapshot` |
| `isos.ei_mission.queue@v0.2` | mission / queue | `intent`, `result` | `selected`, `lifecycle` |
| `isos.ei_mission.planner@v0.2` | mission / decision | `selected`, `snapshot` | `proposal`, `plan_state` |
| `isos.ei_bridge.health@v0.2` | bridge / monitor | `health` | `status` |

A01 本地运行时拒绝其他 run 的事件、未来或无效时间戳，以及接收时超过 300 秒的事件。Resource 准入要求 `sample.text` 和 `sample.eos_robot_id` 均为非空字符串。拒绝诊断带稳定代码、源节点和事件 ID；校验失败后，修正事件可以复用该 ID。

<a id="hosting-运行值"></a>

### 运行值

| 值或设置 | 类型 / 单位 | 用途与默认值 | 验证、所有者与兼容性 |
|---|---|---|---|
| `resource` | EOS 有类型资源引用与样本 / 源单位 | 证据；无默认值。 | EOS 拥有 payload；link 验证来源和 schema；未知引用不能变成能力。 |
| `discovery` | 完整的 EOS 资源/能力发现代际 / 无 | Link 就绪及精确绑定；完整代际完成前不存在。 | Link 原子发布；部分或冲突的发现默认拒绝；底层 protobuf 字段由 EOS 拥有。 |
| `body` | 已验证的 EOS body 快照 / 源单位 | 可选硬件上下文；发现前不存在。 | EOS 拥有物理描述；link 验证 robot 和资源身份后才交给 context。 |
| `observations` | 有界序列/快照 / 源单位 | 提供给 context 的证据；有效但尚无证据时为空。 | Perception 管理准入、排序、合并、省略计数；新观测变体需要准入策略。 |
| `snapshot` | 有界上下文文档 / token | 供模型读取的状态；允许空的可选区块。 | Context 管理总 token 预算和确定性排序；不含原始秘密或无限媒体。 |
| `intent` / `selected` | Mission 文档与修订 / 无 | 操作员请求与已选工作；队列空时不存在。 | Missions 管理身份、来源、优先级、版本和 checkpoint；拒绝过期修订。 |
| `lifecycle` | Mission ID、修订和状态转移 / 无 | 传递 Mission 变化；发生转移前不存在。 | Missions 管理单调修订和持久 checkpoint；同 ID 重复转移幂等，冲突失败。 |
| `proposal` | 有类型的规划 primitive 引用 / 无 | 候选动作；无默认值。 | Decision 解析模型输出；必须引用 backend、device、primitive、version 和参数；没有执行权。 |
| `plan_state` | Plan ID、修订、阶段和结果 / 无 | 报告规划进度；选中 Mission 前不存在。 | Decision 管理；无效转移和过期修订失败，模型超时不算成功。 |
| `result` | EOS 操作 ID 与终结状态 / 无 | 反馈；无默认值。 | EOS 管理终结操作语义，link 验证身份；超时和取消不是成功。 |
| `health` | 后端状态 / 无 | 报告连接降级。 | 后端监控拥有；无 EI 紧急锁存或重置。 |
| `status` | 健康状态 / 无 | 面向操作员的监控投影；初始化为不可用。 | Monitor 管理状态转移；过期或部分 backend 状态不能映射为健康。 |

本地 `StageValue` 是 Python 对象而非独立服务器线协议。示例是其便于阅读的投影；实际 `payload` 使用 `StagePayload(kind, fields)`，还带默认当前 UTC 的 `received_at`。

当前注册的上下文路径为部件格式化 → 上下文编译器 → 模型推理 → 语义动作转换器。原 `cognition/perception/admission`、`cognition/intent/context`、`cognition/state/arm_status` 和 `cognition/context/builder` 图节点类型已移除。内部观测存储与下述进程内阶段 API 保留为库组合，不再注册这些已移除的图节点。参见[上下文节点][doc:nodes.ei.cognition.context]和[转换器][doc:nodes.ei.bridge.command]。

<a id="direct-stage-calls"></a><a id="doc-sdk-ei-worker-direct-stage-calls"></a>

## 直接阶段调用

ei/core/system/node_runtime.py 中的处理器接受进程内 input 调用，其值为 port 与 payload（也可用 data）。下列调用不建立图路由，不替代持久 Mission 服务，也不授予执行器权限。

**GatewayStage：** 接收所有者注入的资源、健康和操作结果记录。直接调用 `GatewayStage` 时，输入必须是对象，包含 `owner:"eos"`、距当前时间不超过五分钟且未来不超过一秒的带时区 `source_time`。以选定的 `run_id` 构造 `GatewayStage` 时，输入必须与之匹配；未提供时不检查运行身份。整个 JSON 记录上限为 65,536 字节。有效记录在对应类型端口原样输出；所有者、运行、时间、大小错误或停止状态均被拒绝。读取不会触发 EOS 操作。

**QueueStage：** QueueStage 从待处理意图中选择最高优先级任务。意图要求 mission_id（1–128 字符）、text（1–4096 字符），priority 为可选整数，默认 0，范围 −100 至 100。直接调用者可设置 capacity（默认 8，范围 1–256）；重复 ID 或容量耗尽被拒绝。result 必须指向队列中的任务，state 为 completed、failed 或 cancelled；处理器发出 lifecycle 记录并选择下一任务。相同优先级保持插入顺序。Stop 清空本地队列并关闭输入。

**PlannerStage：** 直接 `PlannerStage` 处理器接受带非空 `mission_id` 的选中任务，以及 `text` 不超过 65,536 字节的上下文快照。缺少已验证模型提供者时，它输出 `state:"abstained"`、`reason:"missing_model"` 的 `plan_state`，绝不伪造运动。注入提供者必须附带精确模型文件和 SHA-256 摘要；构造及每次调用前均检查。提供者必须返回非空 `plan_id`、1 到 `max_steps` 条短步骤字符串，以及含非空 `backend`、`device`、`primitive`、`version`、`target_id`、对象 `arguments` 和未来带时区 `expires_at` 的提议。`max_steps` 默认 8（范围 1–64），`deadline_ms` 默认 1000（范围 1–30000）。无效或超时输出在发出前被拒绝。`ei-config` 将此目录类型标为需要已验证模型，并以 `missing_model_package` 拒绝图选择；此独立阶段不声称包到图的规划器接线。Stop 关闭输入。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [上下文、推理与任务执行][doc:design.ei]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/core/ei</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [外部服务发现与观测准入](bridge_cn.md)
  - [上下文与提示词组装](context_cn.md)
  - [决策：从 Mission 语义到原语执行](decision_cn.md)
  - [模型客户端与推理生命周期](inference_cn.md)
  - [EI 库接口](library_cn.md)
  - [记忆与召回](memory_cn.md)
  - [任务调度与生命周期](mission-queue_cn.md)
  - [Python 节点发现与本地路由](node-host_cn.md)
  - [EI 节点编写与发现](node-sdk_cn.md)
  - [任务运行时的监督与恢复](supervision_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.ei]: <../ei_cn.md>
[doc:interfaces.server.isos.ei-to-eos-projection-compatibility]: <../../../api/server/isos_cn.md#doc-interfaces-server-isos-ei-to-eos-projection-compatibility>
[doc:nodes.ei.bridge.command]: <../../node/ei/bridge/command_cn.md>
[doc:nodes.ei.cognition.context]: <../../node/ei/cognition/context_cn.md>
[doc:project]: <../../../../README_cn.md>
[doc:sdk.ei.authoring]: <node-sdk_cn.md>
[doc:sdk.ei.worker:en]: <../../../../docs/specs/core/ei/worker.md>
[doc:sdk.node.graph-edges]: <../../../api/node/data-and-connections_cn.md#doc-sdk-node-graph-edges>
<!-- doc-links:end -->
