# 软件包发行清单

[English][doc:sdk.package.manifest:en] | [API][doc:interfaces] > 软件包发行清单

IsOS 使用 `release.json` 为主机选择归档、验证软件包文件，并在归属方准入前检查声明的要求。发行清单将归档和运行时贡献绑定到一个精确的软件包发行版。

使用 SDK 编写软件包时，编辑软件包检出目录根部的 `isos-package.toml`。该文件由 `isos pkg new` 创建。`isos pkg build` 读取此源码入口，构建归档后记录其大小和 SHA-256，并将 `release.json` 写到归档所在目录。可编辑字段见[软件包源码入口][doc:sdk.package.scaffolds]。

<a id="release"></a><a id="release--软件包发行契约"></a><a id="doc-sdk-package-package-release-contract"></a>

## 发行清单示例

本例使用的 MuJoCo 检出目录通过自身的 `build.sh` 构建，并调用 `tools/bundle.py` 写出相同格式的发行清单。 以下 JSON 摘自 MuJoCo `0.2.8` 构建生成的清单，用于说明载荷结构。节点和服务声明已节选，提交、文件摘要及归档大小为占位值。安装时使用生成的完整清单及对应归档。

```json
{
  "contract": "isos.package@v1",
  "schema_version": "0.2.4",
  "id": "island/mujoco-sim",
  "version": "0.2.8",
  "kind": "backend",
  "source_commit": "0000000000000000000000000000000000000000",
  "description": "MuJoCo robot hardware: native and isolated RoboCasa services",
  "license": "Apache-2.0",
  "source_url": "https://github.com/Island-Team/isos-mujoco-sim",
  "release_url": "https://github.com/Island-Team/isos-mujoco-sim/releases/tag/v0.2.8",
  "contracts": ["mujoco-v2", "isos.package-lineage.v1", "isos.package-uuid.1a3400de-5895-41a4-b9c7-bb7588820a33"],
  "compatibility": {
    "isos_min_inclusive": "0.2.2",
    "isos_max_exclusive": "0.3.0",
    "required_owner_capabilities": [{"owner": "isos", "capability": "package-service-v1"}, {"owner": "eos", "capability": "native-plugin-v2"}]
  },
  "node_contributions": {
    "node_types": [{"id": "eos.hardware.camera.device@v0.2"}],
    "libraries": [{"path": "lib/libmujoco-eos-node.so", "sha256": "0000000000000000000000000000000000000000000000000000000000000000"}],
    "runtime_services": [{"id": "native", "entrypoint": "bin/eos-mujoco-sim"}, {"id": "robocasa", "entrypoint": "bin/robocasa-worker"}]
  },
  "package_config": {
    "descriptor": "config/package-config.json",
    "descriptor_sha256": "0000000000000000000000000000000000000000000000000000000000000000",
    "template": "config/package.toml",
    "template_sha256": "0000000000000000000000000000000000000000000000000000000000000000"
  },
  "adapters": [{"family": "mujoco-v2", "library": "lib/libmujoco-eos-node.so", "sha256": "0000000000000000000000000000000000000000000000000000000000000000"}],
  "assets": [{"name": "mujoco-sim-v0.2.8-linux-x86_64.tar.gz", "os": "linux", "arch": "x86_64", "libc": "glibc>=2.39", "url": "https://github.com/Island-Team/isos-mujoco-sim/releases/download/v0.2.8/mujoco-sim-v0.2.8-linux-x86_64.tar.gz", "size_bytes": 1, "sha256": "0000000000000000000000000000000000000000000000000000000000000000"}]
}
```

## 字段说明

**发行身份**

- `contract` 为必填字符串，固定为 `isos.package@v1`。
- `schema_version` 为必填字符串，选择清单字段规则。当前读取范围见[版本兼容性][doc:versions.current-version-identities]。读取器接受发行模式 `0.2.0` 至 `0.2.4`。要替换模式为 `0.1.0` 的发行版，请用当前模式构建新归档和清单，再在图中选择新的精确发行版。
- `id` 为必填的稳定 `namespace/name` 软件包 ID。
- `version` 为必填的精确发行版本字符串。IsOS 通过 `{id,version}` 解析发行版。
- `kind` 为必填的有界目录分类字符串，仅供发现使用。
- `source_commit` 为必填的 40 位十六进制 Git 提交，记录构建来源。
- `description` 为可选的目录说明字符串。
- `license` 为可选的许可证字符串。
- `source_url` 为可选的源码 URL 字符串。
- `release_url` 为可选的发行页 URL 字符串。
- `contracts` 为可选的契约标识字符串数组，缺省为空。归属方仍执行准入检查。谱系标识的含义见下文。

**兼容性与贡献**

