<a id="bridge-命令转换"></a>

# 转换模型答案并提交机器人命令

[English][doc:nodes.ei.bridge.command:en] | [接收与转发 EI 观测和事件][doc:nodes.ei.bridge] > 转换模型答案并提交机器人命令

**节点声明** [`translator`](../../../../../ei/node/bridge/command/translator/__init__.py)、[`robot`](../../../../../ei/node/bridge/command/robot/__init__.py)、[`dispatch_event`](../../../../../ei/node/bridge/command/dispatch_event/__init__.py)

EI 命令桥通过 EOS 提交已准入的模型答案。转换器先将模型结果与对应请求匹配，再输出原语提案。对在一个会话内完成观测、推理和提交的图，仍可使用已有的机器人节点。

## ei.bridge.command.translator@v0.2

此已实现的 EI 软件节点将严格模型输出转换成一个显式配置的原语提案，位于 `ei/bridge/command/<id>`。节点不进行网络 I/O、能力发现、规划或执行器提交。运动仍须通过 EOS Dispatcher 准入；当前内置节点尚无可执行的 translator 到 gateway 路由。

声明位于 [`translator/__init__.py`](../../../../../ei/node/bridge/command/translator/__init__.py)，也在同一文件中声明节点设置。`translator/runtime.py` 拥有确定性转换行为。

### 端口、载体与可用性

<!-- ei-node:ei.bridge.command.translator@v0.2:ports:start -->

| 方向 | 端口 | 数据类型 | 数据类 | 载体 / 交付 | 连接 / 必需 |
| --- | --- | --- | --- | --- | --- |
| 输入 | `request` | `model_request@v0.2` | event | `in_process` / `event` | many / true |
| 输入 | `result` | `model_result@v0.2` | event | `in_process` / `event` | many / true |
| 输出 | `proposal` | `primitive_proposal@v0.2` | event | `in_process` / `event` | many / false |

<!-- ei-node:ei.bridge.command.translator@v0.2:ports:end -->

```mermaid
flowchart LR
    C[上下文编译器] -->|request| T[转换器]
    C -->|request| M[模型推理]
    M -->|result| T
```

[上下文编译器][doc:nodes.ei.cognition.context] 将请求同时发给转换器和[模型推理][doc:nodes.ei.cognition.model]。模型推理将结果送回转换器。

转换器的 `request` 输入设置唯一当前推理请求，并启动本地单调时钟期限。`running` 快照不产生输出，包括请求分发尚未设置当前请求时。其他结果必须匹配当前请求、运行标识和应用修订。只有显式输入驱动发布，无计时器或固定输出频率。就绪表示本地准入开放。

### 设置

<!-- ei-node:ei.bridge.command.translator@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `target` | string | — | true | — |
| `primitive` | string | — | true | — |
| `version` | string | — | true | — |
| `backend` | string | — | true | — |
| `device` | string | — | true | — |
| `argument_schema` | object | — | true | — |
| `deadline_ms` | integer | `60000` | false | 1..300000 |
| `proposal_ttl_ms` | integer | `1000` | false | 1..30000 |
| `max_requests` | integer | `256` | false | 1..4096 |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.bridge.command.translator@v0.2:settings:end -->

所有绑定字段必填。`target`、`primitive`、`version` 必须与语义动作完全一致。`backend`、`device` 仅取自操作者配置。标识字符串使用共享 ASCII 标识格式，最多 128 字符；`version` 是最多 32 字符的非空字符串。未知设置拒绝。

`argument_schema` 必填，是对象 JSON Schema，仅支持 `type`、`properties`、`items`、`required`、`additionalProperties`、`minimum`、`maximum`、`enum`、`minItems`、`maxItems`、`minLength`、`maxLength`、`minProperties`、`maxProperties`、`description` 和 `title`。根类型必须为 `object`；每个显式对象类型必须设置 `additionalProperties:false`。引用、正则表达式和组合关键字拒绝。紧凑 schema 最多 8192 UTF-8 字节，嵌套 schema 最多八层。应选择符合原语的数值与集合边界。此 schema 验证参数，不证明硬件能力存在。

