# 数据类型契约

[English][doc:types.descriptors:en] | [API][doc:interfaces] > 数据类型契约

数据类型描述符为 IsOS、EI 和 EOS 核心定义端口间传递值的统一契约。共享注册表同时纳入产品契约源码中的内置描述符和已验证软件包提供的带命名空间描述符。各归属方负责验证值，并执行自己的交付与准入规则。

**描述符。** 描述符确定载荷的版本化标识、编码、模式和字节上限。端口引用其精确 ID。

**内置类型。** [描述符目录](#doc-built-in-descriptors)列出归属方 profile 与场景载荷的 ID，并链接到对应契约。

**契约源码。** 从[编写的源码][doc:contracts]修改模式。产品在构建时生成资源，并按共享锁文件核对。

<a id="数据类型描述符与注册"></a><a id="data_types"></a><a id="data_types--节点数据类型"></a><a id="doc-sdk-node-node-data-types"></a>

## 描述符字段

发行版贡献或核心目录只声明一次数据类型。注册[端口][doc:sdk.node.node-ports]引用其精确 `id`。IsOS 在 Apply 前拒绝重复 ID、缺失的载荷元数据和不匹配的端口身份。不兼容的结构或含义需要新版本 ID。生产者负责载荷字节与授权。

| 字段 | 类型／单位 | 含义与验证 | 缺失／默认值 |
| --- | --- | --- | --- |
| `id` | 非空字符串／类型 ID | 供端口和边使用的稳定身份。软件包贡献的 ID 以 `@v<version>` 结尾。 | 必填。 |
| `version` | 非空字符串／模式版本 | 本负载含义的版本，与软件包及 HTTP 版本独立。 | 必填。 |
| `purpose` | 非空字符串／展示文字 | 解释消费者可如何使用该值。 | 必填。 |
| `media_type` | 非空字符串／MIME 类型 | 描述表现形式；`json_v1` 要求 `application/json`。消费者还必须检查编解码器及模式。 | 必填。 |
| `codec` | 非空字符串／编码 ID | 标识准确编码，例如 JSON、UTF-8、图像、像素或音频编码。 | 必填。 |
| `schema` | 有效 JSON Schema 对象／负载结构 | 归属方定义结构化值或平面的形状及单位。若存在 `x-unit`，它必须是非空字符串。 | 必填。 |
| `max_payload_bytes` | 1–100,000,000 的整数／字节 | 在呈现或传输前限制单个编码负载。 | 必填。 |

同一组字段可描述记录、文本、时间序列、图像、像素平面、深度、检测和音频。渲染器只在检查注册端口、编解码器、媒体类型、模式、大小上限及自身能力后选择方法；[UI 选择][doc:sdk.isos.generic-output-data-selection]说明此过程。类型名称本身不授权解码。

IsOS 在软件包验证或 Apply 时检查描述符完整性、JSON Schema 语法、单位注解和声明的字节上限。归属方依据该上限、模式和语义规则检查每个编码值，包括来源身份、新鲜度、坐标系、单位、有限数值、向量和图像尺寸以及资源可用性。准确的数据 ID 不意味着转换、传输或执行器授权。大型媒体和数据集使用有界引用；新二进制编解码器须有解码器和字节上限后才能注册。

<a id="doc-sdk-node-unified-datatype-registration"></a>

## 统一数据类型注册

根目录 `contract/` 资源定义可复用载荷。IsOS 和 EOS 直接使用共享 Rust 节点 SDK。Python EI SDK 通过版本化绑定将数据类型声明及精确引用交给同一校验器。各归属方在运行前从规范描述符和已验证的软件包贡献构建选定的注册表。节点导入 SDK 规范载荷，或在实现旁声明带命名空间的本地载荷。SDK 从这些声明生成注册和导出元数据。

**复用包数据类型：** 在提供包发布的 `node_contributions.data_types` 中定义一次描述符。使用方在 `dependencies` 中声明提供包的精确 ID 和版本，并将描述符的精确 ID 填入端口的 `data_type`。端口仍需声明自己的交付契约。IsOS 在节点目录的 `data_types` 中列出已安装的描述符，并从图的已验证依赖闭包解析选定的描述符。EOS 在验证贡献端口之前加载这些描述符。描述符保存在已验证包的 sidecar 中。如果已安装包或受保护的图仍需要该提供包，IsOS 会阻止移除。移除提供包后，其描述符将从已安装目录消失，除非另一个已验证包提供相同的定义。缺少必需提供包的图无法通过 Apply。

描述符严格保留上述七个字段。完全相同的重复引用合并为一个定义；版本、用途、媒体类型、编解码器、模式或编码字节上限的任何差异均拒绝。本地或包声明不能占用标准身份，即使定义完全相同。包固定信息与来源是独立溯源信息，不属于载荷含义。多个已验证包可共享相同贡献定义；选定目录保留确定性的来源归属。新增贡献身份使用点分命名空间和与 `version` 一致的准确 `@v<主版本>.<次版本>` 后缀；标准兼容性保留已发布身份。

注册表查找准确、顺序确定，调用方不能修改已注册定义。SDK 在消息处理前离线解析模式引用；无法解析的引用在注册时拒绝。JSON Schema 方言遵循显式 `$schema`，默认使用 draft 2020-12。通用字节与模式检查断言支持的标准格式，并使用注册描述符和显式准入的上限。归属方门面保留语义验证与授权：匹配数据类型不会创建路由或授予运动权限。既有 EOS 四元数、通道检查以及单独准入的图像大小策略仍属于归属方契约，不是节点自行推断的通用注册例外。

`node info` 展示各使用数据类型的完整描述符、标准或包来源以及所属端口绑定。声明元数据与运行时有效上限必须保持可区分。配置、服务依赖与不支持的能力必须显式表达；注册表或归属方不可用时不能猜测载荷元数据。共享一致性夹具 `contract/foundation/fixtures/datatype-registry-v1.fixture.json` 在两个 SDK 中检查身份、冲突、标准身份保护和编码载荷拒绝。

<a id="doc-built-in-descriptors"></a><a id="内置描述符目录"></a>

## 内置描述符

内置目录列出归属方配置和场景的已注册描述符及其版本化载荷契约。

<a id="data_types--隔离节点库与场景描述符身份"></a>

### 隔离节点库与场景描述符身份

隔离节点库使用归属核心配置表示 `0.2.1` 和节点类型后缀 `@v0.2`；保存图仍为 `0.2.1`，起始图既有数据含义保持不变。新增的 JSON v1 描述符使用准确 ID；归属接口定义字段及可执行的验证。新增隔离处理器的输入端口是可选声明；归属方直接调用不会创建图边或路由。下列场景描述符没有处理器或端口。

| 归属方 | 既有注册 ID | 新增 ID |
| --- | --- | --- |
| EI | `resource_bundle@v0.2`、`observation_set@v0.2`、`context_snapshot@v0.2`、`selected_mission@v0.2`、`primitive_proposal@v0.2`、`health_update@v0.2` | `language_instruction@v0.2`、`vla_input@v0.2`、`grounded_goal@v0.2`、`motion_proposal@v0.2`、`prediction@v0.2`、`memory_reference@v0.2` |
| EOS | `image_frame@v0.2`、`joint_state@v0.2` 以及下文既有的硬件和机械臂类型 | `sample_request@v0.2`、`physical_event@v0.2`、`device_status@v0.2`、`stop_request@v0.2`、`stop_latch@v0.2`、`evidence_record@v0.2`、`episode_reference@v0.2`、`gap_record@v0.2`、`manifest_request@v0.2`、`dataset_manifest_reference@v0.2` |
| 仅 EOS 场景数据 | — | `depth_frame_ref@v0.2`、`segmentation_mask_ref@v0.2`、`point_cloud_ref@v0.2`、`physical_detection@v0.2`、`imu_sample@v0.2`、`force_torque_sample@v0.2`、`tactile_sample@v0.2`、`contact_event@v0.2`、`audio_chunk_ref@v0.2` |

这些名称表示不同含义，不是别名。EI 拥有认知和提案语义；EI 运动提案绝不是 EOS 命令。EOS 拥有测量、物理状态、证据来源和 Dispatcher 准入。直接处理器的验证、不可用状态和 Stop 行为见 [EI 隔离库][doc:sdk.ei.library.isolated-ei-cognition-nodes]及 [EOS 隔离库][doc:sdk.eos.library.isolated-eos-node-library]。仅描述符类型及其限制见 [EOS 场景数据契约][doc:types.scene.eos-physical-scene-data]。

mock 图使用 JSON v1 [激活](#doc-types-button-activation)和[关节位置命令][doc:types.hardware.jointpositioncommandv02]描述符。命令准入见 [EOS 机械臂控制][doc:interfaces.server.eos.eos-demo-arm-activation]。

通用 EOS 硬件声明新增 `image_frame@v0.2`、`base_state@v0.2`、`joint_state@v0.2`、`base_twist_command@v0.2` 和 `joint_position_command@v0.2`。它们使用 JSON v1 描述符和准确的边类型身份。其语义及命令准入边界见 [EOS 通用硬件契约][doc:sdk.eos.hardware.general-eos-hardware-declarations]。

<a id="doc-types-button-activation"></a>

### 激活事件

`button_activation@v0.2` 在图中传递一次激活。接收方通过事件 ID 将投递与结果关联。JSON 对象只接受以下两个字段，均为必填。

| 字段 | 取值 |
| --- | --- |
| `event_id` | 长度为 1–64 个字符的字符串，可用 ASCII 字母、数字、下划线、英文句点或连字符。每次独立激活使用新的 ID。 |
| `kind` | 固定字符串 `"activate"`。 |

```json
{
  "event_id": "click-1",
  "kind": "activate"
}
```

注册的 JSON v1 编码上限为 1,024 字节。详见[载荷模式定义](../../../contract/foundation/schemas/node/button_activation.v0.2.schema.json)和[按钮投递及重复事件处理][doc:nodes.isos.ui.input.button-group-interface]。

<a id="doc-contract-sources"></a><a id="共享契约与源码资源"></a>

## 契约源码

<a id="doc-contract-source-tree"></a><a id="契约源码"></a>

IsOS 维护 [`contract/`](../../../contract) 下的共享机器可读定义。EI 和 EOS 读取这些资源。[节点声明][doc:sdk.node]和服务器消息的公开含义由所属接口定义。下表标明定义或生成契约的文件位置。

| 范围 | 权威输入与派生产物 |
| --- | --- |
| 数据类型描述符 | [`foundation/schemas/node/payloads.json`](../../../contract/foundation/schemas/node/payloads.json)及其离线模式引用定义规范图载荷。 |
| 节点声明和原生 ABI | [`node/`](../../../contract/node)包含原生头文件。共享节点模式和一致性夹具位于 `foundation/`。 |
| EOS 服务和载荷 | [`proto/`](../../../contract/proto)定义线协议。Build 生成 action、body 和 world 的 40 份 JSON Schema 及 `schemas/eos.manifest.json`。EOS HTTP 注解生成 `schemas/north-http.openapi.json`。 |
| EI 操作接口模型 | [EI 模型](../../../ei/core/bridge/operator/models)定义线协议结构。所属方锁文件固定已发布的标识及摘要。EI Build 将 JSON 导出到 `data/generated/contracts/ei/northbound/`。 |
| IsOS 客户端与归属方消息 | [`isos/client/`](../../../contract/isos/client)包含用于 UI 和软件包操作的版本化 TypeScript 契约。Build 将 JSON 投影写入忽略的生成目录。共享设置响应位于 [Foundation](../../../contract/foundation/schemas/setup/setup-reply.v3.json)。 |
| 共享传输 | [`foundation/transport/aib1.json`](../../../contract/foundation/transport/aib1.json)、`foundation/schemas/transport/` 与共享夹具定义 [CPU bridge][doc:sdk.infra]。 |
| 私有模型校验 | [`foundation/schemas/models/`](../../../contract/foundation/schemas/models)包含与提供方无关的请求和响应模式。私有实现记录留在所属组件。 |

根目录还包含发行支持矩阵（`version-support.toml`）、受审阅的目录与锁文件，以及共享基础库 ABI。产品和 SDK 的一致性输入保留在其验证的契约旁。仅用于测试的 IsOS HTTP、管理器和初始化示例位于 `tests/fixtures/isos-interfaces/`。受支持的读取器或发行证据仍引用兼容模式时，保留其锁定身份。

EOS 生成资源在源码检出中被忽略，并随产品交付到 `share/isos/contract/` 中的固定路径。全新检出须先 Build，再检查目录、指纹与生成产物。`--no-build` 安装校验现有文件。Check、Apply 和 Run 使用已有文件。

**纳入 Git 的文件。** 提交手写的 JSON Schema，包括图和载荷校验规则。EI 操作接口模型使用审阅过的摘要锁，JSON 模式由构建生成。提交手写 Protobuf、TypeScript 源码、目录和指纹锁。构建将可重现的 EOS 和 IsOS 客户端模式写入 `data/generated/contracts/installer/schemas/`。已发布的生成模式仍由锁文件绑定，以便复现安装。发行组装将这些模式暂存到逻辑路径 `contract/schemas/` 下。Rust 将内嵌的客户端投影生成到 Cargo 输出目录。本地预览和中间模式保留在被忽略的构建目录。

**查看规范类型。** 使用 `isos type list` 列出精确 ID，使用 `isos type list --json` 获取 JSON 数组，或使用 `isos type info joint_state@v0.2` 查看完整描述符。这些命令离线读取编译后的规范注册表。官方 SDK 文件见[软件包负载绑定][doc:sdk.package.bindings]，软件包贡献的端口类型可通过所属节点的查看命令获取。

**构建契约产物。** 确保 PATH 中有 `protoc` 和 Node.js，准备好 EI 构建环境，并执行 `npm ci --prefix ui` 安装 UI 依赖，然后从仓库根目录运行。

```sh
cmake --preset default
cmake --build build/aether --target contract_proto
cmake --build build/aether --target contract_schemas
```

`contract_proto` 将 `contract/proto/` 中的源文件及导入定义编译为 `build/aether/contracts/sources.pb`。`contract_schemas` 在 `data/generated/contracts/installer/schemas/` 下生成 EOS action、body 和 world 的 JSON Schema、清单以及 North HTTP OpenAPI。两个目标可独立运行。从源码安装时，安装器使用相同的生成器，并按照审阅过的契约清单组装安装目录。`--no-build` 要求生成物已准备且通过清单校验。

<a id="doc-contract-node-source"></a><a id="isos-节点契约源码"></a>

**节点模式。** `foundation/schemas/graph/` 保存当前注册类型模式、规范化归属方实例模式、保存实例模式及池模式。保存图通过映射键标识节点实例，归属方投影保留显式 `id`。

<a id="doc-contract-proto-source"></a><a id="protobuf-契约源码"></a>

**Protobuf 源码。** 导入路径相对于 `contract/proto/`。保持 `island.eos.*` 包名稳定，源码导入路径变更时重新生成受影响的绑定。`google/api/` 在标准导入路径提供最小兼容 HTTP 注解定义。

<a id="doc-contract-southbound-source"></a><a id="南向硬件边界"></a>

**南向硬件。** EOS Rust 运行时拥有[南向接口][doc:sdk.eos.contract-source-map]，Dispatcher 负责选定适配器的命令准入。

<a id="contract-catalog"></a>

### 契约目录

IsOS 维护 [`contract/catalog.json`](../../../contract/catalog.json)。这是共享契约资源的发现与归属目录，独立于图的 `<core>/<layer>/<group>/<node>` 类型和实例身份。每条目录记录包含稳定的 `id`、`purpose`、`origin`、`kind`、`owner`、`consumers`、`domains` 和 `paths`。`owner` 指源码维护方，`consumers` 指只读使用方；`origin` 说明文件是手写、与其他模型核对、生成或引入的依赖。这些标签不授予运行时权限，也不替代拥有方的线协议接口。

每个资源恰好属于一个目录。`paths` 是相对于契约根目录的逻辑匹配模式。在源码检出目录中，目录校验从已准备的 Build 目录读取 EOS 生成物；在安装共享目录中，从契约根目录读取。上述输入中的每个 `.proto`、`.h`、`.json` 和 `.ts` 资源均须归类。Markdown 指南及目录文件除外。每个模式至少匹配一个文件。支持的类别为 `graph-schema`、`native-abi`、`protobuf-service`、`protobuf-message`、`protobuf-dependency`、`json-schema`、`generated-json-schema` 和 `generated-openapi`。目录 ID 与领域标签使用小写连字符名称。维护方和使用方使用 `isos`、`ei` 或 `eos`。

新增契约时，按用途和使用方归类，更新路径模式并运行校验器，同时更新所属接口页及受影响的生成产物。

**检查目录。** 在仓库根目录运行以下命令。

```sh
# 先准备 EOS 构建产物，再检查目录。
ei/.venv/bin/python scripts/generate_eos_contracts.py
ei/.venv/bin/python scripts/generate_eos_contracts.py --check
ei/.venv/bin/python scripts/generate_north_http_openapi.py
ei/.venv/bin/python scripts/generate_north_http_openapi.py --check
# 检查元数据、覆盖率与重复归类，输出用途和数量摘要。
python3 scripts/check_contract_catalog.py
# 解释文件用途及生成它的 Protobuf 源码。
python3 scripts/check_contract_catalog.py --explain schemas/actions/arm_movej.v1.json
# 按标签筛选归类；也可使用 --catalog。
python3 scripts/check_contract_catalog.py --list --domain perception --consumer ei
# 覆盖通过、未分类、重复分类和单文件解释。
python3 -m unittest tests/test_contract_catalog.py
```

目录随产品交付到 `share/isos/contract/`，其中路径仍相对于该契约根目录。

<a id="doc-contracts-unified-contract-validation"></a>

### 统一契约校验

`manifest.lock.json` 固定目录覆盖、资源摘要与 schema 身份。相同身份的不同定义、未分类资源、未解析或远程引用，以及已固定身份的内容变更都会被拒绝。修改模式应使用新身份，并在所属接口复核语义兼容性。

**更新生成输出。** 运行以下命令前，先审核新增资源并为变更模式分配新身份。

```sh
# 审核后更新锁文件，再生成传输常量；不要直接修改生成的 Rust/Python 常量。
python3 scripts/check_contract_catalog.py --write-lock
python3 scripts/generate_transport_contracts.py
# 检查客户端与北向模型漂移。
node scripts/generate_client_contracts.mjs --check
python3 scripts/ei/check_northbound_schemas.py
```

EI 将加载的契约 JSON 与编译时清单指纹和固定的资源摘要核对。[CPU bridge 会话契约][doc:sdk.infra]定义归属方何时比较完整摘要及拒绝不兼容的对端。修改编写输入或生成消费者后，运行[仓库检查][doc:contributing.verify-the-changed-boundary]的 contracts 范围。

<!-- doc-links:start -->
[doc:contracts]: <#契约源码>
[doc:contributing.verify-the-changed-boundary]: <../../contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:interfaces]: <../../api_cn.md>
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../server/eos_cn.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:nodes.isos.ui.input.button-group-interface]: <../../specs/node/isos/ui/button_cn.md#doc-nodes-isos-ui-input-button-group-interface>
[doc:sdk.ei.library.isolated-ei-cognition-nodes]: <../../specs/core/ei/library_cn.md#doc-sdk-ei-library-isolated-ei-cognition-nodes>
[doc:sdk.eos.contract-source-map]: <../../specs/core/eos/node-sdk_cn.md#doc-sdk-eos-contract-source-map>
[doc:sdk.eos.hardware.general-eos-hardware-declarations]: <../../specs/core/eos/adapters_cn.md#doc-sdk-eos-hardware-general-eos-hardware-declarations>
[doc:sdk.eos.library.isolated-eos-node-library]: <../../specs/core/eos/library_cn.md#doc-sdk-eos-library-isolated-eos-node-library>
[doc:sdk.infra]: <../node/infra_cn.md>
[doc:sdk.isos.generic-output-data-selection]: <../../specs/core/isos/node-sdk_cn.md#doc-sdk-isos-generic-output-data-selection>
[doc:sdk.node]: <../../api_cn.md#doc-api-nodes>
[doc:sdk.node.node-ports]: <../node/declaration_cn.md#doc-sdk-node-node-ports>
[doc:sdk.package.bindings]: <../package/bindings_cn.md>
[doc:types.descriptors:en]: <../../../docs/api/type/descriptors.md>
[doc:types.hardware.jointpositioncommandv02]: <hardware/manipulator_cn.md#doc-types-hardware-jointpositioncommandv02>
[doc:types.scene.eos-physical-scene-data]: <scene_cn.md#doc-types-scene-eos-physical-scene-data>
<!-- doc-links:end -->
