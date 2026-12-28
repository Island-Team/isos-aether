# 图池使用说明

[English][doc:start.graph-pool:en] | [IsOS 首次使用][doc:isos.first-use] > 图池使用说明

先用纯软件演示体验部署生命周期。需要模拟观测或命令时，选择仿真图，并在 Check、Apply 和 Run 前配置其精确软件包版本及服务。

源码检出的此目录是唯一由 Git 跟踪的图池，统一保存入门图、可编辑的开发图和 Workbench 布局。其他安装方式按[配置指南][doc:start.cli.configuration]选择各自的图池。初始化补齐缺失的图文件，并保留已保存的草稿。Workbench 使用[随附画布布局](web-ui-demo-mujoco.json)打开 MuJoCo 演示。仅在布局文件缺失时提供此布局，已有布局保留。纯软件演示和 MuJoCo 演示使用 `0.2.2` 扁平图格式，每个图包含一个机器人。

在仿真演示中，[Environment][doc:nodes.ei.cognition.context] 从 Memory、EOS 池和操作员文本构建模型请求。[Mission][doc:nodes.ei.mission] 运行 Python 回复，Plan 选择下一步骤，Execute 将带类型的命令提交到 EOS Dispatcher。自定义提示以当前 [prompt.md](../../config/prompt.md) 为基础。自由相机使用独立的 Vision 导出连接 Free Camera 卡片，并由独立的相机控制节点接收控制。卡片的两个端口都可留空。

| 跟踪的节点图 | 使用范围 | 当前限制 |
| --- | --- | --- |
| [软件演示](demo.nodes.json)（原 `demo-temp`） | 使用 IsOS 按钮和 EI Trigger 完成 Check、Apply、Run 和 Stop。 | 按钮激活 API 要求[Mock 控制测试夹具](../../tests/fixtures/graph/mock-control.nodes.json)中的完整链路。 |
| [仿真演示](demo-mujoco.nodes.json) | 使用 OpenAI 推理、`island/mujoco-sim@source`，并需要配置仿真服务。 | 监控根据独立的 `speak_text` 和 `hear_text` 节点自动显示对话面板。在 Workbench 保存本地 `mujoco-openai` 私有设置配置，Check 前配置仿真服务；此配置仍需运行验收。 |
| [原生 MuJoCo 测试夹具](../../tests/fixtures/graph/native-mujoco.nodes.json)（原 `demo-mujoco-native`） | 主线将这张图移到了测试夹具目录，保留原生仿真设备接线。 | 此夹具不含 EI 推理和对话。 |

**MuJoCo 源码。** 使用与当前 IsOS 开发线匹配的源码目录，运行 `isos pkg install island/mujoco-sim@source --source /absolute/isos-mujoco-sim`。为所选部署配置 `island/mujoco-sim@source`。源码槽位在已验证的清单中保留数字版本。

**切换已保存图。** 将保存的 MuJoCo 图与仓库模板对照。保留本地硬件、软件包槽位、服务设置、相机选择及画布布局。用模板中的 Mission、Plan、Memory 和 Execute 接线替换退役的 System 2、History 节点及模型直连 Execute 的连线。选定机器人配置档节点，核对实际目录端口。按当前草稿的精确修订保存，然后对该修订执行 Apply 和 Launch。

## 硬件与调度设置

Apply 前核对已验证的节点目录与所选硬件节点。图声明设备绑定、`settings`、`adapter.settings` 和 `observation` 观测边界，池的 `resources` 可单独声明消费者处理与新鲜度限制。平台来源调度上限为 1 kHz。

所选硬件包负责设备专属设置、能力与物理行为。EOS 校验所选声明、管理已准入的资源，并将每条执行器命令交由 Dispatcher 准入。具体契约见 [EOS 适配器注册][doc:sdk.eos.hardware]、[Pool SDK][doc:sdk.eos.pools]和 [Dispatcher 准入][doc:design.eos.dispatcher]。

**Mission 运行。** 使用 OpenAI 演示，或通过 `scripts/robot_graph.py --system2-model MODEL_ALIAS` 为本地 OpenAI 兼容服务编排自定义图，可选 `--model-port PORT`。模型别名用于本地模型的推理。随附演示启动后等待 Chat 指令。使用旧的已保存图时，启动前先核对 Environment 的 `autonomous_turns`。用实时 `config/mission.md` 设置持续目标，通过 Chat 补充指令。[EI 首次使用][doc:ei.first-use]

<!-- doc-links:start -->
[doc:design.eos.dispatcher]: <../../docs_cn/specs/core/eos/dispatcher_cn.mdx>
[doc:ei.first-use]: <../../docs_cn/start/ei_cn.mdx>
[doc:isos.first-use]: <../../docs_cn/start_cn.mdx>
[doc:nodes.ei.cognition.context]: <../../docs_cn/specs/node/ei/cognition/context_cn.mdx>
[doc:nodes.ei.mission]: <../../docs_cn/specs/node/ei/mission_cn.mdx>
[doc:sdk.eos.hardware]: <../../docs_cn/specs/core/eos/adapters_cn.mdx>
[doc:sdk.eos.pools]: <../../docs_cn/specs/core/eos/pool-sdk_cn.mdx>
[doc:start.cli.configuration]: <../../docs_cn/start/configuration_cn.mdx>
[doc:start.graph-pool:en]: <README.md>
<!-- doc-links:end -->