`deadline_ms` 限制从请求准入到接收结果的时间。`proposal_ttl_ms` 从接收时刻计算提案的 UTC 过期时间。`max_requests` 限制节点生命周期内全部已准入请求标识。过期、被替换和已完成标识仍保留，不逐出；耗尽后需要新节点/运行。这些是本地非持久围栏，不是 EOS 操作去重。

### 载荷与行为

[共享认知类型][doc:types.cognition] 和规范[语义动作 schema](../../../../../contract/foundation/schemas/node/semantic_action.v0.1.schema.json) 拥有复用载荷字段。推理文本必须恰为一个符合 `semantic_action@v0.1` 的 JSON 对象，不允许 Markdown 围栏、额外字段、重复键或非有限数。动作的 `request_id`、`context_id` 都必须等于当前请求 ID。`action_id` 是模型提供的标识，不授予执行权限，也不替代请求围栏。只有 `completed`、`finish_reason:"stop"` 且无错误的推理可产生提案。参数必须符合配置 schema。

新准入的唯一请求替换原当前请求。相同请求重放为空操作，包括完成或替换后；它不会重新设置当前请求或刷新期限。已准入请求 ID 的内容发生变化则拒绝。不同请求/运行/修订、超时、不完整或失败推理以及未支持的目标/原语/版本均拒绝，不产生提案。接收成功后先消耗当前请求再发布。完全相同的已接收结果重放为空操作；同一 ID 的结果内容变化则拒绝。重复轮询和相同编译重放都不能重复提案。错误通过 owner 输入失败边界呈现。

owner 图分发同步且不具事务性。推理忙碌时，新编译可能在转换器已经设置新 ID 后失败，也可能在设置前失败，取决于图遍历顺序。未提交的请求不会产生提案。部分分发失败后应先完成或取消已有推理，再使用新的编译 ID。请求围栏检查身份和本地请求期限，不在执行时重新检查上下文片段的源新鲜度。此提案边界不提供自动迭代或事务提交保证。

提案沿用 `primitive_proposal@v0.2`：配置的 backend、device、primitive、version、`target_id`，验证后的 arguments，以及带时区的 UTC `expires_at`。这是需要下游执行记账和 EOS 准入的本地提案，不是可执行硬件命令。本切片不提供 Mission 调度或自动迭代。

### Stop

Stop 在节点锁下关闭准入并清除当前请求，无阻塞 I/O。Stop 后输入拒绝，就绪变为 false。已发布提案由下游处理生命周期；本地 Stop 不代表 EOS 物理 Stop。

<a id="doc-nodes-ei-bridge-command-eibridgecommandrobotv02"></a>

## ei.bridge.command.robot@v0.2

紧凑的 System-1 会话在一个通用节点内部完成确定性上下文构建、HTTP 推理、严格 JSON 动作校验、EOS Dispatcher 提交和下一次观测读取。EI 不固定机械臂、底盘、升降机构或夹爪名称；可用控制由已准入快照描述。

| 端口 | 方向 | 精确类型 | 行为 |
|---|---|---|---|
| `goal` | 输入 | `text_message@v0.1` | 保留目标直到替换或运行 Stop；拒绝空文本、冲突和乱序来源事件。 |
| `snapshot` | 输入 | `robot_snapshot@v0.1` | 唯一已编排 EOS 状态快照来源；每轮自动读取。 |
| `image` | 可选输入 | `image_frame@v0.2` | 同一 EOS owner 的 `eos.interface.egress.image_snapshot@v0.2.frame` 图像导出；推理前自动读取；仅支持符合既有边界的 JPEG。 |
| `start` | 输入 | `model_control@v0.2` | `request_id` 启动有限会话；重复会话 ID 不会重新启动。 |
| `stop` | 输入 | `model_control@v0.2` | 取消推理并禁止继续下发。 |
| `result` | 输出 | `model_result@v0.2` | 推理诊断证据，不代表任务成功。 |

