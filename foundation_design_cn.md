# 基础库与统一注册表设计

[English][doc:foundation.design:en] | [系统架构][doc:system.overview]

**目标设计。** IsOS 使用一套软件包流程、一个版本化类型注册表和三种执行方式。仓库的 `contract/` 保留本仓库拥有的手写 Protobuf 源文件和静态节点配置档。外部软件包携带自己的 Protobuf 源文件。构建将生成的目录、模式和绑定写入 `data/`。CLI 从 SDK 源码导出节点声明，源码构建和已安装产品通过同一个验证存储注册软件包。迁移期间，[节点注册表][doc:sdk.node.registry-and-inspection]与[软件包源码入口][doc:sdk.package.scaffolds]仍是已实现的契约。

## 执行方式

三种方式描述每次调用经过的边界。一个节点通向设备或服务的调用链可以组合多种方式。

| 方式 | 调用边界 | 生命周期 |
| --- | --- | --- |
| 进程内直接调用 SDK | 宿主使用本语言调用类型化方法。IsOS 和 EOS 使用 Rust SDK，EI 的 Python 回调、调度、队列和取消由 Python SDK 处理。 | 归属方构造实例并负责回调生命周期和 Stop。 |
| 进程内 C ABI 插件 | 宿主加载已验证的库并调用其版本化 C 函数表。C 是受支持的插件 ABI。Rust 和 C++ 可导出该表，EI 可通过 Python 绑定调用其支持的函数表。 | 归属方验证 ABI，并管理不透明句柄、借用缓冲区及 Stop。库以宿主进程的内存权限运行。 |
| 进程外客户端与服务 | 客户端通过已声明的协议调用独立进程，例如 Unix 套接字上的帧消息、HTTP 或 gRPC。 | 受管 worker 由其直属归属方监督。独立部署的服务有自己的生命周期，客户端负责连接期限和取消。 |

EOS 可以通过 C ABI 调用硬件适配器，再由适配器经 IPC 调用独立设备服务。两次调用中的 Dispatcher 准入及设备 Stop 证明仍归 EOS。条件允许时使用较粗粒度的 C ABI 调用。高频媒体应验证有界二进制缓冲区或池资源交接，并将复制、序列化及调度计入总成本。[原生 ABI][doc:sdk.native]

## 共享基础库与统一类型注册表

**共享机制。** 使用一套 `isos-foundation` 提供时钟、身份、诊断、有界 I/O、帧和内存等通用原语。Rust `node-sdk` 共享声明编译和注册验证。IsOS 和 EOS 直接调用 Rust SDK。EI 在导出、发现及 Apply 时通过轻量 Python 绑定执行与归属方无关的注册检查。EI 现有 SDK 保留 Python 回调、队列及取消，并通过基础库绑定复用通用运行时原语。

**手写类型。** 类型声明引用 Protobuf 导入根下的文件相对路径及消息全名，并指定稳定的注册 ID 与版本、编解码器、字节上限及验证约束。投影能保留语义时，在 Protobuf 选项中编写可移植约束，包括必需键、显式 null、有限选项及集合边界。投影无法保留的字段语义需要在迁移前解决。目录用于查找定义，类型含义由声明的 ID 和模式决定。

**注册条目。** Build 解析 Protobuf 导入，并输出确定且版本化的描述符清单。条目包含规范类型身份、消息选择器、生成的描述符及源码摘要。集合使用精确引用，同一定义的重复引用共享一个条目。同一身份对应不同的模式、编解码器或字节界限时拒绝注册。安装来源单独记录。软件包节点通过已注册类型身份声明类型化端口。

生成的类型目录可按下列形式投影软件包类型。软件包验证器将目录与其引用的 Protobuf 字节一同绑定到发行摘要。

```json
{
  "schema_version": 1,
  "types": [{"id": "vendor.counter.sample@v0.1", "proto": {"path": "counter.proto", "message": "vendor.counter.Sample"}, "codec": "json_v1", "max_payload_bytes": 4096}]
}
```

**范围与准入。** 管理器将规范清单和精确选择的软件包合成为只读目录。各归属方在目录中解析其支持的实现、端口和路由。类型一致提供载荷兼容性，归属方准入决定投递、资源使用、实例化及执行器权限。Rust 和 EI 绑定应复用同一组描述符与冲突夹具，并验证仍受支持的旧版读取器。[数据类型契约][doc:sdk.node.unified-datatype-registration]

