# 机器人上下文节点

[English][doc:node.ei-cognition.context.robot:en] | [根据机器人状态与目标构建推理请求][doc:nodes.ei.cognition.context] > 机器人上下文节点

<a id="doc-nodes-ei-cognition-context-eicognitioncontextrobotv02"></a>

基于事件的机器人图使用 `ei.cognition.context.robot_event@v0.2` 将命令与回执关联。节点接收 `eos.dispatcher.parts.control_event@v0.2` 发来的 `command_receipt@v0.2`，按 `event_id` 匹配成功、失败和不确定结果。其余端口、设置和 Stop 行为与原控制器相同。

演示图使用显式 System-1 上下文节点，读取 EOS 合并状态快照和选定的智能体相机，保留操作目标，再向独立 llama 节点发布上下文。此节点不创建推理客户端、不提交硬件命令；旧的封装式机器人节点仍可供已有图使用。

输入：`goal`、`feedback`（统一的 `text_message@v0.1`），`snapshot`（`robot_snapshot@v0.1`），`image`（`image_frame@v0.2`），`receipt`（`command_receipt@v0.2`），以及 `start`、`stop`（`model_control@v0.2`）。输出：`intent`、`text`（同一 `text_message@v0.1` 文本类型），`snapshot`、`image`、`cancel`（`model_control@v0.2`）。跨所有者输入使用已准入的 Unix 接口，本地节点使用 SDK 进程内发布；先发布快照和图片，再发布文本。`intent` 在目标替换时使旧命令上下文失效。`cancel` 同时连接 llama 取消和命令桥 Stop。

**操作身份：** 此机器人上下文与直接机器人 host 在准入首个会话前，为每个节点 Run 保留一个 [foundation 身份 root][doc:sdk.foundation]。节点拥有的命名空间策略如下：

| root 后的索引后缀 | 归属与用途 |
| --- | --- |
| `_1_<session>_<iteration>` | 从 1 开始的保留会话索引与推理轮次；外部会话 ID 仍为去重键。 |
| `_1_<session>_<iteration>_<step>` | 从 1 开始的实测目标步骤；每条命令保留其精确回执身份。 |
| `_2_<dispatcher>` | 从 1 开始的最终 Stop 分支；Stop 不请求新的随机源。 |

命令桥使用同一节点所属助手匹配步骤与 Stop。Start 前的规范 Stop 从传入 root 派生命名空间并保留物理 Stop 行为；显式传入的旧 request／step／Stop ID 保留原映射。分配失败会在消耗新会话 ID 或释放任何命令前拒绝该会话。每次推理和实测目标步进在同一 Run 内都有不同的身份；Stop 仍为终态，不确定回执不得触发分配替代命令重放。

`text` 字符串是包含 `request_id` 和有序 `messages` 的 JSON 字符串。顺序为指令、排序后的能力、保留目标、动态测量与语义摘要、命令计数和上一条回执。图片通过独立端口传递，不放进文本。所有文本端口使用相同契约，不按角色限制类型。

**会话默认设置：**

```json
{
  "max_iterations": 8,
  "request_interval_seconds": null,
  "derive_command_lease": false,
  "max_sessions": 256,
  "observation_timeout_seconds": 5,
  "max_snapshot_age_ms": 5000,
  "stop_timeout_seconds": 3,
  "max_image_bytes": 2097152,
  "max_text_bytes": 16000,
  "feedback_timeout_seconds": 90,
  "poll_interval_seconds": 0.05
}
```

**范围：** `max_iterations` 1–100；`request_interval_seconds` 设置时为 0.05–60；`max_sessions` 1–4096；`observation_timeout_seconds` 0.1–60；`max_snapshot_age_ms` 1–60000；`stop_timeout_seconds` 0.1–30；`max_image_bytes` 1–4194304；`max_text_bytes` 1024–16000 编码字节；`feedback_timeout_seconds` 0.1–600；`poll_interval_seconds` 0.01–1。SDK 队列和任务限制同样显示于节点设置。

每次只等待一条命令。轮询显式绑定的入口回执不会再次提交命令。`request_interval_seconds` 未设置时，会话应用 `max_iterations`，并在命令完成后等待新发布的观测。拒绝、不确定结果、推理失败或反馈超时会结束该有限会话，且不重放。

