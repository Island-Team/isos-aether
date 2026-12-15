# Dispatcher 部件

[English][doc:node.eos-dispatcher.parts:en] | [系统架构][doc:system.overview] | [part](../../../../../crates/eos-builtin-nodes/dispatcher/parts/part.rs), [control_event](../../../../../crates/eos-builtin-nodes/dispatcher/parts/control_event.rs), [control_remote](../../../../../crates/eos-builtin-nodes/dispatcher/parts/control_remote.rs), [port derivation](../../../../../crates/eos-profile/src/lib.rs)

EOS 的 `eos.dispatcher.parts.part@v0.2` 为单个硬件输入准入命令，`eos.dispatcher.parts.control_event@v0.2` 和 `eos.dispatcher.parts.control_remote@v0.2` 则为同一机器人的多个具名部件准入命令。

<a id="doc-nodes-eos-dispatcher"></a><a id="eos-dispatcher-节点"></a><a id="dispatcher_parts_cn"></a><a id="dispatcherparts-组"></a><a id="doc-nodes-eos-dispatcher-dispatcherparts-group"></a><a id="eosdispatcherpartspartv02"></a><a id="eosdispatcherpartscontrolv02"></a><a id="验证与失败行为"></a><a id="端口接口"></a>

## 端口

每个部件只归一个 Dispatcher。硬件命令输入必须连接其获准的 Dispatcher 输出。具名部件端口的类型、数据类、载体与交付方式取自选定硬件。单部件节点在 `delta` 模式下以位置增量作为输入，并输出绝对目标。

**`command`**，单部件输入，可选图生产者，直接模式使用硬件类型，增量模式使用 `joint_delta_command@v0.2`\
接收直接目标，或接收由新鲜位置观测转换的增量。

**`request`**，多部件输入，可选连接，`robot_command@v0.2`\
接收命令封套或作用域内 Stop。`control_event` 通过本地进程内事件接收，`control_remote` 通过 Foundation Unix 数据会话接收。

**`step`**，远程多部件输入，可选连接，`robot_step@v0.1`\
接收 EI Execute 提交的一个步骤，其中每个动作对应不同硬件部件。

**选定部件名**，多部件输入，可选连接，精确硬件命令类型\
接收已准入 EOS 接口或技能的类型化命令。

**`command`**，单部件输出，必须绑定选定硬件输入，精确硬件命令类型\
向绑定的部件释放准入命令。

**`receipt`**，多部件输出，无需返回连线，`command_receipt@v0.2`\
通过 Unix 套接字事件报告保留的准入结果。

**选定部件名**，多部件输出，必须绑定选定硬件输入，精确硬件命令类型\
向绑定硬件释放准入命令。发布表示已准入，物理状态由独立观测提供。

## 类型

以下 protobuf 文本记法用于展示字段，线上格式由各载荷的 JSON v1 契约定义。 以下动态端口示例选择模拟机械臂，实际类型取决于所选硬件。

**输入 `command`**, [`joint_delta_command@v0.2`][doc:types.hardware.jointdeltacommandv02].

```textproto
joint_names: ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"]
delta_rad: [0.05, -0.04, 0.03, -0.02, 0.01, -0.01]
```

**`request`**, [robot_command@v0.2](../../../../../contract/foundation/schemas/node/robot_command.v0.2.schema.json).

```textproto
op: "stop"
event_id: "arm-1"
dispatcher: "eos/dispatcher/parts/control"
```

**`step`**, [`robot_step@v0.1`](../../../../../contract/foundation/schemas/node/robot_step.v0.1.schema.json).

```textproto
protocol: "robot_step/1"
step_id: "step-1"
dispatcher: "eos/dispatcher/parts/control"
actions {
  op: "command"
  event_id: "move-1"
  dispatcher: "eos/dispatcher/parts/control"
  part_port: "arm"
  node: "eos/hardware/mock/arm"
  port: "command"
  payload {
    joint_names: ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"]
    position_rad: [0.05, -0.04, 0.03, -0.02, 0.01, -0.01]
  }
}
```

**选定部件输入**, [`joint_position_command@v0.2`][doc:types.hardware.jointpositioncommandv02].

```textproto
joint_names: ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"]
position_rad: [0.05, -0.04, 0.03, -0.02, 0.01, -0.01]
```

**输出 `command`**, [`joint_position_command@v0.2`][doc:types.hardware.jointpositioncommandv02].

```textproto
joint_names: ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"]
position_rad: [0.05, -0.04, 0.03, -0.02, 0.01, -0.01]
```

**`receipt`**, [command_receipt@v0.2](../../../../../contract/foundation/schemas/node/command_receipt.v0.2.schema.json). 显式 `null` 对应必填的可空 JSON 字段。

```textproto
event_id: "arm-1"
ok: true
outcome: "stopped"
dispatcher: "eos/dispatcher/parts/control"
error: null
```

**`step_receipt`**, [`robot_step_receipt@v0.1`](../../../../../contract/foundation/schemas/node/robot_step_receipt.v0.1.schema.json).

```textproto
protocol: "robot_step_receipt/1"
step_id: "step-1"
dispatcher: "eos/dispatcher/parts/control"
ok: true
outcome: "completed"
error: null
actions {
  event_id: "move-1"
  ok: true
  outcome: "completed"
  dispatcher: "eos/dispatcher/parts/control"
  error: null
}
```

**选定部件输出**, [`joint_position_command@v0.2`][doc:types.hardware.jointpositioncommandv02].

```textproto
joint_names: ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"]
position_rad: [0.05, -0.04, 0.03, -0.02, 0.01, -0.01]
```

<a id="配置及时序"></a>

## 限制与安全