静态声明中输入均为可选；运行准入要求唯一 EOS `snapshot` 连接和已归属的目标来源，Start 还要求目标和 owner 安装的路由。图设置不能指定任意 socket。目标、快照和图像输入均显式声明 Unix-socket 桥接端口、精确来源契约和路由声明。无需定时器节点或反馈边。owner 通过 `/v1/observe` 读取 `snapshot`，通过有运行围栏的二进制媒体通道读取可选 `image`，通过 `/v1/command` 指定 Dispatcher、部件和精确硬件载荷；EOS 始终负责执行权限，模型不能选择另一个 EOS owner。

`RobotSettings` 继承[模型推理][doc:nodes.ei.cognition.model]，但默认 `enable_thinking:false`。**Direct** 模式将现有开关设为 `false`，请求提供方禁用思考；**Thinking** 模式设为 `true`，启用提供方推理。两种模式共用上下文、动作 schema 和 EOS 准入。开关通过 `chat_template_kwargs.enable_thinking` 发送，是否生效取决于模型服务器支持。推理文本不会进入机器人上下文或成为动作。另有 `max_iterations:8`（1–100）、`observation_timeout_seconds:5`（0.1–60）、`max_snapshot_age_ms:5000`（1–60000）。同时仅运行一个会话，每次运行保留 `max_sessions:256`（1–4096）个会话身份。推理和观测轮询间隔 50ms，这是控制面轮询，不是机器人伺服循环。原始测量时钟和来源保留在嵌套载荷中。过期成员会省略并诊断；每个控制只依赖其 `prerequisites` 中的成员。每次命令结算后先读取基线快照，下一次推理必须等待后续新发布。

机器人节点为其私有直接推理会话公开 `max_image_bytes`（默认 2097152，范围 1–4194304）和 `max_request_bytes`（默认 4194304，范围 1024–8388608）。这些有限预算允许使用完整分辨率 JPEG，不进行缩放；操作者可以降低预算以调整性能。既有公开 `model_request@v0.2` 图输入仍保持 262144 字节图像和 524288 字节请求限制。机器人通过 EOS 签发的二进制媒体票据读取选定图像，先关闭流并释放池资源，再进行推理；其他可用 agent 相机保留独立 vision pool。重新绑定图像接口的 `data` 资源可选择模型相机。自由／观察相机由 UI 图路由。图像读取被拒绝或停止时，不会提交模型控制命令。

`capabilities.controls` 描述稳定 `id`、owner 本地硬件 `node`、`port`、`dispatcher`、`part_port`、精确 JSON `schema`、物理含义、单位、坐标系、正方向及可选前提。可选 `stop_payload` 是精确中立命令。上下文顺序为固定指令、排序后的能力定义、保留目标，最后是当前可用控制 ID、确定性的位姿/关节/通道语义摘要、请求身份、易变观测、诊断和图像；这样跨轮保留可复用前缀，实际缓存命中仍由模型服务器决定。语义表达使用确定性 JSON 和物理元数据，不调用第二个模型编造状态。缺失速度、抓取判定和不支持部件不会被填零。

易变后缀还包括 `session`（身份、当前／最大轮次、本目标下已提交与已完成的命令计数）及一条 `last_action` 证据，包含实际提交的控制 ID／载荷、目标身份、会话／轮次和 EOS 回执；未下发的模型提议不能填入此记录。完成回执只计数 EOS 命令边界，不代表目标成功。未知、拒绝或失败结果会显式保留，并仍然终止自动迭代，绝不重放。模型据此区分已经执行的一次性请求与仍需观测和动作的任务。

动作反馈最多 8192 个编码字节。超大载荷会显式省略并保留 SHA-256 身份，不伪造替代值；回执只保留身份／结果字段，不包含推理文本。同一 Run 中，同一目标的最新记录与计数会保留，替换目标时清空。旧目标的在途命令结算不能进入新目标的反馈。这些字段位于固定指令、能力和保留目标之后，保留可复用提示前缀；它们不构成独立目标成功评估器。

模型只返回 `{request_id,snapshot_id,control_id,payload}` 或 `{request_id,snapshot_id,done:true}`。拒绝重复键、非有限数值、多余字段、身份不匹配、未知控制、缺少前提和 schema 错误。推理后再次检查能力定义和前提；新目标会使未下发动作失效。带 `lease_ms` 的移动命令最多一秒。EOS `completed` 仅代表适配器命令边界完成，不证明物理任务成功。拒绝、失败和不确定传输都会结束会话，绝不重放。`done:true` 显示 `model_done` 和 `verified_success:false`；达到轮次上限显示 `iteration_limit`。

