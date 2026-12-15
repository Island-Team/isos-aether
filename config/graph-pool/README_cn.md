# 图池使用说明

[English][doc:start.graph-pool:en] | [IsOS 首次使用][doc:isos.first-use] > 图池使用说明

先用纯软件演示体验部署生命周期。需要模拟观测或命令时，选择仿真图，并在 Check、Apply 和 Run 前配置其精确软件包版本及服务。

初始化补齐缺失的图文件，并保留已保存的草稿。Workbench 使用[随附画布布局](web-ui-demo-mujoco.json)打开 MuJoCo 演示。初始化仅在布局文件缺失时补齐，并保留已保存的布局。纯软件演示和 MuJoCo 演示采用 `0.2.2` 扁平图格式，每张图包含一个机器人。MuJoCo 演示使用 [Observations 与 Environment][doc:nodes.ei.cognition.context] 构建模型输入。模型将回复发送到 Mission 和 Speak，并将符合条件的计划直接发送到 Execute。Execute 通过 Foundation 数据会话向选定的 EOS Dispatcher 提交已核验的命令。自定义提示以当前 [prompt.md](../prompt.md) 为基础。MuJoCo 自由相机将画面送至共用的 EOS 池写入节点，由其发布至 Vision 池。独立的图像快照导出节点读取该池并向自由相机卡片发送画面。同一卡片将姿态事件发送至独立的 MuJoCo 相机控制节点。卡片的两个端口均可不连接。Apply 保存、检查并准备草稿，再由 Launch 启动。

| 跟踪的节点图 | 使用范围 | 当前限制 |
| --- | --- | --- |
| [软件演示](demo.nodes.json)（原 `demo-temp`） | 使用 IsOS 按钮和 EI Trigger 完成 Check、Apply、Run 和 Stop。 | 按钮激活 API 要求[Mock 控制测试夹具](../../tests/fixtures/graph/mock-control.nodes.json)中的完整链路。 |
| [MuJoCo / RoboCasa 演示](demo-mujoco.nodes.json) | 使用 `island/mujoco-sim@source`，并需要配置 RoboCasa。 | 监控根据独立的 `speak_text` 和 `hear_text` 节点自动显示对话面板。Check 前配置所选模型与仿真服务；此配置仍需运行验收。 |
| [原生 MuJoCo 测试夹具](../../tests/fixtures/graph/native-mujoco.nodes.json)（原 `demo-mujoco-native`） | 主线将这张图移到了测试夹具目录，保留原生仿真设备接线。 | 此夹具不含 EI 推理和对话。 |

**MuJoCo 源码。** 使用与当前 IsOS 开发线匹配的源码目录，运行 `isos pkg install island/mujoco-sim@source --source /absolute/isos-mujoco-sim`。为所选部署配置 `island/mujoco-sim@source`。源码槽位在已验证的清单中保留数字版本。

**已保存图切换。** 对照仓库模板检查现有 MuJoCo 草稿中受影响的连接，保留相机选择、节点设置和布局。在软件包引用和图的需求摘要中选择 MuJoCo 源码槽位。将 EI Execute 移至 Mission，Speak 移至 Cognition，模型监视器传输节点移至 System。将快照读取节点移至 EOS Pool，将自由相机的 Vision 导出与独立的 MuJoCo 相机控制节点连接到同一张 UI 卡片。按当前已保存修订执行 Apply，验证端口后再 Launch 已应用修订。初始化保留现有保存图。

托管 RoboCasa 服务使用本地单调时钟在命令之间推进仿真。图中只需配置所选的仿真服务、观测和命令连接。

**System 2。** 使用当前示例或在运行 `scripts/robot_graph.py` 时提供 `--system2-model MODEL_ALIAS`，可用 `--model-port PORT` 设置端口。组合器要求显式提供模型别名，用于计算令牌数和推理。Launch 后 Environment 自动监听状态池，在聊天框发送任务并直接回答追问。详见 [EI 首次使用][doc:ei.first-use]。

<!-- doc-links:start -->
[doc:ei.first-use]: <../../docs_cn/start/ei_cn.md>
[doc:isos.first-use]: <../../docs_cn/start_cn.md>
[doc:nodes.ei.cognition.context]: <../../docs_cn/specs/node/ei/cognition/context_cn.md>
[doc:start.graph-pool:en]: <README.md>
<!-- doc-links:end -->
