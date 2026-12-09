# 数据类型描述符与注册

<a id="data_types"></a><a id="data_types--节点数据类型"></a><a id="doc-sdk-node-node-data-types"></a>

内置载荷身份、schema、codec 与字节限制来自根目录 `contract/schemas/node/payloads.json`，消费者解析其离线 schema 引用。同一身份的不同内容会被拒绝。语义变更应发布新版本身份并保留旧定义。已验证外部包提供自身不可变、带命名空间的 schema。不同包发布中的相同定义合并为一个注册项；节点与包选择仍保留精确发布身份。见[共享契约治理][doc:contracts.unified-contract-validation]。

本契约供生产者、消费者和 IsosUI 渲染器使用。发布贡献或核心目录只声明一次数据类型；注册[端口][doc:sdk.node.node-ports]引用其准确 `id`。IsOS 在 Apply 前拒绝重复 ID、缺失的负载元数据和不匹配的端口身份。不兼容的结构或含义必须使用不同的版本化 ID。生产者拥有负载字节与授权。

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

根目录 `contract/` 资源继续作为可复用载荷定义的权威来源，不新增网络注册服务。Rust 共享节点 SDK 与 Python EI SDK 实现同一注册契约。各归属方在运行前从标准描述符和已验证包贡献构建选定注册表。节点导入 SDK 标准载荷，或在节点旁声明带命名空间的本地载荷；SDK 编译负责生成注册与导出元数据。普通节点新增不需要手写 Core 目录项。

**复用包数据类型：** 在提供包发布的 `node_contributions.data_types` 中定义一次描述符。使用方在 `dependencies` 中声明提供包的精确 ID 和版本，并将描述符的精确 ID 填入端口的 `data_type`。端口仍需声明自己的交付契约。IsOS 在节点目录的 `data_types` 中列出已安装的描述符，并从图的已验证依赖闭包解析选定的描述符。EOS 在验证贡献端口之前加载这些描述符。描述符保存在已验证包的 sidecar 中。如果已安装包或受保护的图仍需要该提供包，IsOS 会阻止移除。移除提供包后，其描述符将从已安装目录消失，除非另一个已验证包提供相同的定义。缺少必需提供包的图无法通过 Apply。

描述符严格保留上述七个字段。完全相同的重复引用合并为一个定义；版本、用途、媒体类型、编解码器、模式或编码字节上限的任何差异均拒绝。本地或包声明不能占用标准身份，即使定义完全相同。包固定信息与来源是独立溯源信息，不属于载荷含义。多个已验证包可共享相同贡献定义；选定目录保留确定性的来源归属。新增贡献身份使用点分命名空间和与 `version` 一致的准确 `@v<主版本>.<次版本>` 后缀；标准兼容性保留已发布身份。

注册表查找准确、顺序确定，调用方不能修改已注册定义。SDK 在消息处理前离线解析模式引用；无法解析的引用在注册时拒绝。JSON Schema 方言遵循显式 `$schema`，默认使用 draft 2020-12。通用字节与模式检查断言支持的标准格式，并使用注册描述符和显式准入的上限。归属方门面保留语义验证与授权：匹配数据类型不会创建路由或授予运动权限。既有 EOS 四元数、通道检查以及单独准入的图像大小策略仍属于归属方契约，不是节点自行推断的通用注册例外。

`node info` 展示各使用数据类型的完整描述符、标准或包来源以及所属端口绑定。声明元数据与运行时有效上限必须保持可区分。配置、服务依赖与不支持的能力必须显式表达；注册表或归属方不可用时不能猜测载荷元数据。共享一致性夹具 `contract/node/datatype-registry-v1.fixture.json` 在两个 SDK 中检查身份、冲突、标准身份保护和编码载荷拒绝。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [数据类型接口][doc:types]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：api/type</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [内置描述符目录](catalog_cn.md)
  - [EI 共享认知数据类型](cognition_cn.md)
  - [共享硬件载荷](hardware_cn.md)
  - [场景数据类型](scene_cn.md)
- 下级目录：
  - [hardware/](hardware/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contracts.unified-contract-validation]: <../../contract_cn.md#doc-contracts-unified-contract-validation>
[doc:project]: <../../../README_cn.md>
[doc:sdk.isos.generic-output-data-selection]: <../../specs/core/isos/node-sdk_cn.md#doc-sdk-isos-generic-output-data-selection>
[doc:sdk.node.node-ports]: <../node/declaration_cn.md#doc-sdk-node-node-ports>
[doc:types]: <../type_cn.md>
<!-- doc-links:end -->