带图像推理请求准入后，`status.last_model_image` 记录请求 ID、尺寸、编码、解码字节数、JPEG SHA-256 和原始样本元数据。此有界诊断可以标识请求准入时的精确图像，不保留或记录其 base64 正文；它不表示提供方检查了每个像素或验证了任务完成。

显式会话 Stop 对此节点的本次 Run 单调生效，即使在空闲或首次动作前接受，也会拒绝后续所有 Start，防止 HTTP 乱序投递重新启动控制。只有新 Run 才创建新的准入栅栏。会话 Stop 取消本地推理，并在已释放命令结算后，对本次会话触及的每个 Dispatcher 调用 EOS `stop_dispatcher`。响应保留为 `physical_stop`；拒绝、失败或不确定传输保留为 `stop_error`。已停止的 Dispatcher 不能通过再次 Start 恢复，必须重新 Run。建议将关联部件放在一个 Dispatcher 中，以一次有界交换完成 Stop。缺少 Dispatcher Stop 绑定的直接库宿主可提供中立 `stop_payload` 后备命令，失败同样保留。Stop 不能撤销已经接受的动作，整个运行的 Stop 仍是最终 owner 生命周期边界。owner 交换超时最多为节点 Stop 超时的一半，且不超过两秒。

## `ei.bridge.command.dispatch_event@v0.2`

`ei.bridge.command.dispatch_event@v0.2` 通过声明的端口发送命令的 `event_id`。

此 SDK 命令桥的 `text`（模型答案）、`context`（已准备上下文）、`intent`（目标替换）均采用相同的 `text_message@v0.1`。`snapshot` 使用 `robot_snapshot@v0.1`，`stop` 使用 `model_control@v0.2`。节点不运行模型、不调用 EOS 私有命令接口。`command` 输出采用 `robot_command@v0.2`，通过已准入 EI→EOS Unix 通道连接 `eos.interface.ingress.command_event@v0.2`；本地 `feedback` 继续使用同一文本类型。

答案必须严格为 `{request_id,snapshot_id,control_id,payload}` 或 `{request_id,snapshot_id,done:true}`。命令桥从已准入快照解析硬件及 Dispatcher 身份，检查控制 schema、前置状态、重复键、非有限 JSON 和请求重放，然后发布类型化信封。EOS 入口通过可复用 SDK Dispatcher 能力提交；最终执行准入仍归 Dispatcher。目标替换清除旧上下文；Stop 关闭准入并发布对应 Dispatcher 的 Stop，不能撤回已准入动作。

设置：`max_snapshot_age_ms=60000`（1–60000，包含推理耗时），`max_lease_ms=1000`（1–60000），`retained_commands=256`（1–4096）、`max_feedback_bytes=8192`（512–16000 编码字节），以及 SDK 执行限制。缺失或过期的必需状态导致拒绝；不支持的部件保持缺省。非法答案仅产生有界拒绝反馈。EOS 入口保留回执，由上下文节点通过显式绑定读取；轮询不重新执行命令。

**定期直接决策。** RoboCasa 演示启用 `allow_wait`（默认 `false`）。模型返回 `{control_id,payload}`、`{wait:true}` 或 `{done:true}`。命令桥从消息封装取得请求 ID，并从已就绪的提示取得快照 ID。答案若包含任一标识，则该值必须匹配。等待决策返回关联反馈，无命令发布。

**仿真运动租约。** `derive_command_lease` 默认为 `false`，演示在上下文和命令桥同时启用。对于具备合格仿真运动元数据、且 schema 要求 `lease_ms` 字段的直接控制，面向模型的 schema 省略该租约字段，模型决策也必须省略。命令桥从控制的 `motion.step_seconds` 得出租约，向上取整至毫秒（演示为 50 毫秒），再按完整命令 schema 和已配置的租约上限校验。EOS 继续执行常规准入及仿真步长检查。 RoboCasa 演示选用底盘速度端口进行持续移动。模型可提供租约；省略时由硬件使用最长 1000 ms 的默认保持时间。模型选择本体坐标系下的速度，并可发送零速度停止。租约到期后收到的决策开启新的运动时段。

