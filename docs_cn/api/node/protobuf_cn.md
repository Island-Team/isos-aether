# Protobuf 包数据类型

[English][doc:sdk.node.protobuf:en] | [节点端口连接][doc:sdk.node.data-and-connections] > Protobuf 包数据类型

软件包作者可用 Protobuf 描述有界 JSON 载荷。构建时，生成器读取作为权威来源的手写 `.proto` 类型和结构化选项，生成七字段 SDK 描述符。描述符中的 schema 定义一次调用实际载荷允许的字段、类型和约束。EI 和 EOS 在运行时使用已注册的描述符。原来嵌入的 JSON Schema 字符串已停用。[硬件命令准入][doc:sdk.eos.hardware.protobuf-commands]规定额外执行条件。

## 构建描述符

使用包含 `protobuf`、`grpcio-tools` 的 EI 构建环境，在源码仓库运行：

```sh
ei/.venv/bin/python -m ei.lib.node.proto \
  --proto-root tests/fixtures/proto_capabilities --include contract/proto \
  --output data/build/posture-contracts posture.proto
ei/.venv/bin/python -m ei.lib.node.proto \
  --proto-root tests/fixtures/proto_capabilities --include contract/proto \
  --output data/build/posture-contracts --check posture.proto
```

必须提供 `--proto-root`、一个或多个源码路径和 `--output`；`--include` 可重复，用于指定导入根目录。Build 输出带完整依赖的 `contracts.pb`，以及可放入包 sidecar 既有 `data_types` 字段的数组 `data_types.json`。将这些生成产物与实现一起放进待验证的软件包；不要手改或提交示例输出。`--check` 比较两个完整输出，缺失或过期均以非零状态退出。源码无法投影时，在写输出前失败。构建不安装包、不调用网络、不启动 Run，也不产生动作。

共享选项定义于 [capability.proto](../../../contract/proto/options/capability.proto)。[姿态测试样例](../../../tests/fixtures/proto_capabilities/posture.proto)用一个参数类型表达站立和趴下。新增符合既有机制的动作时修改包实现与 Proto 声明，再重新 Build、Apply；声明不会补出尚不存在的驱动。

## 硬件命令示例

**适配器。** 适配器包将生成的描述符数组放入 sidecar，并实现准确类型化的命令输入。按 [EOS 命令注册][doc:sdk.eos.hardware.protobuf-commands]选择命令载体、安全适配器、Dispatcher part 和快照绑定。实测姿态输出必须通过完成检查声明的资源别名提供相同姿态字符串。新增枚举值需要新的数据类型身份；直接修改已注册 Schema 会拒绝。

**集成验证。** 仓库测试编译该源码，经 EOS profile 准入注册结果，从所选命令端口生成模型视图，再以模拟观测通过 EI Context／Bridge 执行两种姿态。适配器拥有的检查会覆盖故意错误的模型检查。这些是模拟集成验证，不是实机资格证明。可复现验证命令归[贡献指南][doc:contributing.verify-the-changed-boundary]所有。

**步态。** [gait.proto](../../../tests/fixtures/proto_capabilities/gait.proto)通过同一生成器与运行接口新增独立的 `robot.gait.set` 示例，使用示意的 walk／trot 选项，不表示某个实际机器人支持这些选项。真实 EOS owner／worker 集成测试构建临时 native v2 适配器，经 Dispatcher 执行两种姿态，拒绝冲突 ID 和错误参数，检查生成快照并要求 base Stop 证明。

## 类型与约束选项

在导出消息上声明 `(island.node.v1.payload)`。普通嵌套消息提供结构，但不会自动成为独立导出身份。选项是 Build 元数据，不是模型填写的动作参数。

| Payload 字段 | 含义与校验 |
| --- | --- |
| `id`、`version` | 必填的带命名空间 SDK 数据类型身份，以及匹配的 `major.minor` 版本；遵循既有描述符冲突规则。 |
| `description` | 必填非空描述符用途；命令最多 1024 个 UTF-8 字节。 |
| `max_payload_bytes` | 必填的正 JSON 编码字节上限；命令为 1–16384 字节，不会扩大 owner 信封或快照上限。 |
| `capability` | 可选逻辑命令名；存在时为 1–128 个 ASCII 字母、数字、点、下划线或连字符。省略时导出普通数据类型。 |
| `stop_semantics`、`completion_semantics` | 命令必须提供的非空说明，各最多 1024 个 UTF-8 字节；文字不能替代 Stop 实现或实测证据。 |
| `completion_checks` | 可选、最多八项适配器拥有的相等检查。每项包含 `member_id`（1–128 个 UTF-8 字节）、`pointer`（RFC6901 对象字段路径，最多 256 字节）和 `argument`（必填的顶层标量参数）。预期值取该参数的已准入值。`sample`、`sequence`、`timestamp` 元数据不能证明效果。Apply 要求匹配的标量观测及已准入的前置资源；空检查不能使自动效果验证合格；[Execute][doc:nodes.ei.bridge.command] 仅在显式配置时允许未验证效果。 |

在字段上声明 `(island.node.v1.rules)`。所有对象均封闭，未知字段拒绝。`required:true` 要求键存在；否则省略时保留缺失，不注入 Protobuf 默认值。`json_name`（包括 Protobuf 默认的 lowerCamelCase 拼写）就是实际 JSON 键。

