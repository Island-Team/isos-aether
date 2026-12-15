# 模型控制仿真机器人

[English][doc:design.isos.robot:en] | [图部署与进程监督][doc:design.isos] > 模型控制仿真机器人

首个机器人图连接操作员目标、具备视觉能力的模型与选定的 MuJoCo/RoboCasa 硬件。模型接收可用的机器人状态与相机图像，EOS 在发送至硬件前检查模型产生的有界命令。

硬件适配器和已验证的控制描述负责机器人专属行为。EI 使用适配器声明的能力，各图据此选择实际配备的机械臂、底座、躯干或夹爪。源码、图、协议和软件包版本彼此独立。MuJoCo 候选版本为 **0.2.8**，截至 2026-11-22 尚无该版本的发行记录或标签。

为图选中的硬件安装精确版本的已验证仿真包。更换机器人或控制器时，重新生成发现片段，并使用其声明组合图。

[已应用的机器人硬件配置档][doc:design.isos.robot-profile]定义与实时状态快照配套的固定机器人及控制参考。

## 显式 SDK 图

```mermaid
flowchart LR
    Hardware[机器人状态] --> Ingest[状态接入]
    Agent[智能体相机] --> ImageIngest[图像接入]
    Status[状态池] --> Observations
    Vision[图像池] --> Observations
    Observations -->|快照与可选图像| Environment
    Sender[UI speak_text] -->|hear_text| Environment
    Environment -->|请求或观测及图像| Llama
    Llama -->|result| System2[System 2]
    System2 -->|state| History
    Llama -->|speech| Speak[EOS 对话输出]
    Speak -->|speak_text| Listener[UI hear_text]
    Llama -->|result 和 info| Transfer[模型转接]
    Transfer --> Monitor[模型监控]
    Llama -->|decision| Execute
    Status -->|snapshot| Execute
    Execute -->|step| Dispatcher
    Dispatcher --> Actuators[机器人控制]
    Free[自由相机] --> View[EOS 视觉接口]
    View --> UI[视觉画布]
```

接入节点结束采集链，状态与图像池是读取链的起点。[Observations 和 Environment][doc:nodes.ei.cognition.context] 分别负责池访问与提示词组装。监控将两个[文本节点][doc:node.isos-ui.text]组合成对话面板。[Mission][doc:node.ei-mission.decision] 记录模型回复和提议的命令。Llama 将结果与配套信息发送给[模型转接节点][doc:node.ei-system.transfer]，将文本发送给 [EOS Speak][doc:node.ei-bridge.output]，并将结构化目标计划发送给 [Execute][doc:nodes.ei.bridge.command]。

图将 `Execute.step` 连接到 `Dispatcher.step`。Execute 通过同一 EOS 所有者读取关联的 `step_receipt`。Dispatcher 核验整步，并持久预留所有互不相交的动作后提交。每个执行器仅经选定的 Dispatcher 部件接收对应的类型化载荷。模型上下文展示当前计划、步骤及最近接纳的目标。[Mission][doc:nodes.ei.mission]

每个硬件状态源及智能体相机都经过现有 `eos.pool.ingest.writer@v0.2` 显式节点。其 `data` 输入派生生产者描述符，目标池绑定相同类型的 `data` 输出。该输出标识向资源发布，不要求额外下游转发进程。写入保留源时间、接收年龄及精确载荷。组合、新鲜度、预算与 Stop 栅栏继续使用现有池机制；机器人业务逻辑不进入 Core。

Run 内的 `system2_state_v1` 存储按 Environment 实例隔离对话历史、执行状态及冻结的请求证据。这些记录不会建立返回 Context 的图连线。硬件控制器维持仿真频率。

## 机器人发现与控制含义

适配器启动时发现所选 RoboCasa 机器人和控制器，按稳定身份枚举可用手臂、夹爪、底盘、躯干、头、关节通道与相机。仅生成受支持且实际存在的节点与端口，不支持部分跳过并产生有界警告。区分只读、仅控制及双向部件，不创建虚假状态或动作。具体控制器支持及固定环境兼容范围由软件包说明，不能宣称支持所有 Robosuite 模型。

