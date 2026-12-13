# 图池使用说明

[English][doc:start.graph-pool:en] | [IsOS 首次使用][doc:isos.first-use] > 图池使用说明

先用纯软件演示体验部署生命周期。需要模拟观测或命令时，选择仿真图，并在 Check、Apply 和 Run 前配置其精确软件包版本及服务。

初始化时会在当前主目录的图池中补齐缺失的 `demo` 和 `demo-mujoco`。已有图文件会保留。

| 跟踪的节点图 | 使用范围 | 当前限制 |
| --- | --- | --- |
| [软件演示](demo.nodes.json)（原 `demo-temp`） | 使用 IsOS 按钮和 EI Trigger 完成 Check、Apply、Run 和 Stop。 | 按钮激活 API 要求[Mock 控制测试夹具](../../tests/fixtures/graph/mock-control.nodes.json)中的完整链路。 |
| [MuJoCo / RoboCasa 演示](demo-mujoco.nodes.json) | 需要安装匹配的 MuJoCo 仿真包并配置 RoboCasa。 | 已使用 Context `request` → 模型 `request` 的结构化请求及任务反馈接线。Check 前配置所选模型与仿真服务；此配置仍需运行验收。 |
| [原生 MuJoCo 测试夹具](../../tests/fixtures/graph/native-mujoco.nodes.json)（原 `demo-mujoco-native`） | 主线将这张图移到了测试夹具目录，保留原生仿真设备接线。 | 图中没有 EI 节点，不能从 Robot Goal 向模型发请求。 |

托管 RoboCasa 服务使用本地单调时钟在命令之间推进仿真。图中只需配置所选的仿真服务、观测和命令连接。 如果已保存的演示图仍包含开发版本中的定时器和时钟接收节点，请在 Check 和 Apply 前选择当前演示图，或删除这两个节点及其连接。

<!-- doc-links:start -->
[doc:isos.first-use]: <../../docs_cn/start_cn.md>
[doc:start.graph-pool:en]: <README.md>
<!-- doc-links:end -->