每个 Dispatcher 拥有自己的准入子进程与持久日志，硬件 worker 可由同一 EOS 所有者共享。Stop 先关闭该 Dispatcher 的准入，再停止所选部件；其他 Dispatcher 保留自身准入状态。命令到达即准入，无周期频率或默认运动。

**输入 `command`**。直接模式目前支持内置演示技能作为图生产者。增量模式走所有者命令 API；接入其他生产者时，Apply 报告 `unsupported_execution` 和 `part_graph_input_unavailable`。增量目标为测量位置加上经关节方向调整的增量，需要新鲜且就绪的观测。直接模式按零点应用方向系数，省略方向时保留原载荷。不会添加校准偏移。转换位于持久去重之后，重试同一事件只返回已有结果。

**`request`**。所有者校验来源端口、运行与修订。Dispatcher 校验封套的精确目标和所选部件，并保留原始 `event_id`。远程模式由同一 EOS 实例提供 Execute 的快照和命令路径。入队不证明移动；`op: stop` 请求确认作用域内 Stop。

**`step`**。整步校验运行、修订、Dispatcher、部件、动作 ID 和精确硬件载荷。预留所有动作后才开始释放。部件重叠、有效运动租约或超过整步字节预算时拒绝。各动作可并行提交，共享适配器 worker 的回调仍可串行执行。

**选定部件输入**。只接收获准的 EOS 接口或技能路由。匹配类型不授予权限；纯声明端口无可执行路由。

**输出 `command`**。按所选硬件的精确契约释放。关闭准入、过期上下文、未知字段、无效数值或不确定的先前释放均不能产生新的运动。关节、轴、坐标系、租约、健康、新鲜度、限值以及命令截止时间仍有效。不确定结果不得自动重试。

**`receipt`**。单条命令调用方通过私有 `POST /v1/observe` 读取同一 Dispatcher 的最新结果，使用活动运行、修订、所有者本地路径和 `event_id` 关联。生产者丢失后仍保留最后的结果，运行结束时清除。确认 Stop 与不确定 Stop 具有不同结果。

**选定部件输出**。每个部件只选择一个硬件输入；同一硬件不能重复绑定。未选中的 `mode` 等命令输入不可用。没有多生产者仲裁、优先级或多部件同步事务；多个端口可能共享 worker 或锁。

**单部件设置。**

| 设置 | 类型、用途及校验 | 默认值 |
| --- | --- | --- |
| `hardware_node` | 同一 EOS 实例中的硬件执行器节点路径；其他 Dispatcher 不得认领同一硬件。 | 必填 |
| `hardware_input` | 硬件声明的命令类输入的精确名称。 | 必填 |
| `input_mode` | `direct` 使用选定的命令表示；`delta` 根据新鲜观测位置转换关节增量，目前由内置模拟机械臂支持。不支持的硬件与模式组合在校验时拒绝。 | `direct` |
| `directions` | 以已声明关节名为键的对象；值为数值 `1` 或 `-1`。在 direct 模式反转对应关节目标，在 delta 模式反转增量。未知关节拒绝；非空方向映射目前要求内置模拟机械臂。 | 空对象；省略的关节使用 `1` |

**`step_receipt`**。使用 `port: "step_receipt"` 读取当前运行的最新步骤结果。部分释放或结果不确定时禁止进一步运动，直至完成 Stop 恢复。

**多部件设置。** `parts` 为必填项，包含 1–256 个绑定，每项仅包含必填字符串 `port`、`hardware_node` 和 `hardware_input`。`request`、`receipt`、`step` 和 `step_receipt` 为保留名称，重复部件名被拒绝。没有通用部件列表。只有远程版本使用 `max_command_bytes`，范围为 256–32768 字节，默认 32768 字节。较小的值可对已注册的命令和步骤数据类型施加更严格的限制。更换单部件模式会改变输入契约，须在 Apply 前更新不兼容的接线。

## 链接与验证

核对请求、回执以及作用域内 Stop。 [EOS 所有者 API][doc:interfaces.server.eos.eos-package-node-contributions]，[Dispatcher 运行时][doc:design.eos.dispatcher]，[硬件状态][doc:nodes.eos.hardware]

在 EOS 所有者测试中验证目标匹配、字节上限、Stop 后拒绝、回执关联以及过期运行或修订拒绝。

```sh
cargo test -p eos-owner direct_sdk_request_preserves_dispatcher_target_stop_and_byte_bound
cargo test -p eos-owner execute_reads_dispatcher_outcome_without_a_reverse_link
```

子进程测试通过独立的 Mock 与原生套接字发送双部件步骤，并确认两个部件都收到命令后才返回结果。所有者测试覆盖部件重叠、精确重放、重启后的租约围栏、部分释放与 Stop。

```sh
cargo test --locked -p eos-runtime --test dispatcher_worker
cargo test --locked -p eos-owner --lib worker::dispatcher::tests
```

<!-- doc-links:start -->
[doc:design.eos.dispatcher]: <../../../core/eos/dispatcher_cn.md>
[doc:interfaces.server.eos.eos-package-node-contributions]: <../../../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-package-node-contributions>
[doc:node.eos-dispatcher.parts:en]: <../../../../../docs/specs/node/eos/dispatcher/parts.md>
[doc:nodes.eos.hardware]: <../hardware_cn.md>
[doc:system.overview]: <../../../../architecture_cn.md>
[doc:types.hardware.jointdeltacommandv02]: <../../../../api/type/hardware/manipulator_cn.md#doc-types-hardware-jointdeltacommandv02>
[doc:types.hardware.jointpositioncommandv02]: <../../../../api/type/hardware/manipulator_cn.md#doc-types-hardware-jointpositioncommandv02>
<!-- doc-links:end -->
