# 上下文与提示词组装

Cognition 将已准入的观测、Mission 状态和保留证据组装为有界且按模型通道区分的上下文。运行时负责发布，组装器负责渲染消息，排序服务记录区段变化。

**运行范围：** 本页描述可复用领域机制。当前图 owner 及其显式节点组合见[运行时监督][doc:design.ei.runtime.runtime]；已退役的独立 Agent 不再自动启动这些服务。

[English][doc:design.ei.cognition.context:en] · [EI 核心][doc:design.ei] · [决策][doc:design.ei.mission.decision]

## 消息形状与预算

`core/cognition/context/runtime.py` 拥有受监督的 `context_entry` 发布循环；`builder.py` 拥有可复用上下文组装，`order.py` 的 `ChangeOrder` 将区段变化计数与渲染文本分开持久化。包的 `__init__.py` 显式导出现有 `ContextBuilder` 与 `context_entry` 服务。图中的部件／编译器声明及适配器仍归 `node/cognition/context/`。

每次调用包含一个 lane 专属的 `system` 消息和随后一个 `user` 消息。静态指令不包含实时值；Mission 状态、感知、结果、召回和其他变化值全部位于末尾的 user 消息中。

内置模型预设为每个模型绑定声明默认值为 262144 的 `context_window_tokens`。`prompt.toml` 使用较小的 32768 token 动态消息预算，为静态指令和生成保留充足空间。本地估算器是确定性的，不依赖特定 tokenizer。组装时先把低保留优先级的有数据区段替换为明确的省略标记，再移除低优先级回退文本，最后保留有界的头尾片段。因此上下文增长会自动压缩，不会停止运行时，也不依赖另一次模型调用来恢复。

```mermaid
flowchart LR
  admitted["已准入观测"] --> snapshot["有界 ContextSnapshot"]
  decision["Mission + Plan + 执行事件"] --> lane["Agent lane 组装"]
  snapshot --> lane
  static["Lane 专属静态 system 区段"] --> request["system 后接动态 user"]
  lane --> request
```

## 共享动态上下文

共享上下文可包含环境、已发现硬件标识、技能、原语、模式、后端状态、感知、待处理 Mission、故障和最新听觉。保留优先级越高，预算紧张时保留越久。空、省略、异常、过期和不可用值均明确标记，不会被臆造。

听觉与高频 body、视觉和对象状态分离。它仍标注为不可信转写并具有较高保留优先级，但其位置与其他区段一样由变化频率决定。模型可见所有可执行的语义 body 事实：例如 `posture=lie` 告诉 planner 必须先站立再导航，设备可用性、持有对象标识、故障和紧急状态同样保留。缺少模型可见坐标系或阈值的坐标、角度、关节数组、力采样等测量值保留在类型化快照中，供类型化消费者使用。

## 从契约到上下文的投影

Link ingestion 会校验并保留完整的类型化 EOS 契约；context 不会把该契约逐字段复制到提示词。Body renderer 将每个最新快照投影为紧凑的语义状态：

**底盘。** `base.state`：保留 `posture`；省略数值 `pose`（`x_m`、`y_m`、`yaw_rad`）、速度和 footprint 测量。

**云台。** `gimbal.state`：省略 yaw、yaw rate、视场角和范围测量；检测结果由独立的有界视觉摘要表示。

**机械臂。** `manipulator.state`：省略关节角数组、连杆长度、安装坐标和数值末端执行器位姿。

**夹爪。** `gripper.state`：保留语义夹爪状态和 `object_held_id`；省略力与位置百分比。

**相机与扬声器。** camera 与 speaker 状态：保留 enabled、present、capturing/playing 和 last-played 等语义；省略图像内容与相机几何参数。

**机器人状态。** robot status：保留 mode、estop、电机/自主使能状态和 faults；省略持续变化的数值电量遥测。

这只是面向模型的投影，不是有损 ingestion。全精度源快照仍提供给northbound part stream 和其他类型化消费者。当模型缺少可靠解释数值所需的参考坐标系、容差或策略时，这些字段不会进入语言上下文；这样可以减少 token 和高频 KV-cache 抖动。未来若定义了坐标系和阈值，语义 renderer 可以输出 `near_dock=true` 或 `arm_retracted=false` 等派生事实，而不是暴露缺乏解释的坐标。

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