**定期直接控制。** RoboCasa 演示设置 `request_interval_seconds: 1.0`，并使用直接命令模式。目标生效期间，请求间隔确定何时可以发起下一次推理。每次只处理一个请求，当前请求未结算时跳过已过的调度时点。接受 `wait:true` 或拒绝提案后，可以在下一调度时点继续，无需等待运动回执。已释放命令结果不确定时，会话结束且不重放。无新鲜快照时，向模型提供空快照并省略缓存图像。推理服务报告失败后，可在后续调度时点再次发起请求。推理超时由推理服务控制。命令桥报告提交后，会话才开始计算命令反馈超时。定期模式无轮次预算，命令身份和回执仍有各自的保留上限。`done:true` 表示模型结束目标的判断，未经独立验证。

**面向模型的命令。** 演示在本节点和命令桥上同时启用 `derive_command_lease`。上下文为模型生成能力 schema。运动租约与决策准入参见[命令桥][doc:nodes.ei.bridge.command]。

操作 Stop 在当前 Run 内不可恢复，并通过图发出取消；Run Stop 继续提供所有者级隔离。`status.last_model_image` 提供尺寸、字节数、样本身份与 JPEG 哈希，不保留图片正文。

会话 Stop 在图取消及 Dispatcher Stop 结算期间显示 `stop_status:pending`。只有匹配的 EOS Stop 回执才产生 `stop_status:stopped` 和 `physical_stop`；缺失、失败或不确定回执产生 `stop_status:uncertain` 及 `stop_error`。仅取消推理不证明物理停止。多个 Dispatcher 共用入口的最新回执槽时，未观察到的较早 Stop 结果保持不确定；最终可使用所有者 Run Stop。

有状态反馈仅保留一条待结算动作，不将提交证据视为完成。实际 EOS 回执匹配后，将控制 ID、载荷、目标/会话身份和回执合成为 `last_action`，再更新提交及完成计数。结算、目标替换、Stop 清除待处理槽；迟到反馈不能准备另一个请求。旧目标的回执到达后刷新下一轮请求，不将旧动作和计数注入新目标。

已释放尝试被拒绝或结果不确定时，保留实际回执、精确错误和有界动作证据。提交计数包含这些尝试，完成计数仅在成功完成时增加。命令桥在释放前拒绝时记录 `last_feedback`，不伪造 EOS 命令回执。失败不触发自动重放。

**验证。** 在仓库根目录运行以下上下文和命令桥测试。测试通过节点运行时覆盖串行定期请求、无运动等待、观测缺失、提案拒绝、派生租约与匹配的 Stop 回执。物理停止延迟须在所选设备上验证。

```bash
ei/.venv/bin/python -m pytest -q \
  tests/ei/ei/test_explicit_robot_chain.py \
  tests/ei/ei/test_periodic_robot_context.py \
  tests/ei/ei/test_motion_session.py \
  tests/ei/ei/test_model_input.py \
  tests/ei/ei/test_robot_control.py
```

## 观测—行动任务模式

`task_control:false` 保留现有会话协议。显式开启 `task_control:true` 后，节点增加有界普通目标 FIFO、参数追问和任务轮次。默认 `task_verify_effects:false` 时，一个用户目标可以跨多轮模型决策，每轮选择一个命令、等待、追问或结束。匹配的成功适配器回执仅结算该命令，不结束整个目标，也不判断物理成功。显式 `task_verify_effects:true` 保留先前顺序计划的效果验证路径。两者均要求 `target_control:false`，调用准确的原生设备操作，不使用仿真专属目标步进。`robot_event/task.py` 拥有节点任务策略与解析，`robot_event/task_runtime.py` 组合已有 MissionSession、模型与 Bridge 接口。Mission Core 保存不透明 Plan／Turn，不解析命令或选择硬件。

**图连线：** 保留 goal、snapshot、可选 image、receipt 和 Bridge feedback。模型 `text` 接 Context `answer`，模型 `result` 接 Context `model_result`；Context `arm` 接 Bridge `context`，Context `decision` 接 Bridge `text`，移除模型 text 直接到 Bridge text 的连线。Context `text` 仍送模型，`intent`、`snapshot` 保持原目标；`cancel` 连接 Bridge Stop，`model_cancel` 连接模型 cancel，因为 Dispatcher Stop 与推理取消使用不同请求身份。模型配置 `input_protocol:"model_input/1"`，OpenAI 兼容节点已要求该模式。每轮绑定准确图片生产者、采样信息和摘要，或明确的 null 图片引用；不连可选 image 时可运行纯文字／设备状态任务。这不增加 EOS 路由或执行授权。

**紧凑任务文字与预算。** 模型侧消息使用无损记录：每行一个 `key=value`，嵌套记录为 `{key=value,...}`，数组为 `[value,...]`，字符串使用 JSON 双引号和转义，数字、布尔和 null 保持原类型。完整能力、schema 约束、来源身份、当前观测、必要任务基线和动作回执全部保留；不按当前任务筛选能力，也不静默截断观测。解析器将模型输出还原为已有类型化动作，再执行 schema 校验和 Bridge／EOS Dispatcher 准入。Proto 声明命令沿用精确注册 schema 及适配器转换，不让模型生成 Protobuf 字节。

