# 已应用的机器人硬件配置档

[English][doc:design.isos.robot-profile:en] | [仿真机器人的模型控制][doc:design.isos.robot] > 已应用的机器人硬件配置档

机器人配置档是池层的固定节点，提供所选机器人的身份、观测参考和可调用控制参考。IsOS 在 Apply 时准备两种输出。状态池提供实时测量数据和控制可用条件。Mission 使用可调用控制参考构造带类型的动作。

## 硬件软件包模板

摄像头、机械臂和用户自定义硬件均采用同一种声明方式。一个机器人可以组合来自多个已验证软件包的设备。保存图提供机器人 ID、显示名称和所选设备实例。软件包提供设备说明及其适配器。

| 编写位置 | 作者提供的内容 |
| --- | --- |
| 数据类型源 | 复用已有的精确数据类型，或声明带版本的自定义类型。使用 Protobuf 时，通过结构化字段选项说明命令和观测的每个字段，包括嵌套字段。按需要声明单位、坐标系和正方向，并声明实际的载荷约束和大小上限。Build 将这些选项投影到注册描述符。 |
| 硬件节点声明 | 说明设备用途，声明带类型的观测输出和可选命令输入。通过 EOS SDK 声明操作员设置、能力、实现和所需的归属方接口。只读设备不声明命令。若已准入的控制契约允许，仅控制设备可省略观测输出。 |
| 已验证软件包 | 按标准清单及验证流程打包导出的节点声明、自定义数据类型描述符和适配器实现。SDK 导出的节点声明即为节点配置档。 |
| 部署配置 | 选择精确软件包和设备，设置已声明的实例值，选择进入带类型状态池的观测输出，并通过 Dispatcher 绑定所选命令输入。检查界面显示生效的公开设置、设置来源和已验证的字段说明。 |

适配器实现设备通信、健康状态、采样、命令和适用的 Stop 行为。模板通过已验证的 EOS 接口和注册编解码器支持新设备。类型化命令可参照软件包的姿态示例。[EOS 节点 SDK][doc:sdk.eos] · [Protobuf 数据类型][doc:sdk.node.protobuf] · [姿态示例][doc:examples.eos-capability]

## Apply

通过保存图中的 `robot.profile_node` 启用配置档。其值为该机器人唯一的 `eos.pool.status.robot_profile@v0.2` 实例在保存图中的精确路径。只读机器人可启用此功能，控制列表为空。同时省略选择和节点的图沿用现有行为。图选择承载配置档节点的 EOS 实例。管理器从归属方验证过的声明组装整机配置档。当前部署支持单个 EOS 实例。承载配置档不会增加读池或命令权限。

1. 验证保存图修订、所选硬件、软件包回执和生效配置。若有硬件注册表，则用它解析逻辑设备 ID，并将节点路径绑定到各自归属的 EOS 实例。
2. 将每个选定观测成员解析到已准入的状态池、生产端口和精确类型描述符。保留配置中的成员 ID 及新鲜度策略。若池使用写入节点，参考信息仍保留经过验证的硬件来源。在选定的归属方内解析观测绑定，并遵守其采样规则。
3. 通过现有 Dispatcher 部件将所选控制解析到精确的目标命令输入和注册数据类型。IsOS 1.1 控制使用 `settings.capability_bindings`，并检查类型化前置条件与完成证据。对于手工编写的 `settings.capabilities.controls`，匹配现有 IsOS 1.0 命令端口、Dispatcher 部件、硬件目标和前置观测。其参数模式为注册数据类型添加约束。先保存所选控制绑定，再执行 Apply，以便操作员检查路由。
4. 生成原始配置档，并由它渲染 Markdown。将两种输出及完整性清单一起保存到已应用代次。所有归属方验证及输出大小检查通过后，再发布该代次。所选硬件、绑定、描述符或配置变化时重新 Apply。Run 在开放配置档读取前验证同一组已应用输入。

若必需节点缺失或重复、节点放置无效、必需资源无法解析、类型不匹配、设备标识有歧义或 Dispatcher 绑定无效，则拒绝 Apply。诊断指明相关节点、控制或观测成员。模板要求新编写的类型提供字段说明。受支持的旧描述符允许缺少说明，参考中明确标为未说明。Apply 失败时保留之前的已应用代次。

## 原始配置档和生成的编程参考

Markdown 参考列出观测来源及数据类型标识，并展示可调用控制的参数和部署约束。完整观测模式保留在原始配置档中。

原始输出使用 `robot_profile@v0.1`，Markdown 字符串使用 `robot_profile_markdown@v0.1`。每种输出的 JSON 编码上限为 32,768 字节。

| 分组 | 内容 |
| --- | --- |
| 机器人和应用代次 | 机器人标识和名称、已应用修订及配置档摘要 |
| 设备 | 稳定的逻辑设备 ID、自然语言说明、所属 EOS 实例、所选节点标识、适用的精确软件包来源和允许公开的生效配置 |
| 观测 | 成员和设备 ID、带类型的来源绑定、精确描述符引用、观测含义和新鲜度策略 |
| 控制 | 稳定的控制 ID 和可调用名称、逻辑设备、参数类型引用、现有已准入的 Dispatcher 绑定及摘要、前置观测、结果与完成语义说明 |
| 数据类型 | 观测和控制所引用的去重精确描述符，含字段含义和物理元数据 |

使用与 SDK 注册表相同的描述符标识。设备、成员、控制和描述符按稳定 ID 排序。先对规范化内容计算摘要，再添加摘要字段。应用代次的完整性清单绑定两份编码输出。只发布检查界面允许公开的配置，排除凭据、私有路径、端点和标定文件。提交应用代次前核算两种输出的字节预算。超出预算则拒绝，保留模式和控制列表的完整性。