| 规则 | 投影与边界 |
| --- | --- |
| `required` | 默认 false；true 将字段加入对象的必填键集合。 |
| `minimum`、`maximum` | 可选有限数值边界；浮点字段必须同时声明两者。整数约束必须为整数，且不能扩大 Protobuf 32 位范围；倒置范围拒绝。 |
| `min_length`、`max_length` | 字符串字符数边界；必须提供 1–16384 的最大长度，最小长度默认零。 |
| `min_items`、`max_items` | repeated 字段项数；必须提供 1–1024 的最大项数，最小项数默认零。元素约束仍逐项生效。 |
| `description`、`unit`、`frame`、`positive_direction` | 可选语义元数据，分别生成 `description`、`x-unit`、`x-frame`、`x-positive-direction`。作者必须明确物理单位、坐标系和正方向，不能仅靠字段名表达。 |

枚举在每个可用值上用 `(island.node.v1.wire_value)` 指定准确 JSON 字符串。未注解的零值／未指定值被排除；未注解的非零值、重复 wire 字符串均拒绝。最多 256 个选项，每项最多 1024 个 UTF-8 字节。支持布尔值、有界有符号／无符号 32 位整数、浮点、字符串、枚举、嵌套对象及有界 repeated 字段。对象最多 64 个字段，嵌套限制为八层；每个对象可以包含一个由 2–32 个成员组成的显式 `oneof`。JSON 载体要求恰好出现一个成员键，即使其值为 false 或零；生成结果为封闭对象与 `oneOf` 必填键分支。成员不能单独声明 `required:true`。proto3 optional 的合成分组仍保留普通可选键语义。map、同一对象中的多个显式 oneof、递归、bytes 和 64 位整数明确拒绝。这是有界 JSON 载体，不宣称兼容 Protobuf JSON 或二进制 wire，尤其不能把大整数身份悄悄转换成浮点数。

## 兼容与部署

生成的命令 Schema 带 `x-isos-command`，其中 `format:"protobuf_command/1"` 及能力、说明、完成规则来自声明。该注解属于描述符身份。EOS 注册命令端口时再次检查有界 Schema 子集。

生成的 `oneof` 用于校验选择了哪种操作参数，不会补出每种操作的物理完成规则。当前完成注解将必填顶层标量参数绑定到声明的观测字段，不自动推导嵌套参数映射、各操作的结果解释或任务等待步骤。[任务执行][doc:nodes.ei.cognition.context]仍要求控制通过准入；可选效果验证模式另外要求合格的完成证据。描述符注册成功或独立编排试验不能证明实机资格。同一 ID 下修改约束或枚举会拒绝；应发布新的准确数据类型版本，并绑定新的包版本。

## 从 Build 到 Runtime

部署顺序是 **Build → 配置与 Check → Apply → Run → Runtime**。Build 准备发行产物，Check 和 Apply 准备所选部署；这些操作本身不提交执行器命令。

| 阶段 | 职责与保留结果 |
| --- | --- |
| Build | 将 Proto 类型和结构化约束编译为 `contracts.pb` 与 `data_types.json`，把生成描述符和适配器实现一起打入软件包。构建得到产物，不等于正式发布或已应用部署。 |
| 配置与 Check | 安装已验证的精确包版本，选择节点类型、设置、端口和能力绑定，保存图，再 Check 该修订版。需要时，软件包配置 Check 仍是独立操作。 |
| Apply | 准入所选包字节和已保存的图修订版，解析 Dispatcher 与观测绑定，准备固定的所有者配置。Apply 消费生成描述符，不编译 Proto。 |
| Run | 复核已应用输入及所需 owner 特性，分配运行身份，并启动所选实现。初始化加载选定描述符，不重新生成 Schema。 |
| Runtime | 每次根据模型或程序输入构造新的 JSON payload，按选定描述符校验，再经 EOS 准入提交给适配器。回执与独立完成证据保留既有含义。 |

**修改声明：** 修改 payload 字段、约束或选项并改变 Schema 时，需要新的数据类型身份、新的包 Build 与已验证发行版，选择该版本并 Check，然后 Apply、Run。只修改图设置或绑定时，使用所选包重新 Check、Apply、Run。符合已应用 Schema 的新参数值属于普通运行时调用。重启未改变的部署不会编译已编辑的 Proto，也不会自动采用其他包版本。

**保留的 JSON：** 生成的 Schema 和描述符仍须随产品或软件包发布，或嵌入消费者。共享 EOS action／body／world Schema JSON 及其清单属于忽略的 Build 产物，不再作为源码文件提交。实际调用数据、部署配置、夹具及示例各有职责。受支持调用者迁移到生成描述符后，删除重复的手写 payload 格式定义；不要删除这些运行输入或生成产物。

共享 EOS action、body 和 world Schema 使用独立的[共享 EOS 源码投影][doc:sdk.eos.contract-source-map]及其 `options/schema.proto` 结构化规则。其内嵌 `json_schema` 字符串选项已删除，已发布 JSON Schema 的身份与校验语义保持不变。共享投影支持的类型及兼容规则不会扩大这里的软件包命令子集。工具也不会把现有 `CapabilityService` Proto 自动变成新的在线执行服务。

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:nodes.ei.bridge.command]: <../../specs/node/ei/mission/command_cn.md>
[doc:nodes.ei.cognition.context]: <../../specs/node/ei/cognition/context_cn.md>
[doc:sdk.eos.contract-source-map]: <../../specs/core/eos/node-sdk_cn.md#doc-sdk-eos-contract-source-map>
[doc:sdk.eos.hardware.protobuf-commands]: <../../specs/core/eos/adapters_cn.md#doc-sdk-eos-hardware-protobuf-commands>
[doc:sdk.node.data-and-connections]: <data-and-connections_cn.md>
[doc:sdk.node.protobuf:en]: <../../../docs/api/node/protobuf.md>
<!-- doc-links:end -->
