# 图池使用说明

[English][doc:start.graph-pool:en] | [IsOS 首次使用][doc:isos.first-use] > 图池使用说明

先用纯软件演示体验部署生命周期。需要模拟观测或命令时，选择仿真图，并在 Check、Apply 和 Run 前配置其精确软件包版本及服务。

初始化补齐缺失的图文件，并保留已保存的草稿。Workbench 使用[随附画布布局](web-ui-demo-mujoco.json)打开 MuJoCo 演示。仅在布局文件缺失时提供此布局，已有布局保留。纯软件演示和 MuJoCo 演示使用 `0.2.2` 扁平图格式，每个图包含一个机器人。

在 MuJoCo 演示中，[Environment][doc:nodes.ei.cognition.context] 从 Memory、EOS 池和操作员文本构建模型请求。[Mission][doc:nodes.ei.mission] 运行 Python 回复，Plan 选择下一步骤，Execute 将带类型的命令提交到 EOS Dispatcher。自定义提示以当前 [prompt.md](../prompt.md) 为基础。自由相机使用独立的 Vision 导出连接 Free Camera 卡片，并由独立的相机控制节点接收控制。卡片的两个端口都可留空。

| 跟踪的节点图 | 使用范围 | 当前限制 |
| --- | --- | --- |
| [软件演示](demo.nodes.json)（原 `demo-temp`） | 使用 IsOS 按钮和 EI Trigger 完成 Check、Apply、Run 和 Stop。 | 按钮激活 API 要求[Mock 控制测试夹具](../../tests/fixtures/graph/mock-control.nodes.json)中的完整链路。 |
| [MuJoCo / RoboCasa 演示](demo-mujoco.nodes.json) | 使用 `island/mujoco-sim@source`，并需要配置 RoboCasa。 | 监控根据独立的 `speak_text` 和 `hear_text` 节点自动显示对话面板。Check 前配置所选模型与仿真服务；此配置仍需运行验收。 |
| [MuJoCo OpenAI 工作区](demo-mujoco-openai.nodes.json) | 使用已保存的 MuJoCo 连线和 [Workbench 布局](web-ui-demo-mujoco-openai.json)。 | 导入图和配套布局。在 Workbench 设置模型并保存私有连接，再执行 Apply。 |
| [原生 MuJoCo 测试夹具](../../tests/fixtures/graph/native-mujoco.nodes.json)（原 `demo-mujoco-native`） | 主线将这张图移到了测试夹具目录，保留原生仿真设备接线。 | 此夹具不含 EI 推理和对话。 |

**MuJoCo 源码。** 使用与当前 IsOS 开发线匹配的源码目录，运行 `isos pkg install island/mujoco-sim@source --source /absolute/isos-mujoco-sim`。为所选部署配置 `island/mujoco-sim@source`。源码槽位在已验证的清单中保留数字版本。

**切换已保存图。** 将保存的 MuJoCo 图与仓库模板对照。保留本地硬件、软件包槽位、服务设置、相机选择及画布布局。用模板中的 Mission、Plan、Memory 和 Execute 接线替换退役的 System 2、History 节点及模型直连 Execute 的连线。选定机器人配置档节点，核对实际目录端口。按当前草稿的精确修订保存，然后对该修订执行 Apply 和 Launch。

MuJoCo 演示通过各节点的 `adapter.settings.frequency_hz` 将机械臂、夹爪、底盘和躯干的状态回传频率设为 45 Hz。重新构建 RoboCasa 源码包后，空闲仿真频率为 45 Hz。每条运动命令仍覆盖 50 毫秒。机械臂增量命令之后的第一个中性步也保持 50 毫秒，以减小回稳位移偏差。演示图在 Observations 上启用 `refresh_snapshot_each_poll`，将 `poll_interval_seconds` 设为 0.1 秒。多次回传可能具有相同的仿真时间戳。按设备统计不同的 `sample.source_time_ns`，即可测量新采样的数量。

**Mission 运行。** 使用当前演示，或运行 `scripts/robot_graph.py` 时提供 `--system2-model MODEL_ALIAS`，可选 `--model-port PORT`。模型别名用于计数和推理。随附演示启动后等待 Chat 指令。使用旧的已保存图时，启动前先核对 Environment 的 `autonomous_turns`。用实时 `config/mission.md` 设置持续目标，通过 Chat 补充指令。[EI 首次使用][doc:ei.first-use]

<!-- doc-links:start -->
[doc:ei.first-use]: <../../docs_cn/start/ei_cn.md>
[doc:isos.first-use]: <../../docs_cn/start_cn.md>
[doc:nodes.ei.cognition.context]: <../../docs_cn/specs/node/ei/cognition/context_cn.md>
[doc:nodes.ei.mission]: <../../docs_cn/specs/node/ei/mission_cn.md>
[doc:start.graph-pool:en]: <README.md>
<!-- doc-links:end -->
