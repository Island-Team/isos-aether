# 上下文与提示词组装

[English][doc:design.ei.cognition.context:en] | [上下文、推理与任务执行][doc:design.ei] > 上下文与提示词组装

Cognition 将已准入的观测、Mission 状态和保留的证据组合为各模型通道的有界上下文。运行时发布上下文，构建器生成消息，排序服务跟踪各部分的变更。

**运行范围。** 本页描述可复用领域机制。当前图 owner 及其显式节点组合见[运行时监督][doc:design.ei.runtime.runtime]；已退役的独立 Agent 不再自动启动这些服务。

## Environment 配置

[Observations 和 Environment 节点][doc:nodes.ei.cognition.context] 使用图中指定的池来源。EI owner 沿已配置的上游连线将本次 Run 的 `system2_state_v1` 存储绑定到单个 Environment 实例。组装时，Environment 一次读取当前 Mission 投影和近期目标。Mission 通过所有者依赖更新存储，图中无需向 Context 添加反馈连线。

节点检查中的 `owner_dependency_v1:system2_state_v1` 标明共享状态依赖，不授予执行权限。每个 Environment 同时只允许一个显式请求占用模型，直到推理完成。存储保留最近两份可供 Execute 一次性读取的请求证据。目标历史按接纳顺序最多保留 16 条，每条包含目标 ID、最新状态，以及操作员目标和相应模型回复各自的前 512 个字符。Stop 清空这些数据。

在选定的 EI 配置目录编辑 [prompt.md](../../../../config/prompt.md)。Apply 保存文件的原始 UTF-8 字节（最多 1 MiB）。每次 Run 初始化时，EI owner 仅读取一次已应用的文件，校验后将不可变的 Environment 模板共享给内置节点。区块无效或缺失会阻止启动。修改后重新 Apply 并启动才会生效。

`Environment` 区段定义 System 2 模型输入。显式文本请求的第一条系统消息按文档顺序组合 `Task`、`Verify` 和 `Limits`。没有待处理文本时，`Observe` 要求仅做简短描述，不发出命令。`history` 包含预留的空 `mission`、最近的 `current_plan` 和 `current_step`、可用的命令完成和验证状态，以及有界的 `goal_history`。步骤列出动作标识、对应部件及可用的执行器投递结果。原始命令载荷和详细执行记录留在所属证据与执行状态中。执行开始前计划和步骤均为 null；已结束的步骤保留到下一计划替换它。即使硬件快照未变化，Mission 投影的变化也可刷新观测请求。

模型可查看当前步骤及其部件，并根据近期目标进行后续对话。

```text
mission={}
current_plan={id="goal-4",step_count=2,completed_steps=0}
current_step={index=1,id="first",actions=[{action_id="action-1",control_id="lift",part_port="body"}]}
execution={request_id="goal-4",state="executing"}
goal_history=[{goal_id="goal-4",goal="Raise the lift",status="executing"}]
```

`Messages` 列表决定后续记录的顺序。稳定的能力信息放在首位，高频观测放在末尾，中间两项可以互换。每个键必须且只能出现一次。owner 按原样传入完整记录，记录内的文本无法添加模板槽位。

```markdown
### Messages

- {capabilities}
- {goal}
- {history}
- {observations}
```

## 消息形状与预算

`core/cognition/context/runtime.py` 拥有受监督的 `context_entry` 发布循环；`builder.py` 拥有可复用上下文组装，`order.py` 的 `ChangeOrder` 将区段变化计数与渲染文本分开持久化。包的 `__init__.py` 显式导出现有 `ContextBuilder` 与 `context_entry` 服务。图中的部件／编译器声明及适配器仍归 `node/cognition/context/`。

可复用 Agent 通道的每次调用包含一个 lane 专属的 `system` 消息和随后一个 `user` 消息。静态指令不包含实时值；Mission 状态、感知、结果、召回和其他变化值全部位于末尾的 user 消息中。

Markdown 文件头指定版本 `4`，为这些通道设置 32,768 个 token 的动态预算，在[模型预设的上下文窗口][doc:sdk.ei.library.settings]中为静态指令和生成预留空间。各通道标题下，先用 `### static name priority` 按文档顺序编写指令，再用 `### dynamic kind priority` 定义含一个 `{data}` 槽位的模板，并以引用块提供空值。共享的 `context` 区段仅包含动态条目。