每项模型动作应描述准确硬件输入、Dispatcher 绑定、载荷模式、有界持续时间、单位、坐标系、轴顺序和正方向。缩放必须来自实际控制器，归一化平移不等于米，归一化旋转不等于弧度。说明增量、绝对目标、速度或二值事件语义，区分必需观测与可选传感器。Apply 固定软件包和服务代次，运行时发现不能创建执行权限。

图中控制元数据必须与所选控制器清单一致，不能用手臂坐标猜测底盘偏航方向，也不能将躯干升降当作角关节。机器人或控制器选择改变时需重新生成硬件声明并 Apply。EI 校验模型参数及观测前置条件后才请求 EOS，EOS 再执行最终准入。

## 快照构建与预热

状态池按稳定资源 ID 顺序组合异构来源。每个成员保留准确载荷类型及数据、源节点/端口、游标和接收年龄；源时间、时钟、物理坐标系及采样序号保留在类型载荷中。读取当前有界向量不触发硬件采集，生产者发布自动更新池。接口返回新鲜可用子集与缺失、过期、无效诊断，不伪造零值，不将断开前的旧数据标为新鲜，不将池接收时间当作测量时间。

最新向量不证明同一物理时刻采样。保留成员来源和游标，模型迭代冻结实际使用向量。每个仿真步尽量只采集一次原始观测，再派生部件状态；步骤/复位代次需区别于发布序号。重复发布缓存图像不等于新测量。

快速读取默认零等待，读取最新缓存。预热配置指定必需成员和有界截止时间，满足条件前报告 warming up，超时后返回降级可用状态。可选成员不能永久阻塞读取。资源最大年龄和最小成员数约束就绪。预热不能阻塞 owner 请求线程。限定成员数、序列化字节、资源授权及租约，短暂冻结后在锁外序列化。状态导出保持有界 JSON；智能体图像通过独立且有身份栅栏的二进制 JPEG 通道从视觉池读取，模型节点暴露有限的图像/请求预算。更大的配置图像必须同时满足源节点、池、资源及模型限制；超大图像会被拒绝，不会静默缩小。

## 上下文与缓存

确定性地按类型与物理角色渲染状态：姿态和四元数约定、带 `m` 或 `rad` 的命名关节、夹爪指通道及可用性。保留类型数据和语义描述。未知但已支持的载荷可保留有界、归属明确的 JSON，不猜测缺失语义。夹爪位置不证明抓取成功，缺失速度不是零；基准成功标签及仿真真值物体位姿不能冒充机器人感知。

模型请求顺序为：

1. 稳定系统策略、响应形状及控制说明。
2. 按控制 ID 排序的稳定硬件能力、坐标系、单位、轴方向及模式。
3. 按 `prompt.md` 设定的顺序排列操作员目标和历史。
4. 变化的快照身份、状态、诊断及上一命令结果。
5. 满足图像和请求预算的选定图像。

运行 ID、请求 ID、时间戳和迭代计数放在变化部分，避免破坏稳定前缀。硬件/控制器代次变化应使能力前缀失效。确定性顺序提高前缀缓存命中条件，真实命中率、时延和服务缓存策略仍需测量。无需另一个模型解释数字。

Environment 按到达顺序排队处理文本，每个显式请求冻结目标、能力和观测证据。准备推理内容后释放 EOS 图像句柄，避免推理长期占用池。图像保留独立来源，不虚称与所有状态同步。

## 执行及故障

Launch 自动启动观测。只读观测无法授权动作。Execute 要求显式请求与结果匹配，先按冻结证据校验完整计划，再在每条命令前检查实时状态。执行忙碌或阻塞时会拒绝计划。Dispatcher 回执说明命令结果，验证预期效果还需单独观测。

