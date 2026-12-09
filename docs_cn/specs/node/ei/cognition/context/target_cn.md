<a id="doc-nodes-ei-cognition-context-bounded-target-execution"></a>

# 有界目标执行

`target_control` 默认为 `false`，RoboCasa 演示中模型每次回答选择一条类型化命令。使用目标模式时，在上下文和命令桥同时启用该设置，并将上下文 `motion` 输出连接到命令桥 `motion` 输入。目标模式中，模型选择有界相对目标；上下文依据新鲜测量反馈执行有序标准硬件步进，目标结算后才请求下一次模型回答。EOS 硬件命令和 Dispatcher 契约不变。仅具有显式能力运动元数据的控制可用；EI 不从归一化轴值臆测物理增益。

底盘目标使用二维 `translation_m` 和 `yaw_rad`；机械臂使用三维 `translation_m` 和三维 `rotation_vector_rad`；躯干使用 `delta_m`；夹爪使用 `action`。底盘平移使用起始局部朝向；机械臂平移和轴角旋转使用公开的测量位姿坐标系，不接受绝对位姿。能力运动元数据定义支持的坐标系及换算。运动目标包含上限为 0.5 的归一化 `effort`，以及不超过 20 秒的有限 `timeout_seconds`；夹爪目标同样需要超时。Effort 约束控制输入，不保证米每秒速度。目标准入归命令桥所有，参见[命令桥][doc:nodes.ei.bridge.command]。

目标载荷 schema 拒绝额外字段，数值必须有限。目标模式适用以下限制；分量容差要求每个列出的分量均满足条件。

| 目标 | 接受的位移 | 测量完成容差 |
| --- | --- | --- |
| 底盘 | 平移向量模长 ≤0.25 m；`abs(yaw_rad)` ≤0.5 rad | 平面位置各分量误差 ≤5 mm；偏航误差 ≤0.02 rad |
| 机械臂 | 平移向量模长 ≤0.1 m；旋转向量模长 ≤0.5 rad | 位置各分量误差 ≤3 mm；旋转误差各分量 ≤0.02 rad |
| 躯干 | `abs(delta_m)` ≤0.05 m | 关节位置误差 ≤2 mm |
| 夹爪 | `action` 为 `open` 或 `close`，使用声明的端点通道 | 各声明通道误差 ≤2 mm；不证明抓取成功 |

运动 `effort` 范围为 0.05 至配置的 `max_effort`，后者不能超过 0.5。所有目标必须包含 0.2 至 20 秒的 `timeout_seconds`；执行还受 400 步上限约束。超时按实际经过时间计算，包括命令派发与观测。能力 `motion.step_seconds` 必须为 0.01 至 0.1 秒。执行器仅支持显式合格的适配器：每条命令推进一个环境步，随后重置输入；原生持续速度配置尚未通过此执行器资格验证。

目标循环读取测量状态、计算剩余误差，并按配置的 `step_seconds`向命令桥请求一个有界步进。每步仍必须经过 EOS Dispatcher 准入，并收到匹配回执后才能继续；必须使用新鲜测量。`status.motion` 显示目标进度，后续模型上下文包含最终执行证据。到达局部运动目标不等于完成操作者任务。超时、执行失败或结果不确定会结束会话且不重放。此功能只提供有界局部目标控制，不建立全局规划、可达性或碰撞检查保证。仿真通过这些命令步进推进，不表示空闲时存在自主物理循环。

目标替换会丢弃尚未发送的目标步进；已准入的一步先结算，再处理新目标。会话原有迭代预算继续生效。执行目标期间模型不选择下一动作。Stop 仍必须通过新 Run 才能恢复。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [机器人上下文节点][doc:node.ei-cognition.context.robot]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/node/ei/cognition/context</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [机器人上下文节点](robot_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:node.ei-cognition.context.robot]: <robot_cn.md>
[doc:nodes.ei.bridge.command]: <../../bridge/command_cn.md>
[doc:project]: <../../../../../../README_cn.md>
<!-- doc-links:end -->