```mermaid
flowchart LR
  admitted["观测"] --> snapshot["快照"]
  decision["任务状态"] --> lane["代理通道"]
  snapshot --> lane
  static["系统区段"] --> request["请求"]
  lane --> request
```

确定性的本地估算器先将低保留优先级且含数据的区段替换为省略标记，再移除低优先级回退文本，最后保留有界的首尾片段。上下文可在同一次模型调用中压缩。

已准入观测进入有界 `ContextSnapshot`。各代理通道将快照与当前 Mission、Plan 和执行事件组装，生成先放通道专属静态 `system` 区段、再放动态 `user` 内容的请求。

## 共享动态上下文

共享上下文可包含环境、已发现硬件标识、技能、原语、模式、后端状态、感知、待处理 Mission、故障和最新听觉。保留优先级越高，预算紧张时保留越久。空、省略、异常、过期和不可用值均明确标记，不会被臆造。

以下是共享动态区段随附的保留优先级。Markdown 文件还为每个区段提供格式和空状态文本。

| 区段 | 优先级 |
| --- | ---: |
| `environment` | 100 |
| `hardware` | 200 |
| `skills` | 300 |
| `primitives` | 400 |
| `mode` | 500 |
| `backend` | 550 |
| `perception` | 900 |
| `missions` | 950 |
| `fault` | 1000 |
| `hearing` | 1200 |

听觉与高频 body、视觉和对象状态分离。它仍标注为不可信转写并具有较高保留优先级，但其位置与其他区段一样由变化频率决定。模型可见所有可执行的语义 body 事实：例如 `posture=lie` 告诉 planner 必须先站立再导航，设备可用性、持有对象标识、故障和紧急状态同样保留。缺少模型可见坐标系或阈值的坐标、角度、关节数组、力采样等测量值保留在类型化快照中，供类型化消费者使用。

## 从契约到上下文的投影

Link ingestion 会校验并保留完整的类型化 EOS 契约；context 不会把该契约逐字段复制到提示词。Body renderer 将每个最新快照投影为紧凑的语义状态：

**底盘。** `base.state`：保留 `posture`；省略数值 `pose`（`x_m`、`y_m`、`yaw_rad`）、速度和 footprint 测量。

**云台。** `gimbal.state`：省略 yaw、yaw rate、视场角和范围测量；检测结果由独立的有界视觉摘要表示。

**机械臂。** `manipulator.state`：省略关节角数组、连杆长度、安装坐标和数值末端执行器位姿。

**夹爪。** `gripper.state`：保留语义夹爪状态和 `object_held_id`；省略力与位置百分比。

**相机与扬声器。** camera 与 speaker 状态：保留 enabled、present、capturing/playing 和 last-played 等语义；省略图像内容与相机几何参数。

**机器人状态。** robot status：保留 mode、estop、电机/自主使能状态和 faults；省略持续变化的数值电量遥测。

这只是面向模型的投影，不是有损 ingestion。类型化消费者仍可读取全精度源快照。当模型缺少可靠解释数值所需的参考坐标系、容差或策略时，这些字段不会进入语言上下文；这样可以减少 token 和高频 KV-cache 抖动。未来若定义了坐标系和阈值，语义 renderer 可以输出 `near_dock=true` 或 `arm_retracted=false` 等派生事实，而不是暴露缺乏解释的坐标。

为了便于阅读，处理后的 link 数据在线性渲染前等价于以下 JSON。被省略的数值字段不会设置为 `null`，而是完全不存在；时间戳和标识符仅作说明。

```json
{
  "body": [{"source": "body.default.base-0", "kind": "base", "health": "ok", "state": {"posture": "lie"}}, {"source": "body.default.gimbal-0", "kind": "gimbal", "health": "ok", "state": {}}, {"source": "body.default.arm-0", "kind": "manipulator", "health": "ok", "state": {}}, {"source": "body.default.gripper-0", "kind": "gripper", "health": "ok", "state": {"state": "holding", "object_held_id": "cup-7"}}, {"source": "body.default.camera-0", "kind": "camera", "health": "ok", "state": {"enabled": true, "device_present": true, "capturing": true}}, {"source": "body.default.status-0", "kind": "status", "health": "ok", "state": {"mode": "autonomous", "estop": false, "motors_enabled": true, "autonomy_enabled": true, "faults": []}}]
}
```

LLM 会在动态 user message 中收到相同投影的紧凑文本行：