Stop 取消推理并阻止新提交，硬件动作必须按已准入控制器契约中和或到期。部署 Stop 是完整物理停止的权威操作。命令回复丢失意味着结果不确定，不能自动重放。发现阶段缺少可选传感器不应使无关部件失效，但共享服务故障仍可能按现有全局健康策略使所有依赖失效；部分状态快照不能削弱 EOS 准入。

## 相机配置与视图选择

相机节点拥有可调渲染设置：`camera_width`、`camera_height` 默认 1280×720，`capture_frequency_hz` 默认 30，`jpeg_quality` 默认 80。经过验证的节点声明在配置面板暴露默认值、类型及上下限。组合器保留操作者设置，不会为满足传输而强制缩小分辨率。硬件节点的 `observation.max_payload_bytes`、池容量和模型字节预算仍为显式准入限制。修改相机设置后 Apply 并重新 Run。渲染调优不会改变执行器控制语义或其清单摘要。

事件型机器人图将各个可用智能体相机放入独立视觉池。`eos/pool/vision/model_image.resources.data.pool` 选择一个池给模型，组合器默认按稳定 ID 顺序选择第一个智能体视图，也可通过 `--model-camera DEVICE_ID` 指定另一个。按操作者选择，每次推理只发送一个视图以降低延迟。缺少智能体视图时不会用旁观相机替代。UI 仅绑定独立自由旁观相机，此示例不会为智能体视图添加 UI monitor。发现元数据显式声明视图角色，不根据 ID 猜测。示例保留所有相机声明设置和操作者覆盖值，并依据每个源节点准入的 payload 上限计算池字节预留。

## 人类观察与后续优化

[Monitor 设计][doc:design.isos.ui.webui]拥有固定画布与相机交互。人类画面独立于 EI 模型图像选择。独立旁观相机直接向 `isos.ui.monitor.camera@v0.2` 提供画面。归属方确认的虚拟相机通过已准入 UI → IsOS → EOS → 包控制路线支持 WASD、Shift、鼠标转向和 Escape。该路线限定运行身份及单视角租约，合并绝对姿态，并保持相机移动独立于模型传感器、物理和执行器。Q/E、Orbit 与更多无障碍控件仍是 Monitor 设计中的目标扩展。

[节点调试 CLI][doc:isos.first-use.debug-graph-nodes]通过归属方服务器/运行时提供 list/info、被动最新输出 echo 及显式准入的单消息 pub。可用性取决于运行时能力；硬件和 Dispatcher 准入保持不变。

池并非天然快于普通节点。读取最新缓存可避免重新采集和重复计算/序列化，但锁、复制、校验及 owner 传输仍有成本。分别测量硬件发布 → 快照读取 → 上下文构建 → 模型响应 → 控制准入。先完成闭环，再优化复制、大载荷和推理时延，不为内部辅助函数额外创建进程边界。

<!-- doc-links:start -->
[doc:design.isos]: <../isos_cn.md>
[doc:design.isos.robot-profile]: <robot-profile_cn.md>
[doc:design.isos.robot:en]: <../../../../docs/specs/core/isos/robot.md>
[doc:design.isos.ui.webui]: <workbench_cn.md>
[doc:isos.first-use.debug-graph-nodes]: <../../../start/debug_cn.md#doc-isos-first-use-debug-graph-nodes>
[doc:node.ei-bridge.output]: <../../node/eos/hardware/speech_cn.md>
[doc:node.ei-mission.decision]: <../../node/ei/mission/decision_cn.md>
[doc:node.ei-system.transfer]: <../../node/ei/system/transfer_cn.md>
[doc:node.isos-ui.text]: <../../node/isos/ui/text_cn.md>
[doc:nodes.ei.bridge.command]: <../../node/ei/mission/command_cn.md>
[doc:nodes.ei.cognition.context]: <../../node/ei/cognition/context_cn.md>
[doc:nodes.ei.mission]: <../../node/ei/mission_cn.md>
<!-- doc-links:end -->