- `compatibility` 为可选对象。声明后，IsOS 拒绝超出范围的已安装构建。
- `compatibility.isos_min_inclusive` 为包含下界的 SemVer 字符串。
- `compatibility.isos_max_exclusive` 为排除上界的 SemVer 字符串。
- `compatibility.required_owner_capabilities[]` 为唯一的 `{owner,capability}` 对。 `owner` 为 `isos`、`ei` 或 `eos`，所选归属方必须在启动前声明相应的 `capability`。
- `compatibility.python_versions[]` 列出软件包支持的 CPython 次版本（`3.10` 至 `3.14`），不得重复。省略时保持旧版兼容规则。`compatibility.python_tested_versions[]` 指明由 SDK 导出实际验证的子集。
- `compatibility.system_profiles[]` 列出软件包支持的系统配置（`ubuntu-22.04` 至 `ubuntu-26.10`，或保留的 `macos` 占位项），不得重复。选定主机必须匹配已声明的配置。macOS 运行仍不可用。
- `node_contributions` 为 Apply 和 Run 所用的[贡献声明][doc:sdk.package.contributions]对象。IsOS 验证其结构与归属。
- `node_contributions.node_types[].id` 标识注册节点类型。选中的类型在 Apply、Run 或 Restart 前必须出现在已验证发行版的完整声明中。历史发行版仍可读取，Apply 要求实际的已验证类型声明。
- `node_contributions.libraries[].path` 是共享库的包内相对路径。
- `node_contributions.libraries[].sha256` 绑定该库的精确字节。
- `node_contributions.runtime_services[].id` 标识服务。完整服务声明指定允许的节点类型，类型登记由 `node_types` 完成。
- `node_contributions.runtime_services[].entrypoint` 给出服务可执行文件的包内相对路径。
- `package_config` 可选，用于绑定[软件包配置][doc:sdk.package.configuration]文件。
- `package_config.descriptor` 指向包内 JSON 表单描述符。
- `package_config.descriptor_sha256` 绑定描述符字节。
- `package_config.template` 指向包内 TOML 模板。
- `package_config.template_sha256` 绑定模板字节。
- `adapters[]` 为可选的适配器声明数组。所选归属方负责各适配器的准入。
- `adapters[].family` 标识适配器系列。
- `adapters[].library` 给出库的包内相对路径。
- `adapters[].sha256` 绑定库字节。

**归档资产**

- `assets` 为数组。归档安装需要匹配主机的资产。
- `assets[].name` 为可选的资产名称字符串。
- `assets[].os` 为必填的目标操作系统字符串。
- `assets[].arch` 为必填的目标架构字符串。
- `assets[].libc` 为可选的主机 libc 要求字符串。
- `assets[].url` 为必填的归档下载 URL 字符串。
- `assets[].size_bytes` 为必填的归档长度，单位为字节。
- `assets[].sha256` 为必填的归档 SHA-256。IsOS 下载后校验长度与摘要。

## 其他清单规则

含节点扩展类型的发行版必须使用清单 schema `0.2.2` 至 `0.2.4`，并在 `compatibility.required_owner_capabilities` 中为每个受影响类型核心要求 `node-extensions-v1`。schema `0.2.2` 要求严格节点扩展准入，旧管理器在忽略未知声明字段之前就会因不支持清单 schema 而拒绝。能力检查进一步阻止新配置契约交付给不支持的归属方，见[节点扩展][doc:sdk.node.versioned-node-extensions]。旧部署保留原精确 pin。

**依赖。** 模式 `0.2.3` 最多接受 256 个精确的 `{id,version}` 锁定。模式 `0.2.4` 要求所有依赖均使用 `{id,version,uuid}`，其中版本为精确的 SemVer，UUID 为小写规范 UUIDv4。父发行版在 `contracts` 中声明自身 UUID，并包含由摘要绑定的谱系文件。IsOS 拒绝重复的依赖 ID 或 UUID、自依赖、循环及版本冲突。对于带 UUID 的依赖，IsOS 复用谱系匹配的已验证本地发行版，或从选定的软件包中心签名索引解析。缺失的 UUID 锁定不会触发源码构建，也不会从旧目录下载。依赖数组缺省为空。通过签名 Center 安装到 UUID 存储时，历史 ID 须由所选第 2 版 Center 提供与声明的 UUID 和版本相符的签名名称绑定及发行版绑定。管理器在父包的安装回执中记录规范目标，发行清单保留原始依赖声明。

**完整图。** 模式 `0.2.3` 与 `0.2.4` 支持可选的 `graphs` 数组，缺省为空。`graphs[]` 最多 64 项，包含唯一且符合部署名规则的 `id`、`description`（最多 1024 个 UTF-8 字节）、包内相对 `path` 和 64 位十六进制 `sha256`。路径必须指向包内普通文件，不含符号链接、空分量、`.` 或 `..`。导入验证摘要、受支持图格式和软件包引用，图最大 1 MiB。完整图作为草稿贡献，与复用节点集分开；导入保留原字节，不覆盖现有池名称，也不授予 Apply/Run 权限。