```text
protocol="robot_task/2"
request_id="<当前请求>"
snapshot_id="<当前快照>"
kind="plan"
observation="实测姿态为站立。"
message="执行坐下。"
actions=[{control_id="<已声明控制>",payload={pose={pose="down"}},checks=[]}]
```

示例要求能力中确实声明对应控制和参数。非可信字符串的引号和换行保留转义；注释、Markdown 及未知字段拒绝。任务请求使用独立 `model_input@v0.1` 端口，线上字段归[共享推理载荷契约][doc:types.cognition]。Context 不再设置独立请求字节策略；已移除此前 `max_model_request_bytes` 设置及 2 MiB 拒绝检查，旧配置须删除该项。编码后 `request_bytes` 仅用于诊断。共享载荷／SDK 边界仍然适用；取消任务层策略不代表传输无限容量。旧 `max_text_bytes` 继续约束旧请求和短文字输出，不再约束任务输入。token 准入归[模型节点][doc:nodes.ei.cognition.model]：不再单独限制输入 token，输入与预留输出共用默认且最多 131,072-token 窗口。此值是获准的客户端窗口上限，并非工作站实时测量。必要状态不为满足预算而丢弃。模型 token 准备拒绝不会放行本轮命令；任务失败但不永久阻止新任务的显式 Start，不重试已接受动作。命令投递未知及失败硬件回执继续保持既有阻塞。

| 设置 | 默认值 | 范围／含义 |
| --- | --- | --- |
| `task_control` | `false` | 显式开启任务协议；与 `target_control:true` 同时设置会拒绝。 |
| `task_verify_effects` | `false` | true 时使用新观测验证效果；否则继续观测—行动轮次，物理效果保持未验证。 |
| `task_queue_capacity` | `8` | 1–64 个等待目标，FIFO，不抢占。 |
| `task_queue_bytes` | `65536` | 等待目标文字总量，16384–1048576 UTF-8 字节。 |
| `task_max_clarifications` | `3` | 每任务 1–8 次追问，同时受 `max_iterations` 限制。 |
| `task_clarification_seconds` | `120` | 每问题 1–600 秒，使用本地单调时间。 |
| `task_verification_seconds` | `5` | 回执后效果验证 0.1–60 秒；仅在 `task_verify_effects:true` 时使用。 |

已有 `max_iterations` 限制单任务模型轮数，`max_sessions` 同时限制保留的输入身份。输入摘要保留到新 Run；相同重放无操作，同身份不同内容拒绝。队列达到数量／字节限制时拒绝，不淘汰旧任务。最多执行一个任务，新目标不使活动任务失效。用户 Start 首次会话；模型结束、效果验证计划完成或判定不支持时可自动选择下一等待任务。失败、缺少必要准入输入、模型失败、未知结果和 Stop 均阻止推进，不自动重发物理命令。队列及最近八条任务记录仅在进程内保留，不跨 Run 恢复。

**当前生命周期限制：** 任务正在规划、执行或验证时，只要准入开放，普通新目标会进入等待队列，不替换当前任务，也不需要再按 Start。等待队列清空后任务循环退出，因此后续才到达的目标需要再次 Start。除不支持结果外，除明确的输入字节／token 准备拒绝外，当前被捕获的任务执行错误都会设置 `task_blocked`，包括尚未释放执行器命令前的计划校验失败；这会在本轮 Run 的剩余时间内关闭新目标和 Start 准入。当前没有独立的取消当前任务、暂停／恢复或重新使能操作。操作者 Stop 会关闭 Dispatcher 路径，在本轮 Run 内不可恢复。[网页控件][doc:design.isos.ui.webui] 映射这些 owner 状态。

**观测与行动闭环：** 命令模式在整个任务中保留原始目标及首次类型化基线。每轮请求包含当前观测、有界 `last_action` 中的最近实际提交动作／payload 及匹配回执，以及会话身份、轮次、已受理动作数和本地单调 `elapsed_seconds`。`last_action.settled_elapsed_seconds` 是该回执相对任务开始的结算时刻，不是物理完成时间。每个成功命令后读取回执后的基线快照，要求后续有一次新发布才继续推理；这仅检查聚合发布新鲜度，不证明每个传感器游标都更新、测量同步或物理动作完成。原生异步操作结果须通过图中独立采样的类型化观测成员提供，不能仅凭回执认定它们完成。模型根据这些证据选择下一动作；不增加设备动作名称分支、通用误差阈值或自动效果评估器。没有新观测时超时并阻止推进，不重放。