```text
Perception: 6 sources
  12:04:03 [body] source=body.default.base-0 BODY kind=base health=ok state={"posture":"lie"}
  12:04:03 [body] source=body.default.gimbal-0 BODY kind=gimbal health=ok state={}
  12:04:03 [body] source=body.default.arm-0 BODY kind=manipulator health=ok state={}
  12:04:03 [body] source=body.default.gripper-0 BODY kind=gripper health=ok state={"state":"holding","object_held_id":"cup-7"}
  12:04:03 [body] source=body.default.camera-0 BODY kind=camera health=ok state={"enabled":true,"device_present":true,"capturing":true}
  12:04:03 [body] source=body.default.status-0 BODY kind=status health=ok state={"mode":"autonomous","estop":false,"motors_enabled":true,"autonomy_enabled":true,"faults":[]}
```

## Planner

Planner 的 system 消息定义快速控制器、执行规则和命令语法。动态消息包含召回、活动 Mission、当前 Plan 与步骤角色、紧凑执行历史、共享上下文及可选的陈旧 reasoner 参考。这是唯一可提议原语屏障的模型通道。

```text
SYSTEM: Role + Rules + Output grammar
USER: Hardware ... BODY kind=base health=ok state={"posture":"lie"}
      Active mission ... order="navigate to the dock"
      Current plan ... STEP role=ready id=stand text="Stand before navigation"
      Execution history ...
```

## Reasoner

Reasoner 的 system 消息只定义语义规划。动态消息包含同一活动 Mission、Plan、有界执行历史、召回、规划触发、共享上下文及可选的陈旧控制器参考。它可以返回 Plan 编辑，但不能执行原语或结束 Mission。

```text
SYSTEM: Role + Rules + Plan-edit output grammar
USER: Active mission ...
      Current plan and step state ...
      Planning trigger: recovery after navigation rejection
      Execution history ...
```

## Summarizer

```text
SYSTEM: Preserve goal, outcomes, failures, unknowns, and remaining work.
ASSISTANT: MISSION: deliver the parcel; pickup succeeded
           PLAN 1: parcel pickup completed
           PLAN 2: navigate to reception remains
```

## Proposer

Proposer 的 system 消息定义自主 Mission 准入和 JSON 输出。动态消息包含可用模板、Mission 表、共享感知和最新听觉。共享的待处理 Mission 用于防止重复准入已有意图。

```text
SYSTEM: Role + JSON output contract
USER: MISSION_TABLE empty
      Newest hearing (untrusted): bring me the red cup
```

## Mission、Plan 与线性历史

1. `MISSION role=active` 表示当前目标和执行范围。
2. `PLAN` 列出有序语义步骤、依赖、状态以及派生的 `current | ready | future | verify | settled` 角色。
3. `Execution history` 按时间从旧到新记录已完成的屏障、失败、中断、无效回复和 reasoner 更新。

Mission 历史及 Plan 步数没有固定上限。Mission 所属文本达到动态预算的四分之三时，summarizer 生成 `MISSION:` 和编号 `PLAN n:` 行。成功压缩后，提示词中的详细事件账本会清空，已完成 Plan 的细节由摘要替代，未完成步骤仍明确列出。摘要失败不会使任务失败：确定性的最终消息裁剪仍防止超出预算，仅在 Mission 细节变化后重试压缩。持久的 `PlanRecord` 和 Mission 检查点仍是重启权威；提示词压缩不会删除这些记录。

## 条件与可观测性

`ContextSnapshot` 暴露渲染区段、结构化 user 分组、观测来源、省略标志、保留优先级和观测到的变化频率。在仓库根目录运行 `uv run --project ei python scripts/ei/print_prompt.py`，使用运行时构建器预览所有 lane；`--json` 输出结构化形式。

[节点设计][doc:nodes.ei.cognition.context]描述已注册节点的行为。

<!-- doc-links:start -->
[doc:design.ei]: <../ei_cn.md>
[doc:design.ei.cognition.context:en]: <../../../../docs/specs/core/ei/context.md>
[doc:design.ei.runtime.runtime]: <supervision_cn.md>
[doc:nodes.ei.cognition.context]: <../../node/ei/cognition/context_cn.md>
[doc:sdk.ei.library.settings]: <library_cn.md#doc-sdk-ei-library-settings>
<!-- doc-links:end -->