**生成的软件包目录。** 引导式构建在载荷中写入 `generated/catalog.json`。`release.json` 中的归档摘要绑定该索引。归档省略索引时使用清单内的发行贡献。索引存在时须为最大 64 KiB 的 JSON 对象，并要求清单内包含 `node_contributions`。引导式构建写入 `contract: "isos.package-catalog@v3"`、必需的 `node_types`、`types`、`type_usage` 和 `foundation_catalog` 引用，以及缺省为空的可选 `proto_sources` 数组。使用旧版生成目录的软件包须重新审阅软件包锁，构建新的精确发行版本，并将保存图的锁定项更新到该版本。基础目录引用指向 `generated/foundation-catalog.json`，以 ProtoJSON 表示共享类型头及节点端口配置。验证时根据已注册的数据类型和节点声明重新计算。使用已审阅的普通 Protobuf 锁时，索引还包含 `plain_catalog`，列出 `generated/proto/` 中由摘要绑定的 JSON 文件。其索引引用审阅后的锁、类型头、模式和描述符。验证时对照发行贡献检查导出的模式、描述符和锁定的公开端口配置。使用索引指向 `generated/type-usage.json`，这是一个最大 4 MiB 的对象，以软件包已声明图端口所用的精确数据类型 ID 为键。每条记录包含节点类型、端口名及输入或输出方向。验证时根据节点目录重新计算该索引。独立数据类型导出保留在 `types.json` 中。额外字段和显式 null 均无效。每个文件引用包含包内相对路径 `path` 和 64 位小写十六进制摘要 `sha256`。节点引用指向子目录中的 `node-types.json`，归档根目录的同名文件由管理器维护。类型引用指向 `types.json`。两个文件均为最大 4 MiB 的 JSON 数组。IsOS 校验其精确字节，并核对条目及顺序分别与 `node_contributions.node_types` 和 `node_contributions.data_types` 一致。

目录可保留最多 128 个被引用的 UTF-8 `.proto` 文件，每个最大 1 MiB。引用路径不得重复，长度最多 240 字节，仅可使用 ASCII 字母、数字、点、下划线、连字符和路径分隔符。路径必须解析到载荷内的普通文件，拒绝符号链接、空分量、`.` 和 `..`。安装时通过摘要校验保留的源码字节，并在回执中记录选定归档及载荷摘要。节点和数据类型声明仍需经过现有的归属方准入校验。

**可选谱系声明。** 发行版可以在 `contracts` 中声明 `isos.package-lineage.v1`，并在每个资产的根目录包含 `package-lineage.json`。该 JSON 对象仅包含 `contract`（同一身份）、`id`、精确版本字符串 `version`（两者与发行版匹配）及 `uuid`（跨发行版保留的小写规范 UUIDv4）。清单通过所选归档的 SHA-256 绑定该文件。本地链接则由验证回执中的载荷指纹绑定。IsOS 验证文件并在已安装清单中提供 `package_uuid`。刷新已记录 UUID 的源码槽位时要求该 UUID 一致。保存图仍使用精确的 `{id,version}` 锁定。模式 `0.2.4` 还会校验各依赖的 UUID。发布者授权与目录信任独立于此声明。没有声明的现有发行版保留原有行为，旧版读取器仍可使用相同的发行清单信封。

新生成的模板还会在 `contracts` 中声明 `isos.package-uuid.<uuid>`。IsOS 将其与绑定摘要的谱系文件比对。支持登记的 Package Center 可在发布前将声明的 UUID 与发布者绑定比对。只声明原有谱系令牌的已安装归档仍可读取。验证发行闭包的绑定见[图谱系绑定][doc:sdk.node.requirements]。

**旧发行版回执。** 接纳经过审查的旧清单时，安装 schema 4 UUID 回执并保留原发行版字节。回执新增 `historical_attestation_sha256`，记录由管理器保存的 `historical-attestation.json` 文件摘要。该辅助文件保存精确签名的审查证明及 Center 公钥。离线核对证明签名和精确引用时，比对已存 UUID 授权、回执及清单。若旧载荷内含 UUID 声明，必须与经审查的 UUID 一致。接纳保留原发行版模式、归档内容和具名回执。审查获取流程见[软件包操作][doc:packages]。

