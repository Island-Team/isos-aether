# Mission 决策节点

Mission 决策节点定义如何将选中的任务交给规划器。内置规划器需要已验证的软件包模型连线才能供图选用。

<a id="mission_decision_cn"></a><a id="mission_decision_cn--cognition--decision"></a><a id="mission--decision"></a><a id="mission_decision_cn--planner"></a><a id="planner"></a><a id="mission_decision_cn--eimissiondecisionplannerv02"></a><a id="eimissiondecisionplannerv02"></a><a id="doc-nodes-ei-mission-eimissiondecisionplannerv02"></a>

## ei.mission.decision.planner@v0.2

**可用性：** 图选择以 `missing_model_package` 拒绝，未提供已验证模型包接线。直接调用无模型时输出 abstained / missing_model，不产生运动。

**端口：**

| 方向 | 端口 | 数据类型 | 载体 / 交付 | 连接约束 |
| --- | --- | --- | --- | --- |
| 输入 | `selected` | `selected_mission@v0.2` | `in_process` / `event` | 可选; `one` |
| 输入 | `snapshot` | `context_snapshot@v0.2` | `in_process` / `event` | 可选; `one` |
| 输出 | `proposal` | `primitive_proposal@v0.2` | `in_process` / `event` | 可选; `one` |
| 输出 | `plan_state` | `plan_state@v0.2` | `in_process` / `event` | 可选; `one` |

简要模式：`context_snapshot@v0.2`, `primitive_proposal@v0.2`, `selected_mission@v0.2` 当前只要求 JSON object，`json_v1` / `application/json`，上限 65,536 字节。

Stop 关闭输入；直接调用契约见 [SDK][doc:sdk.ei.worker.direct-stage-calls]。

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/node/ei/mission</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [Mission 队列节点](queue_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:sdk.ei.worker.direct-stage-calls]: <../../../core/ei/worker_cn.md#doc-sdk-ei-worker-direct-stage-calls>
<!-- doc-links:end -->