## Profile writer

Profile writer 的 system 消息定义协调 profile 语法。动态消息包含原语目录、现有 profile、Mission 和最新校验反馈，不接收无关感知。

```text
SYSTEM: TOML profile contract
USER: Primitives: base.navigate ...
      Existing profiles: unavailable
      Mission: inspect both stations
```

## Mission、Plan 与线性历史

1. `MISSION role=active` 表示当前目标和执行范围。
2. `PLAN` 列出有序语义步骤、依赖、状态以及派生的 `current | ready | future | verify | settled` 角色。
3. `Execution history` 按时间从旧到新记录已完成的屏障、失败、中断、无效回复和 reasoner 更新。

Mission 历史及 Plan 步数没有固定上限。Mission 所属文本达到动态预算的四分之三时，summarizer 生成 `MISSION:` 和编号 `PLAN n:` 行。成功压缩后，提示词中的详细事件账本会清空，已完成 Plan 的细节由摘要替代，未完成步骤仍明确列出。摘要失败不会使任务失败：确定性的最终消息裁剪仍防止超出预算，仅在 Mission 细节变化后重试压缩。持久的 `PlanRecord` 和 Mission 检查点仍是重启权威；提示词压缩不会删除这些记录。

## 条件与可观测性

`ContextSnapshot` 暴露渲染区段、结构化 user 分组、观测来源、省略标志、保留优先级和观测到的变化频率。在仓库根目录运行 `uv run --project ei python scripts/ei/print_prompt.py`，使用运行时构建器预览所有 lane；`--json` 输出结构化形式。

[节点设计][doc:nodes.ei.cognition.context]描述已注册节点的行为。

## 机器人直接控制投影

[显式机器人上下文节点][doc:nodes.ei.cognition.context.eicognitioncontextrobotv02] 拥有独立于上述 Mission 语言渲染器的消费投影。硬件直接控制需要真实关节／位姿／通道值，以及单位、坐标系和正方向，因此保留精确类型快照成员。已知位姿和关节类型生成确定性语义摘要，未知类型保持为带标签的类型化来源值；绝不根据夹爪位置推断持物。

请求顺序为固定指令与已准入能力定义、保留操作员意图，最后是可用控制 ID、实时证据、有界的上一动作回执及目标命令计数、请求身份及有界图像。测量时钟与池驻留时长分开保留。可用性仅影响易变后缀，不重排稳定能力前缀。上下文节点先通过独立端口发布所选图像，再发布文本提示；llama 节点在推理前复制图像，模型计算期间不持有池借用。每个控制的前提检查和 owner 准入独立于渲染；此消费者不替代 Mission 上下文、信念构建器或独立成功评估器。

大型物体或检测摘要报告精确省略数量，不生成检索句柄。

显式机器人任务消费者使用无损紧凑模型记录和独立大容量请求载荷。模型 token 准入独立于传输字节；完整能力、必要观测及基线证据继续保留。协议、图迁移和失败行为见所属[机器人上下文接口][doc:nodes.ei.cognition.context.eicognitioncontextrobotv02]。

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/core/ei</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [外部服务发现与观测准入](bridge_cn.md)
  - [决策：从 Mission 语义到原语执行](decision_cn.md)
  - [模型客户端与推理生命周期](inference_cn.md)
  - [EI 库接口](library_cn.md)
  - [记忆与召回](memory_cn.md)
  - [任务调度与生命周期](mission-queue_cn.md)
  - [Python 节点发现与本地路由](node-host_cn.md)
  - [EI 节点编写与发现](node-sdk_cn.md)
  - [EI Agent 运行时的监督与恢复](supervision_cn.md)
  - [EI worker 与宿主接口](worker_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.ei]: <../ei_cn.md>
[doc:design.ei.cognition.context:en]: <../../../../docs/specs/core/ei/context.md>
[doc:design.ei.mission.decision]: <decision_cn.md>
[doc:design.ei.runtime.runtime]: <supervision_cn.md>
[doc:nodes.ei.cognition.context]: <../../node/ei/cognition/context_cn.md>
[doc:nodes.ei.cognition.context.eicognitioncontextrobotv02]: <../../node/ei/cognition/context/robot_cn.md#doc-nodes-ei-cognition-context-eicognitioncontextrobotv02>
<!-- doc-links:end -->