**Center 授权连续性。** `isos.package-origin-transfer@v1` 签名载荷除 `contract` 外，还包含 `uuid`、正整数 `sequence`、`previous_sha256`、`from`、`to` 和 `releases`。每个授权对象包含来源 ID 与 `key_id`，后者是原始 Ed25519 公钥的小写 SHA-256 摘要。发行版映射将每个已发布的精确版本关联到经验证的规范清单 SHA-256。保留所有此前承诺的发行版及其原摘要，并包含交出授权的 Center 所发布的全部发行版。IsOS 对兼容的签名索引清单返回 `receipt_manifest_sha256`，已安装回执中对应字段为 `release_sha256`。首次序号为 1，前序为空。后续载荷使用上一次已接受证明的摘要及下一个序号。

移交经审查的旧发行版时使用 `isos.package-origin-transfer@v2`，保留原有字段并增加必需的 `historical_reviews` 映射。键为已出现在 `releases` 中的精确版本。值是紧凑且按键排序的 JSON 的小写 SHA-256，JSON 仅包含获批绑定中的 `id`、`version`、`uuid`、`manifest_sha256`、`review_id` 和 `evidence_sha256`。原清单由其摘要覆盖。后续交接均须保留已接受的映射。第 1 版读取器拒绝第 2 版，不含审查承诺的交接仍可使用第 1 版。

使用两把密钥对确切的 UTF-8 载荷字节签名。JSON 封装中的 `payload`、`from_signature` 和 `to_signature` 使用带填充的标准 base64，`from_public_key` 和 `to_public_key` 使用小写十六进制。IsOS 报告的证明摘要按 `payload`、`from_public_key`、`to_public_key`、`from_signature`、`to_signature` 字段顺序对紧凑封装求哈希。证明不能把授权交回已退役的来源与密钥组合。IsOS 以 UUID 存储原有的信任根验证链，并将链保留在授权记录中。已交接的存储需要支持授权记录模式 2 的读取器。批准与精确图绑定恢复见软件包操作。

移动检出目录或通过克隆向上游包贡献时，请保留 UUID。独立派生的软件包使用独立的软件包 ID 和 UUID。IsOS 在私有检出绑定中记录已验证的 UUID。移动已登记检出目录的操作见软件包操作。

**磁盘上界。** 每个资产可声明无符号字节上界 `unpacked_size_bytes`，解包时强制执行。省略表示未知，不表示零。安装预览汇总下载量和可用空间；任何选中归档缺少上界时，安装及峰值空间上界均未知。源码构建空间未知。先解析依赖并展示完整下载/磁盘预览，再请求批准；批准摘要绑定所选计划。

模式 `0.2.1` 新增 `node_contributions.runtime_services[]` 和 `package_config`。每项服务声明 ID、包内相对入口、有界参数（展开 `${socket}` 和已声明的资源占位符）、配置服务类型和贡献节点类型 ID。`package_config` 使用 SHA-256 摘要绑定包内相对 JSON 描述符与 TOML 模板。描述符契约为 `isos.package-config@v1`，模式为 `0.1.0`；其 `package`、`host` 和 `services.<instance>` 节包含类型化字段与中英文标签和说明。本地 TOML 按部署和精确包版本存储在已验证归档之外。配置未变化时不会生成新修订；编辑被拒绝时保留已保存的修订。HTTP `packages/config` 端点返回描述符、TOML、解析值和修订号；带修订号的 `PUT` 保存，`packages/config/validate` 只校验而不保存。

发行包可在有界的所有者扩展中包含不透明元数据。IsOS 不把这些元数据解释为场景、设备、运行库或适配器权限。所属核心在宣布就绪前验证其语义。[进程契约][doc:sdk.package.generic-process-contribution]定义通用贡献字段。

软件包 ID 是稳定的 `namespace/name`，版本是精确锁定。新版本拥有独立的收据和载荷，因此安装新版本不会替换旧锁定或改写已保存图。软件包类别与发布者名称不选择运行时解析器。贡献节点类型的核心前缀须与声明的所有者一致；托管进程位于自身核心的 `process` 层。历史收据仍可读取，但跨所有者的进程位置会在准入时被拒绝。

<!-- doc-links:start -->
[doc:interfaces]: <../../api_cn.md>
[doc:packages]: <../../start/packages_cn.md>
[doc:sdk.node.requirements]: <../node/saved-instances_cn.md#doc-sdk-node-requirements>
[doc:sdk.node.versioned-node-extensions]: <../node/declaration_cn.md#doc-sdk-node-versioned-node-extensions>
[doc:sdk.package.configuration]: <configuration_cn.md>
[doc:sdk.package.contributions]: <contributions_cn.md>
[doc:sdk.package.generic-process-contribution]: <contributions_cn.md#doc-sdk-package-generic-process-contribution>
[doc:sdk.package.manifest:en]: <../../../docs/api/package/manifest.md>
[doc:sdk.package.scaffolds]: <scaffolds_cn.md>
[doc:versions.current-version-identities]: <../../../README_cn.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