**追问输入：** 普通 `goal` 文字进入新任务队列。网页独立的“回答当前问题”按钮发送 `text_message`，其 `text` 恰好包含 `{protocol:"robot_clarification/1",request_id,text}`。协议字面值必填，`request_id` 必须匹配当前问题，`text` 非空白且最多 4096 UTF-8 字节。额外字段、旧问题、已有待处理回答，以及不在 `awaiting_clarification` 阶段的回答均拒绝。外层文字、来源、排序及 Run 规则继续生效。回答只作为下一次合并模型请求的数据，不直接释放动作。

**模型回答：** `answer.text` 使用下述紧凑 `robot_task/2` 记录（兼容接收旧 `robot_task/1` JSON），必填 `protocol:"robot_task/2"`、匹配当前轮的 `request_id` 与 `snapshot_id`（各 1–128 字符）、`kind`（`clarify`、`plan`、`unsupported`、`wait`、`done`）、`observation`（1–2048 字符）、`message`（1–1024 字符）。`actions` 默认空数组，仅 `plan` 可携带，线协议上限仍为 1–16 项。命令模式要求每轮模型决策恰好一个动作，多动作回答属于放行前的协议错误，不要求用户拆开组合目标；后续轮次继续完成剩余目标。效果验证模式保留 1–16 个顺序动作。追问的 message 是向用户显示的问题。观测文字须区分证据、推断和未知；模型文字不直接成为可信传感器快照。本次扩展显式开启的任务文字内容协议，不修改共享 text、硬件命令或回执 Schema。

**等待与结束：** `kind:"wait"` 要求空 actions 和有限 `wait_seconds`（0.05–60），使用本地单调时间；其他 kind 禁止该字段。达到该最短延迟后，节点要求新快照才再次推理，不生成命令或伪造回执。等待、追问、动作和结束均消耗 `max_iterations`（默认 8）的一轮，连续等待不能无限运行；Stop 可中断等待。`kind:"done"` 要求空 actions，以 `model_done` 结束整个目标并保持 `verified_success:false`，也允许无需动作就结束。message 是模型评估，不是独立验证。

每个动作必填 `control_id`（1–128 字符）、匹配当前准确能力 schema 的对象 `payload`，以及可选的 `checks` 数组（默认空，0–8 项；是否允许空数组由下述规则决定）。检查项必填 `member_id`（1–128 字符）、`pointer`（1–256 字符，相对该成员 payload 的 RFC6901 指针）、`operation`（`equals`、`near`、`at_least`、`at_most`）及标量 `value`（字符串、布尔或有限数）。可选有限 `tolerance` 默认零、范围 0–1，使用源字段单位的绝对容差，仅 `near` 使用。数值操作不接受布尔或字符串期望值。所有记录拒绝额外字段、重复键和非有限数；sample／时间／sequence 元数据不能作为物理效果检查。

**命令执行与可选完成检查：** `task_verify_effects:false` 时，模型提供所选控制与 payload，可以省略 `checks` 或返回 `checks:[]`。格式有效的建议检查保留在计划中供查看，不用于阻止执行；允许空的适配器完成检查声明。`task_verify_effects:true` 时，[Proto 声明控制][doc:sdk.eos.hardware.protobuf-commands]使用绑定到已准入参数的适配器完成规则，模型检查不能放宽它们，空声明在放行前拒绝；旧控制在该模式下仍要求 1–8 项模型检查。

完整回答受模型文字预算限制，最多 16000 UTF-8 字节。任何运动前预检整份动作 schema；效果验证模式还会预检证据指针。提交前复查能力身份；效果验证模式同时复查首个动作引用的测量值是否仍与模型输入一致。Bridge 独立检查 schema、前提、租约、身份及时效。每个动作使用独立派生身份，要求取得匹配的成功 EOS 回执，命令模式随后按上述规则取得新快照并再次推理；效果验证模式则等待其声明的效果证据。仅整体快照更新不够：被检查的每个成员须保留来源／类型，且源游标 sequence 增大。缺失、矛盾或过期证据仅在验证预算内等待，不因检查失败自动重发命令。 对浮点阈值检查，动作前基线仅在两次读数对阈值的判断一致时允许 1e-12 的相对舍入误差；动作后的阈值仍严格比较。