## 静态契约与生成目录

仓库的 `contract/` 存放构建和初始化阶段共用的输入。保留本仓库拥有的 Protobuf 声明和手写节点配置档。声明可按核心、层和组组织，方便查找。

```text
contract/
├── profiles/                # 手写静态节点配置档
├── shared/                  # 跨核心共享 Protobuf
├── isos/
├── ei/
│   ├── shared/              # EI 各层共享类型
│   └── bridge/
│       ├── shared/          # Bridge 各组共享类型
│       └── input/           # 组内类型
└── eos/
    └── hardware/
        └── camera/          # 组内类型
```

共享定义放在使用它的核心、层或组目录的同一级。组通常是叶子。准入依据已声明的归属与版本化接口，独立于目录结构。

**节点配置档。** 将本仓库拥有的手写节点配置档定义存放在 `contract/profiles/`，用于初始化与验证。Build 根据静态输入和归属方 SDK 声明生成配置档模式及目录条目。保存的部署、实例覆盖值和 Apply 生成的归属方配置档存放在所选数据根目录。

**软件包自有 Protobuf。** 外部软件包将手写 Protobuf 放在其声明的 `proto_root` 下，默认为包内的 `proto/`。导入从仓库静态契约、精确验证的软件包及其依赖中解析。从仓库契约树移出外部 Protobuf，第三方导入由归属构建流程提供固定版本。

**生成产物。** Build 将节点和类型目录、描述符集、JSON Schema、生成代码及指纹写到忽略的 `data/generated/contracts/<input-digest>/`。软件包构建将生成的节点、类型目录及归档写到 `data/generated/packages/` 或明确选择的输出目录。源码运行器读取预备好的产物。发行组装将已验证产物及来源与摘要放在稳定的安装路径。Check、Apply 和 Run 直接读取这些产物。CI 从全新检出重新生成，并比较契约身份和输出摘要。手写 ABI 头文件放在所属 SDK，测试夹具放在 `tests/`，所需的源码清单与兼容性锁由所属构建或发布流程在 `contract/` 之外维护。

**模式迁移。** 生成方和使用方切换到生成产物或已验证兼容性产物后，移除全部已跟踪 JSON Schema 文件。删除手写模式前，需要有可重现其公开语义的替代来源。现有发行版或回执仍依赖的已发布模式或描述符，其固定身份和原始表示须继续可用。通过原始的已验证产物核验旧版。定义变更时使用新身份。

**契约清理。** 保留本仓库拥有、仍被受支持的原生节点、初始化读取器或活跃线接口使用的静态配置档与 Protobuf，并保留其递归导入。软件包自有模式移到相应软件包，生成目录移到 `data/`。核查使用方并在已验证兼容性产物中保留所需的已发布身份后，移除未使用的静态定义。[当前契约源码地图][doc:contracts]

## 开发与发行版数据根目录

默认数据根目录由产品运行模式决定。开发启动器或选定的源码检出目录用于定位仓库根目录，从其他工作目录启动时仍使用同一份配置。

| 模式 | 默认数据根目录 | 可编辑配置 | 已验证软件包及生成的运行状态 |
| --- | --- | --- | --- |
| 仓库开发 | `<repo>/data/isos/` | `<repo>/data/isos/config/` | `<repo>/data/isos/state/` |
| 已安装发行版 | `~/.local/share/island/isos/` | `~/.local/share/island/isos/config/` | `~/.local/share/island/isos/state/` |

两种模式均在可编辑配置根目录保存操作员图及部署设置。软件包槽位使用 `state/packages/`，Apply 生成的归属方配置档使用 `state/generated/`。Build 在 `<repo>/data/generated/` 生成目录。已安装发行版在 `~/.local/isos/` 下随发行包提供已验证的目录副本，可变状态保存在发行版数据根目录。随附默认值补齐省略的设置，便携部署与隔离运行仍可显式指定 home、配置或软件包存储路径。

## 外部软件包发现

**生成的 JSON 入口。** 扩展发行元数据以记录生成的节点目录、数据类型目录及 Protobuf 根目录。在现有 `release.json` 内设置一个版本化索引。示例展示计划中的字段及默认归档相对路径。

```json
{
  "catalog": {
    "node_catalog": "node-types.json",
    "type_catalog": "types.json",
    "proto_root": "proto"
  }
}
```

