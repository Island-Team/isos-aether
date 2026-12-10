# 图池使用说明

按任务用途选择图，在 Check、Apply 和 Run 前准备精确软件包与服务。软件交付、仿真控制和实机分别使用各自的配置。

| 跟踪的节点图 | 使用范围 | 当前限制 |
| --- | --- | --- |
| [软件演示](demo.nodes.json)（原 `demo-temp`） | 使用 IsOS 按钮和 EI Trigger 完成 Check、Apply、Run 和 Stop。 | 按钮激活 API 要求[Mock 控制测试夹具](../../tests/fixtures/graph/mock-control.nodes.json)中的完整链路。 |
| [MuJoCo / RoboCasa 演示](demo-mujoco.nodes.json) | 需要安装匹配的 MuJoCo 仿真包并配置 RoboCasa。 | 已使用 Context `request` → 模型 `request` 的结构化请求及任务反馈接线。Check 前配置所选模型与仿真服务；此配置仍需运行验收。 |
| [原生 MuJoCo 测试夹具](../../tests/fixtures/graph/native-mujoco.nodes.json)（原 `demo-mujoco-native`） | 主线将这张图移到了测试夹具目录，保留原生仿真设备接线。 | 图中没有 EI 节点，不能从 Robot Goal 向模型发请求。 |

[English][doc:start.graph-pool:en]

<!-- doc-links:start -->
[doc:start.graph-pool:en]: <README.md>
<!-- doc-links:end -->