为**每项**所选控制生成代码形式的签名。将 EOS 实例和控制 ID 编码为合法的可调用名称。转义标点符号，使不同标识生成不同名称。在原始配置档中记录可调用名称到控制 ID 的精确映射。按实际描述符展示受支持的嵌套记录、数组、枚举和互斥选项。类型支持时，保留字段缺失与空值的区别。传输键不适合作为标识符时，在结构化参数中标明精确键名。渲染 Markdown 时，将软件包撰写的文本转义为参考数据。

图选择 IsOS 1.0 控制时，已应用产物包含以相同可调用名称为键的 `legacy_control_policies` 对象。每项包含图中的 `argument_schema` 以及已声明的 `units`、`frame`、`positive_directions`、`motion` 和 `stop_payload`。Markdown 展示这些约束和操作说明。控制绑定摘要包含已解析的路由、注册描述符、前置条件及策略。产物同时记录 `legacy_control_policies_digest`，即对该对象按键排序后进行紧凑 JSON 编码所得的 SHA-256，编码大小同样不得超过 32,768 字节。调用方同时按注册描述符和所选策略验证参数。EOS 负责命令准入和 Stop。

例如，软件包可描述能够观测位置并接受目标开口的夹爪。生成的参考可以包含如下示例签名。

```python
control_primary__opening_args = TypedDict("control_primary__opening_args", {
    "opening_m": float,
})
def control_primary__opening(arguments: control_primary__opening_args) -> Action: ...
```

每个可调用函数返回一个带类型的 `Action`，供 `append_step` 或 `replace_step` 使用。Execution 验证参数，并通过所选 Dispatcher 通道提交动作。Dispatcher 负责运行时准入并报告回执。夹爪达到目标的证据来自观测。[Dispatcher 设计][doc:design.eos.dispatcher]

## 固定池节点

机器人配置档节点有两个只读输出，分别为 `profile_raw` 和 `profile_markdown`。节点没有图输入或周期任务。Run 时，选定的池宿主从同一份不可变的已应用产物提供两种视图。在该应用代次，重复读取始终返回相同值，实时观测尚在预热时也可读取。读取受宿主授权、字节预算和运行隔离约束。Stop 关闭本次运行的读取并拒绝迟到发布。已保存的应用产物仍可通过授权的 IsOS 检查接口读取。

池宿主将这些数据保留为已应用配置资源，每种格式仅保留一个值。普通状态池继续按新鲜度和游标规则保留实时样本。机器人配置档没有样本年龄或历史记录。设备测量、时间戳、健康状态和实时控制可用性仍在运行时快照中。发布配置档不会授予新的数据或命令路由。每条消费路由均需通过归属方的常规验证。

图准入拒绝删除已选择的节点、添加第二个实例或声明节点但缺少选择。关闭功能时，同时移除节点及其 `robot.profile_node` 选择。归属方通过现有的运行隔离最新输出检查接口提供输出。配置档的图连线需要独立验证。

若图中已有名为 `primary` 的 EOS 实例，可将以下条目加入现有的机器人和节点映射。

```json
{
  "robot": {
    "id": "robot",
    "name": "Robot",
    "profile_node": "eos/primary/pool/status/profile"
  },
  "nodes": {
    "eos/primary/pool/status/profile": {
      "node_type": "eos.pool.status.robot_profile@v0.2",
      "label": "Robot profile"
    }
  }
}
```

声明状态池以选择观测。在状态快照节点上添加 `settings.capability_bindings` 以选择类型化 Dispatcher 控制。执行 Apply 后检查已验证的配置档，并在运行期间读取保留输出。

```sh
isos node info eos/primary/pool/status/profile --json
isos node echo eos/primary/pool/status/profile profile_raw --once
isos node echo eos/primary/pool/status/profile profile_markdown --once
```

## 验证

隔离的 Mock CLI 检查通过了 Apply、Launch、两种配置档读取及 Stop 确认。Apply 拒绝缺少配置档节点的图，Stop 后拒绝输出读取。使用 `cargo test -p eos-runtime --test proto_capability` 执行类型化软件包用例，验证实时状态持续变化时配置档读取保持不变。

运行 `cargo test -p eos-profile --test capability` 和 `cargo test -p isos-server --bin isos robot_profile`，验证旧版路由匹配、参数策略标识、类型化能力解析和可调用参考生成。EOS Setup 也已使用匹配的已保存投影和已安装源码软件包，生成了所选的四项 MuJoCo 控制参考。

使用一个精确验证的自定义执行器软件包，以及一个提供自定义观测描述符的只读设备。验证同一应用代次的 Apply 与已安装产品 Run 公开相同配置档字节；观测持续更新时，重复读取的配置档保持一致；原始与 Markdown 视图包含相同的控制和字段。覆盖可调用名称冲突、嵌套参数和前置条件不可用。部署支持多个 EOS 实例后，再验证跨归属方组合的产物。验证缺少或重复节点、无绑定的控制、命令或观测类型错误、已应用字节被修改及输出超限时均拒绝。确认授权检查、Stop 后的运行内读取隔离，以及未选择该功能的图的兼容性。

<!-- doc-links:start -->
[doc:design.eos.dispatcher]: <../eos/dispatcher_cn.md>
[doc:design.isos.robot]: <robot_cn.md>
[doc:design.isos.robot-profile:en]: <../../../../docs/specs/core/isos/robot-profile.md>
[doc:examples.eos-capability]: <../../../../examples/eos-capability/README_cn.md>
[doc:sdk.eos]: <../eos/node-sdk_cn.md>
[doc:sdk.node.protobuf]: <../../../api/node/protobuf_cn.md>
<!-- doc-links:end -->