命令发布前，命令桥通过统一文本反馈 `kind:submitted`，保留请求 ID、控制 ID 和精确载荷。这仅是待结算动作证据，不是完成回执。超出反馈预算的载荷或控制身份显式省略并保留 SHA-256；实际类型化命令不变。

`target_control=false`（默认）时，命令桥准入直接类型化命令。`target_control=true` 时，`text` 仅接受有界目标答案或 `done:true`，不接受原始硬件载荷。目标必须匹配当前请求和快照，并选用具有显式运动元数据的已准入控制。[上下文目标执行][doc:nodes.ei.cognition.context.bounded-target-execution]说明支持的目标类型和反馈生命周期。两个节点须使用相同设置。RoboCasa 演示使用默认的直接命令模式。

新增 `motion` 输入使用统一文本载体传递上下文生成的有序执行步进。仅接受当前已准备目标和当前操作目标对应的步进，拒绝乱序或重复身份，且步进载荷必须为空。桥接节点根据已准备的模型目标与匹配的测量快照生成原始命令，并在发布前按当前能力 schema 和前置条件校验。模型 `text` 不能借此绕过目标准入。EOS 接收既有类型化硬件命令信封并保留最终准入权。目标替换清除未发送步进；已准入命令仍须结算。Stop 同时关闭目标和步进准入。

## 配置参考

**`ei.bridge.command.dispatch_event@v0.2`**

<!-- ei-node:ei.bridge.command.dispatch_event@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |
| `target_control` | boolean | `false` | false | — |
| `derive_command_lease` | boolean | `false` | false | — |
| `allow_wait` | boolean | `false` | false | — |
| `max_snapshot_age_ms` | integer | `60000` | false | 1..60000 |
| `max_lease_ms` | integer | `1000` | false | 1..60000 |
| `max_feedback_bytes` | integer | `8192` | false | 512..16000 |
| `retained_commands` | integer | `256` | false | 1..4096 |

<!-- ei-node:ei.bridge.command.dispatch_event@v0.2:settings:end -->

**`ei.bridge.command.robot@v0.2`**

<!-- ei-node:ei.bridge.command.robot@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `address` | string | `"127.0.0.1"` | false | — |
| `port` | integer | `8080` | false | 1..65535 |
| `model` | string | — | false | — |
| `timeout_seconds` | number | `60.0` | false | 0.1..300 |
| `max_tokens` | integer | `1024` | false | 1..8192 |
| `temperature` | number | `0.3` | false | 0..2 |
| `enable_thinking` | boolean | `false` | false | — |
| `connect_timeout_seconds` | number | `2.0` | false | 0.1..30 |
| `stop_timeout_seconds` | number | `3.0` | false | 0.1..30 |
| `retained_results` | integer | `16` | false | 1..256 |
| `max_request_bytes` | integer | `4194304` | false | 1024..8388608 |
| `max_image_bytes` | integer | `2097152` | false | 1..4194304 |
| `max_response_bytes` | integer | `1048576` | false | 1024..8388608 |
| `max_result_bytes` | integer | `65536` | false | 1024..65536 |
| `max_sessions` | integer | `256` | false | 1..4096 |
| `max_iterations` | integer | `8` | false | 1..100 |
| `observation_timeout_seconds` | number | `5.0` | false | 0.1..60 |
| `max_snapshot_age_ms` | integer | `5000` | false | 1..60000 |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.bridge.command.robot@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:nodes.ei.bridge]: <../bridge_cn.md>
[doc:nodes.ei.bridge.command:en]: <../../../../../docs/specs/node/ei/bridge/command.md>
[doc:nodes.ei.cognition.context]: <../cognition/context_cn.md>
[doc:nodes.ei.cognition.context.bounded-target-execution]: <../cognition/context/robot_cn.md#doc-nodes-ei-cognition-context-bounded-target-execution>
[doc:nodes.ei.cognition.model]: <../cognition/model_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:types.cognition]: <../../../../api/type/cognition_cn.md>
<!-- doc-links:end -->
