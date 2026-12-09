# 共享契约与源码资源

[English][doc:contracts:en] · [文档][doc:docs]

IsOS 管理仓库根目录的 [`contract/`](../contract)；EI 和 EOS 只读使用这些共享契约。所属[接口页面][doc:sdk]通过易读的 JSON 示例解释公开载荷；契约文件是用于校验和生成的机器可读源码。产品和 EI 的出厂配置位于仓库根目录的 [`config/`](../config) 中；安装后的产品保留自己的 `share/isos/` 布局。

| 源码目录 | 所属组件与内容 | 源码状态 |
| --- | --- | --- |
| [`contract/catalog.json`](../contract/catalog.json) | IsOS 契约目录与标签；[目录规则](#contract-catalog) | 手写分类 |
| [`contract/node/`][doc:contract.node:en] | IsOS 节点类型和实例 JSON Schema | 手写契约 |
| [`contract/proto/`][doc:contract.proto:en] | IsOS 管理的共享 Protobuf 服务和类型化载荷源码 | 手写契约 |
| [`contract/proto/google/api/`](../contract/proto/google/api/annotations.proto) | 为标准 Google API HTTP 注解导入路径提供最小兼容声明 | 手写依赖声明 |
| `contract/schemas/actions/`、`body/`、`world/` | 共享 EOS 运行时 JSON Schema；`schemas/eos.manifest.json` 记录身份和校验和 | 忽略的 Build 产物；从 Proto 生成并随安装包交付 |
| [`contract/schemas/models/`](../contract/schemas/models) | 私有、提供方无关的模型请求与响应校验 | 手写契约 |
| [`contract/schemas/northbound/`](../contract/schemas/northbound) | 共享 EI 北向 JSON Schema | 与 EI 线模型核对 |
| [`contract/schemas/north-http.openapi.json`](../contract/schemas/north-http.openapi.json) | 共享 North HTTP 适配器描述 | 从共享 EOS HTTP 注解生成 |

IsOS 维护此源码目录、共享契约源码和生成的 schema。EI 和 EOS 只读使用这些资源；执行职责仍由各组件承担。操作默认值归类型化实现与具名预设。`config/ei.toml` 保存注释设置，`config/prompt.toml` 拥有生效提示数据，显式私有覆盖目录保持分离。出厂资源不链接到可变部署文件。源码仓库不再有 `share/` 目录。构建和安装规则保留已安装的 `share/isos/` 路径。教学示例位于 [`examples/`][doc:examples:en]；公共字段含义由各组件的 `interfaces/` 页面定义。

**生成物存储：** action、body、world 的 40 份 JSON Schema 及 EOS 清单不再提交到 Git。Build 在上述忽略路径生成运行资源；开发构建、EI 构建和产品打包准备这些文件，`--no-build` 安装只校验已有产物。全新检出需先 Build，再运行目录、指纹及生成物检查。Check、Apply、Run 和 Runtime 不会补生成缺失文件。已安装版本保留这些固定资源，无需编译器。

<a id="contract-catalog"></a>

## 契约目录

IsOS 维护 [`contract/catalog.json`](../contract/catalog.json)。这是共享契约资源的发现与归属目录，独立于图的 `<core>/<layer>/<group>/<node>` 类型和实例身份。每条目录记录包含稳定的 `id`、`purpose`、`origin`、`kind`、`owner`、`consumers`、`domains` 和 `paths`。`owner` 指源码维护方，`consumers` 指只读使用方；`origin` 说明文件是手写、与其他模型核对、生成或引入的依赖。这些标签不授予运行时权限，也不替代拥有方的线协议接口。

| 要查找 | 位置 | 应修改 |
| --- | --- | --- |
| 图节点规则和原生 ABI | `node/` | 对应的 schema 或头文件 |
| 跨归属方服务或载荷 | `proto/` | 对应的 Protobuf 源码 |
| EOS 运行时 JSON 校验 | `schemas/actions/`、`schemas/body/`、`schemas/world/` | 对应的 `<domain>/<name>.proto` 源码 |
| EI 北向校验 | `schemas/northbound/` | 共享 schema 与 EI 线模型 |
| 私有模型提供方校验 | `schemas/models/` | 对应的私有 JSON Schema |
| North HTTP API 描述 | `schemas/north-http.openapi.json` | EOS HTTP Protobuf 标注 |

每个资源恰好属于一个目录。`paths` 是相对于 `contract/` 的 glob 模式。该目录中的每个 `.proto`、`.h` 、`.json` 和 `.ts` 资源都必须分类；Markdown 指南和目录文件除外。每个模式至少匹配一个文件。支持的类别为 `graph-schema`、`native-abi`、`protobuf-service`、`protobuf-message`、`protobuf-dependency`、`json-schema`、`generated-json-schema` 和 `generated-openapi`。目录 ID 与领域标签使用小写连字符名称。维护方和使用方使用 `isos`、`ei` 或 `eos`。

首批目录区分节点接口、原生 ABI、拥有方服务、类型化载荷、外部接口、私有模型 schema、Google API 兼容声明、生成的 EOS 运行时 schema、EI 北向 schema 和生成的 North HTTP OpenAPI。项目导入路径相对于 `proto/`；`island.eos.*` 包名保持不变。此调整会改变 Protobuf 描述符文件名，因此需要重新生成消费方代码。`proto/google/api/` 保存采用标准导入路径的最小兼容 HTTP 注解声明。新增契约时，按用途和使用方选择目录，更新路径模式或新增目录，再运行校验器。同时维护拥有方接口页面与生成输出。

**检查目录：** 在仓库根目录运行以下命令：

```sh
# 先构建被忽略的 EOS payload 资源，再检查目录。
ei/.venv/bin/python scripts/generate_eos_contracts.py
ei/.venv/bin/python scripts/generate_eos_contracts.py --check
# 检查元数据、覆盖率与重复归类，输出用途和数量摘要。
python3 scripts/check_contract_catalog.py
# 解释文件用途及生成它的 Protobuf 源码。
python3 scripts/check_contract_catalog.py --explain schemas/actions/arm_movej.v1.json
# 按标签筛选归类；也可使用 --catalog。
python3 scripts/check_contract_catalog.py --list --domain perception --consumer ei
# 覆盖通过、未分类、重复分类和单文件解释。
python3 -m unittest tests/test_contract_catalog.py
```

目录随契约一起复制到已安装的 `share/isos/contract/`；目录中的路径仍相对于该契约根目录。单个 North HTTP 描述文件直接位于 `schemas/` 下；Protobuf 包名保持稳定；使用者需要根据扁平化后的导入路径重新生成绑定。

<a id="doc-contracts-unified-contract-validation"></a>

## 统一契约校验

`contract/schemas/node/` 是 Rust 和 Python 共用的 84 个内置载荷描述符与 schema 的来源。`schemas/northbound/` 校验全部 50 个公开 EI operator 模型。`client/isos.v0.1.6.ts` 定义 UI 共用类型；软件包来源及合并准备预览使用独立的 `client/packages.v0.1.4.ts` 契约和生成的 `schemas/isos/packages-models.v0.1.4.json` 投影；`schemas/isos/client-models.v0.1.6.json` 是生成的运行时投影。旧 `0.1.0` 客户端身份保持不可变；HTTP 信封模式仍为 `0.1.0`。IsOS 控制信封及 manager/setup 消息位于 `schemas/isos/`；`transport/aib1.json`、`schemas/transport/` 与共用 fixtures 定义 CPU bridge。

`manifest.lock.json` 固定目录覆盖、资源摘要与 schema 身份。相同身份的不同定义、未分类资源、未解析或远程引用，以及已固定身份的内容变更都会被拒绝。修改 schema 应使用新身份；这一保守检查不能证明语义向后兼容。

**更新生成输出：** 审核新增资源并为变更 schema 分配新身份后：

```sh
# 审核后更新锁文件，再生成传输常量；不要直接修改生成的 Rust/Python 常量。
python3 scripts/check_contract_catalog.py --write-lock
python3 scripts/generate_transport_contracts.py
# 检查客户端与北向模型漂移。
node scripts/generate_client_contracts.mjs --check
python3 scripts/ei/check_northbound_schemas.py
```

CPU bridge 会话版本 2 在 DATA 前要求双方完整 manifest 摘要相同；AIB1 帧头仍为版本 1。EI 与 EOS 必须配套升级：旧会话和摘要不符会被拒绝，不自动降级或重放。完整摘要匹配刻意保持保守，因此无关客户端 schema 的变化也要求配套构建。摘要协商发生在会话初始化，不对每个张量或图像帧重新哈希。EI 加载契约 JSON 时也验证编译时 manifest 指纹及资源摘要。

EI 上下文链的 `text_message@v0.1`、`part_status@v0.1`、`context_section@v0.1` 和 `semantic_action@v0.1` 也在 `schemas/node/` 中定义，复用现有 `ei` 描述符分组；字段与界限见[共享认知类型][doc:types.cognition.context-and-semantic-action-values]。这些文本与动作契约不隐式要求坐标系，也不绕过 EOS 准入。

私有实现记录仍保留在组件内。外部包 schema 保留在已验证的不可变包发布中，以包命名空间加入逻辑注册表。注册拒绝冲突的载荷身份；schema 一致不能替代图路由、dispatcher 准入或硬件权限。当前实现 CPU 内联 socket 与不可变 SHM；GPU/CUDA 句柄与同步仍属于路线图。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [文档地图][doc:docs]

**深入阅读：**

- [契约源码][doc:contracts.resources]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：docs_cn</summary>

浏览本目录的文档及下级目录。

- [仓库](../README_cn.md)
- 同级文档：
  - [文档地图](README_cn.md)
  - [API 阅读入口](api_cn.md)
  - [系统架构](architecture_cn.md)
  - [仓库变更记录](changelog_cn.md)
  - [贡献指南](contributing_cn.md)
  - [代码与文档规范](conventions.v2.0.2_cn.md)
  - [IsOS 统一发布](release_cn.md)
  - [运行时实现规格](specs_cn.md)
  - [IsOS 首次使用](start_cn.md)
  - [测试与基准结果](testing_cn.md)
- 下级目录：
  - [api/](api/)
  - [specs/](specs/)
  - [start/](start/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contract.node:en]: <../contract/node/README.md>
[doc:contract.proto:en]: <../contract/proto/README.md>
[doc:contracts.resources]: <../contract/README_cn.md>
[doc:contracts:en]: <../docs/contract.md>
[doc:docs]: <README_cn.md>
[doc:examples:en]: <../examples/README.md>
[doc:project]: <../README_cn.md>
[doc:sdk]: <api/node/authoring_cn.md>
[doc:types.cognition.context-and-semantic-action-values]: <api/type/cognition_cn.md#doc-types-cognition-context-and-semantic-action-values>
<!-- doc-links:end -->
