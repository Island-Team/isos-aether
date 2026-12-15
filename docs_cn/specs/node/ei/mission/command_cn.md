# Execute

<a id="bridge-命令转换"></a>

[English][doc:nodes.ei.bridge.command:en] | [EI Mission][doc:nodes.ei.mission] > Execute | [声明](../../../../../ei/node/mission/command/execute/__init__.py)

`ei.mission.command.execute@v0.2` 验证一个已选 Plan 步骤，并等待匹配的 Dispatcher 结果。

| 端口 | 方向 | 数据类型 | 用途 |
| --- | --- | --- | --- |
| `next` | 动作请求 | `mission_event@v0.1` | 经 `execute_step` 接收单个步骤。 |
| `result` | 动作结果 | `mission_event@v0.1` | 向 Plan 返回关联的步骤结果。 |
| `snapshot` | 输入，单一来源，Unix 套接字 | `robot_snapshot@v0.1` | 连接所选 EOS 状态快照。 |
| `step` | 输出，Unix 套接字 | `robot_step@v0.1` | 连接唯一选定的 EOS 远程 Dispatcher 的 `step` 输入。 |
| `current` | 输出 | `mission_event@v0.1` | 向 Memory 发布当前结果。 |

Execute 通过 `applied_robot_profile_v1` 依赖将生成的动作关联到保存图中选定的 Dispatcher 和快照来源。它将每项控制与当前 EOS 快照比对，检查观测前置条件，依据注册数据类型及适用的旧版策略验证参数，并保证完整步骤内各动作的硬件目标不同。EOS 验证带类型的批次并负责释放命令。EOS 步骤载体接收 1–16 项动作，编码大小上限为 32,768 字节。[Dispatcher 部件][doc:nodes.eos.dispatcher]

每个步骤都是一个并行动作组。EOS 在并发下发动作前检查整个批次是否存在部件冲突。记录中的请求顺序用于查看各项动作。实际启动时间由硬件决定。Execute 在下发前发布解析后的动作详情，并在步骤被拒绝或效果验证失败时保留可用的回执及各项动作的结果。

Execute 从归属方会话读取匹配的 `robot_step_receipt@v0.1`。完成回执表示命令完成。在启用效果验证且所有动作均有适配器声明的检查条件时，Execute 还等待匹配的新鲜测量值。结果区分完成、拒绝或结果不确定，并标明是否已验证效果。释放结果不确定时，此 Execute 实例在 Stop 前禁止继续提交命令。Mission 仍可继续观测并记录结果。Stop 隔离后续提交和结果。物理 Stop 由 EOS 负责。[机器人配置档][doc:design.isos.robot-profile]

## 设置

**`ei.mission.command.execute@v0.2`**

<!-- ei-node:ei.mission.command.execute@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |
| `task_verify_effects` | boolean | `true` | false | — |
| `task_verification_seconds` | number | `5` | false | 0.1..60 |
| `observation_timeout_seconds` | number | `5` | false | 0.1..60 |
| `max_snapshot_age_ms` | integer | `5000` | false | 1..60000 |
| `stop_timeout_seconds` | number | `3` | false | 0.1..30 |
| `feedback_timeout_seconds` | number | `90` | false | 0.1..600 |
| `poll_interval_seconds` | number | `0.05` | false | 0.01..1 |

<!-- ei-node:ei.mission.command.execute@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:design.isos.robot-profile]: <../../../core/isos/robot-profile_cn.md>
[doc:nodes.ei.bridge.command:en]: <../../../../../docs/specs/node/ei/mission/command.md>
[doc:nodes.ei.mission]: <../mission_cn.md>
[doc:nodes.eos.dispatcher]: <../../eos/dispatcher/parts_cn.md#doc-nodes-eos-dispatcher>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
<!-- doc-links:end -->