这些路径字段省略或留空时，使用示例中的默认值。软件包可以只贡献类型或只贡献节点。软件包实际提供的目录必须符合贡献声明并绑定到已验证的归档，路径必须位于该归档内。每个外部类型引用 `proto_root` 下的文件及精确消息符号，准入时验证生成描述符及摘要。节点条目引用已声明类型、执行归属方和支持的接口。已安装程序从已验证目录发现节点。

**源码导出。** CLI 解析软件包指定的源码根，默认为 `src/`。由所属 SDK 负责发现，并从已编译或显式加载、经 SDK 注册的模块导出声明。应包含所选构建目标及其本地库模块涉及的声明。依赖包的声明仍由依赖包自己的清单管理。Rust 使用 SDK 编译器及导出入口。Python 在授权构建时使用准备好的 EI 导出器，导入作者模块时可能执行模块顶层代码。CLI 将导出的类型与 Protobuf 选择器关联，通过共享注册表验证身份和冲突，再输出确定性的 `node-types.json` 和 `types.json`。已安装归属方读取已验证导出，并仅启动所选实现。

## 软件包脚手架与可编辑配置

**计划中的 CLI。** `isos new` 可作为现有 `isos pkg new` 流程的简短入口。为所选接口创建完整的默认模板，其中包括包身份、源码目标、Protobuf 示例类型、SDK 节点、可编辑配置以及验收探针。默认仍使用 IsOS UI worker。EI 阶段及 EOS 软件模板采用相同布局，并选用所属归属方的构建输入。新模板使用随附默认值即可通过常规 CLI 构建和注册。

| 文件 | 用途 |
| --- | --- |
| `isos-package.toml` | 软件包元数据、源码根及 SDK 目标的默认可编辑编写入口。 |
| `config/package.toml` | 软件包及部署设置的默认可编辑入口，带默认值及单位注释。 |
| `config/package.example.jsonc` | 手写的自定义指南，说明重要字段、默认值与修改时机。 |
| `release.json`、`node-types.json`、`types.json` | 构建输出及已验证软件包中的机器生成严格 JSON。 |

源码与部署的可编辑配置使用 TOML。只有显式覆盖值进入编写及配置解析流程。默认值由所属声明维护，脚手架注释与 JSONC 指南显示同样的值。JSONC 指南说明自定义方式，生成的 JSON 向读取方报告软件包及其声明。默认 TOML 源码格式作为版本化变更引入，现有 JSON 及旧版 TOML 源码入口仍按已有规则读取。

以计数器为例，TOML 模板可以注明生效的默认值，JSONC 指南可以展示对应的自定义写法。下列示例说明计划中的模板约定。

```toml
# 每次准入输入增加的值。默认值：1。
# step = 1
```

```jsonc
{
  // 默认值：1。按两个一组计数时使用 2。
  "step": 2
}
```

## 迁移与验收

1. 盘点原生节点、初始化配置档、活跃线契约、依赖及历史锁定，区分仓库静态源码、软件包自有声明与已跟踪模式所需的兼容性替代品。
2. 将需保留的静态 Protobuf 与节点配置档归入 `contract/`。在 `data/` 下构建目录及其他派生产物，验证生成确定性和历史身份。
3. 将开发配置迁移到仓库数据根目录，将发行版配置迁移到用户本地数据根目录，并保留显式覆盖。在两种产品模式下验证共享 CLI 导出、TOML 脚手架、默认路径、冲突拒绝和精确的软件包查询。
4. 受影响读取方迁移后，移除已跟踪模式和未使用的 Protobuf 文件。在源码检出和隐藏源码目录的已安装产品中验收精确软件包，检查类型化输入与输出、失败和 Stop，并对要求吞吐量的路径测量端到端成本。

<!-- doc-links:start -->
[doc:contracts]: <docs_cn/api/type/descriptors_cn.md#doc-contract-sources>
[doc:foundation.design:en]: <foundation_design.md>
[doc:sdk.native]: <docs_cn/api/node/native_cn.md>
[doc:sdk.node.registry-and-inspection]: <docs_cn/api/node/registry-and-inspection_cn.md>
[doc:sdk.node.unified-datatype-registration]: <docs_cn/api/type/descriptors_cn.md#doc-sdk-node-unified-datatype-registration>
[doc:sdk.package.scaffolds]: <docs_cn/api/package/scaffolds_cn.md>
[doc:system.overview]: <docs_cn/architecture_cn.md>
<!-- doc-links:end -->
