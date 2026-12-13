# 图池使用说明

[English][doc:start.graph-pool:en] | [IsOS 首次使用][doc:isos.first-use] > 图池使用说明

先用纯软件演示体验部署生命周期。需要模拟观测或命令时，选择仿真图，并在 Check、Apply 和 Run 前配置其精确软件包版本及服务。

初始化只补齐缺失的图文件。MuJoCo 示例使用 [Observations 与 Environment][doc:nodes.ei.cognition.context] 组合环境，模型结果分别送到 Mission 和 Bridge。Mission 记录回复并保存历史，Bridge 解析结果并独立执行已核验的命令。旧图若含 `ei/cognition/context/robot` 或 `ei/bridge/command/task`，请按当前模板更新连线并保留本地硬件、服务和模型设置。迁移自定义提示时以当前 [prompt.md](../prompt.md) 为基础，保留 Environment 的章节顺序并删除停用的 Command 段。保存、检查、应用后再启动。

| 跟踪的节点图 | 使用范围 | 当前限制 |
| --- | --- | --- |
| [软件演示](demo.nodes.json)（原 `demo-temp`） | 使用 IsOS 按钮和 EI Trigger 完成 Check、Apply、Run 和 Stop。 | 按钮激活 API 要求[Mock 控制测试夹具](../../tests/fixtures/graph/mock-control.nodes.json)中的完整链路。 |
| [MuJoCo / RoboCasa 演示](demo-mujoco.nodes.json) | 需要安装匹配的 MuJoCo 仿真包并配置 RoboCasa。 | 监控根据独立的 `speak_text` 和 `hear_text` 节点自动显示对话面板。Check 前配置所选模型与仿真服务；此配置仍需运行验收。 |
| [原生 MuJoCo 测试夹具](../../tests/fixtures/graph/native-mujoco.nodes.json)（原 `demo-mujoco-native`） | 主线将这张图移到了测试夹具目录，保留原生仿真设备接线。 | 此夹具不含 EI 推理和对话。 |

托管 RoboCasa 服务使用本地单调时钟在命令之间推进仿真。图中只需配置所选的仿真服务、观测和命令连接。 如果已保存的演示图仍包含开发版本中的定时器和时钟接收节点，请在 Check 和 Apply 前选择当前演示图，或删除这两个节点及其连接。

**System 2。** 使用当前示例或在运行 `scripts/robot_graph.py` 时提供 `--system2-model MODEL_ALIAS`，可用 `--model-port PORT` 设置端口。组合器要求显式提供模型别名，用于计算令牌数和推理。Launch 后 Environment 自动监听状态池，在聊天框发送任务并直接回答追问。详见 [EI 首次使用][doc:ei.first-use]。

<!-- doc-links:start -->
[doc:ei.first-use]: <../../docs_cn/start/ei_cn.md>
[doc:isos.first-use]: <../../docs_cn/start_cn.md>
[doc:nodes.ei.cognition.context]: <../../docs_cn/specs/node/ei/cognition/context_cn.md>
[doc:start.graph-pool:en]: <README.md>
<!-- doc-links:end -->