**状态与完成：** status 增加 `task_control`、`task_verify_effects`、有界 `queued_tasks` 预览、最近 `task_history`、追问时的 `question`／`clarification_request_id`、当前建议计划、动作和有界 `last_action`，以及开启验证时的 `last_verification`。状态为 `planning`、`observing`、`waiting`、`awaiting_clarification`、`executing`、`model_done`、`verifying`、`task_completed`、`unsupported`、`failed`、`cancelled`。命令模式在匹配成功 EOS 回执后累计增加 `accepted_actions` 并继续同一目标，Bridge 提交通知不能单独推动轮次；`effect_verified` 和 `verified_success` 始终为 false。`command_outcome` 为 `awaiting_receipt`、`accepted`、`rejected` 或 `unknown`，最新值也保存在任务历史中。回执缺失、丢失或投递不确定均保留为 unknown，阻止推进且不重放。显式效果验证模式仅在所选条件匹配新证据后保留 `task_completed`、`effect_verified:true`，仍不独立证明整个自然语言目标。不从条件或命令回执推断硬件静止。Stop 的确认／不确定语义不变，在 Run 内终态并关闭任务／回答准入。

外部仿真器集成图保留已有直接／目标会话；任务模式须按上述方式显式连线并 Apply，不会仅因更新 UI 就自动开启。硬件适配未暴露姿态控制时，不能因为 TeamHardware 独立原生 HTTP API 支持就执行站立／趴下。完整图、真实模型及硬件的资格验证仍与 SDK 桩测试分开。

**任务验证：** 在 `ei/` 运行 `.venv/bin/python -m pytest -q tests/ei/test_robot_commands.py tests/ei/test_robot_tasks.py tests/ei/test_proto_capabilities.py tests/ei/test_robot_context_budget.py`。SDK／模拟测试覆盖组合目标多轮推进、原生操作观测、有界等待及 Stop 中断、真实回执／payload 反馈、无需动作的模型结束、缺少新观测、参数拒绝、回执丢失／未知、投递失败且不伪造回执，以及保留的显式效果验证路径。测试不访问设备；完整真实模型及实体设备验收仍待执行。

<a id="doc-nodes-ei-cognition-context-bounded-target-execution"></a>

目标模式、步进、容差与停止条件见[有界目标执行][doc:nodes.ei.cognition.context.bounded-target-execution]。

## 配置参考

**`ei.cognition.context.robot_event@v0.2`**

<!-- ei-node:ei.cognition.context.robot_event@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `task_control` | boolean | `false` | false | — |
| `task_verify_effects` | boolean | `false` | false | — |
| `task_queue_capacity` | integer | `8` | false | 1..64 |
| `task_queue_bytes` | integer | `65536` | false | 16384..1048576 |
| `task_max_clarifications` | integer | `3` | false | 1..8 |
| `task_clarification_seconds` | number | `120` | false | 1..600 |
| `task_verification_seconds` | number | `5` | false | 0.1..60 |
| `target_control` | boolean | `false` | false | — |
| `request_interval_seconds` | number | — | false | — |
| `derive_command_lease` | boolean | `false` | false | — |
| `max_iterations` | integer | `8` | false | 1..100 |
| `max_sessions` | integer | `256` | false | 1..4096 |
| `observation_timeout_seconds` | number | `5.0` | false | 0.1..60 |
| `max_snapshot_age_ms` | integer | `5000` | false | 1..60000 |
| `stop_timeout_seconds` | number | `3.0` | false | 0.1..30 |
| `max_image_bytes` | integer | `2097152` | false | 1..4194304 |
| `max_text_bytes` | integer | `16000` | false | 1024..16000 |
| `feedback_timeout_seconds` | number | `90.0` | false | 0.1..600 |
| `poll_interval_seconds` | number | `0.05` | false | 0.01..1 |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.context.robot_event@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:design.isos.ui.webui]: <../../../../core/isos/workbench_cn.md>
[doc:node.ei-cognition.context.robot:en]: <../../../../../../docs/specs/node/ei/cognition/context/robot.md>
[doc:nodes.ei.bridge.command]: <../../bridge/command_cn.md>
[doc:nodes.ei.cognition.context]: <../context_cn.md>
[doc:nodes.ei.cognition.context.bounded-target-execution]: <target_cn.md#doc-nodes-ei-cognition-context-bounded-target-execution>
[doc:nodes.ei.cognition.model]: <../model_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.eos.hardware.protobuf-commands]: <../../../../core/eos/adapters_cn.md#doc-sdk-eos-hardware-protobuf-commands>
[doc:sdk.foundation]: <../../../../../api/node/foundation_cn.md>
[doc:types.cognition]: <../../../../../api/type/cognition_cn.md>
<!-- doc-links:end -->
