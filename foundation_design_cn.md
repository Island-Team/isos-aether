# 基础库与统一注册表设计

[English][doc:foundation.design:en] | [系统架构][doc:system.overview]

**目标设计。** IsOS 使用一套软件包流程、一个版本化类型注册表及适用于三条进程内路径和一条进程外路径的统一节点配置档。仓库的 `contract/` 保留本仓库拥有的手写 Protobuf 源文件和静态节点配置档。外部软件包携带自己的 Protobuf 源文件。构建将生成的目录、模式和绑定写入 `data/`。CLI 从 SDK 源码导出节点声明，源码构建和已安装产品通过同一个验证存储注册软件包。迁移期间，[节点注册表][doc:sdk.node.registry-and-inspection]与[软件包源码入口][doc:sdk.package.scaffolds]仍是已实现的契约。

## 实现状态

**当前可用。** 三个归属方使用同一保存图和经过验证的精确软件包引用。IsOS 和 EOS 直接使用 Rust 节点 SDK。EI 使用 Python SDK，并通过版本化绑定将数据类型声明交给同一个 Rust 校验器。IsOS 承载内置 UI 事件，EI↔EOS 图投递使用归属方帧协议桥接。引导式构建默认使用版本 1 的 `isos-package.toml`，可编译软件包自有 Protobuf，并写入包含摘要的发行目录。既有检出仍可使用 JSON v3 读取器。`isos config migrate` 复制旧配置目录后，将配置选择切换到数据根目录。参阅[执行路径指南][doc:develop.node-execution]、[节点注册表][doc:sdk.node.registry-and-inspection]及[软件包编写指南][doc:sdk.package.scaffolds]。

**待完成。** 软件包 Protobuf 编译支持本地文件和官方契约，尚待支持从已验证的精确依赖导入 Protobuf。数据类型校验已共享；归属方无关的节点元数据校验、静态配置档布局及生成产物布局仍待完成。完整的源码与安装宿主矩阵仍需覆盖 EI 原生库、可执行阶段和其他发行平台。

**Linux x86_64 验收。** 源码与安装构建使用同一 TOML 和 Protobuf 夹具生成相同的目录引用与贡献，两份归档均通过 `pkg verify`。Mock UI 图在两个构建中都确认 Stop。隐藏检出目录且只启用回环网络后，安装包也通过了外部 EI Python 软件包生命周期验证。已安装的 Rust SDK 在初始 Cargo 主目录为空的情况下通过了离线编写验证。

## 执行方式

执行路径描述一次调用的边界。节点到设备或服务的调用链可以组合多条路径。

| 路径 | 调用边界 | 可用性及生命周期 |
| --- | --- | --- |
| Rust SDK 直接调用 | IsOS 或 EOS 调用编入所属方的类型化节点。生成的原生注册表将声明解析为构造函数。 | 源码与安装版均提供内置节点。所属方创建节点、调用回调并确认 Stop。 |
| Python SDK 直接调用 | EI 通过 EI SDK 在所属方进程内调用类型化 Python 回调。 | 两种产品模式均提供内置节点。EI 管理队列、回调生命周期、取消与 Stop。 |
| 进程内 C ABI 插件 | 支持该接口的所属方加载精确验证的库，调用带版本的 C 函数表。Rust 与 C++ 均可导出该表。 | 所属方公布 ABI 支持时准入已验证外部软件包。所属方校验 ABI，管理不透明句柄、缓冲区生命周期及 Stop。 |
| 进程外客户端与服务 | 客户端通过已准入的 IPC 或网络协议调用独立进程。 | 所属方监督直属工作进程。独立部署的服务自行管理生命周期，客户端管理截止时间与取消。 |

原生注册表由构建生成，用于发现 SDK 声明。它不新增模块加载能力或执行路径。仓库贡献者可添加直接调用的内置节点并构建产品。预构建产品通过所属方公布的外部接口接纳节点。IsOS 和 EOS 直接使用 Rust `island-foundation` 库提供的通用工作进程原语。EOS 原生硬件适配器调用服务时，Dispatcher 准入和设备 Stop 证明仍由 EOS 负责。[开发指南][doc:develop.node-execution]

## 共享配置档与 IsOS UI 事件

一个保存图配置档通过活动注册表选择每个节点的精确类型 ID、启用状态、设置、端口及连接。注册声明拥有实现引用及类型化接口。展示元数据让客户端选择受支持的渲染组件。各所属方投影保留相同节点身份及生效设置。各实现负责在自身边界校验模式及准入。

IsOS Rust 服务器拥有 UI 节点实例。浏览器使用受支持的组件渲染界面，向选定节点提交类型化事件。按钮点击或输入块提交形成发往服务器的请求。服务器在调用节点前校验节点身份、运行与修订、事件可用性及载荷类型。输出须通过 IsOS 既有的路由及投递检查。渲染元数据不授予浏览器路由、执行器或软件包加载权限。本次切换停用 IsOS 外部 UI 工作进程接口。

源码版和安装版构建同一注册表与界面组件。安装包携带源码构建所准备的已审阅生成清单。两种模式的 Check、Apply 与 Run 解析相同配置档并校验相同接口。验收使用源码不可见时的已安装产物。运行时依赖检出目录的路径仅作为开发流程，或从产品接口中省略。

## 共享基础库与统一类型注册表

**共享机制。** 使用一套 `island-foundation` 提供时钟、身份、诊断、有界 I/O、帧和内存等通用原语。Rust `island-node-sdk` 共享声明编译和注册验证。IsOS 和 EOS 直接调用 Rust SDK。计划中的 Python 绑定将使 EI 在导出、发现及 Apply 时调用同一套与归属方无关的注册验证器。EI 现有 SDK 保留 Python 回调、队列及取消，并通过基础库绑定复用通用运行时原语。

**手写类型。** 类型声明引用 Protobuf 导入根下的文件相对路径及消息全名，并指定稳定的注册 ID 与版本、编解码器、字节上限及验证约束。投影能保留语义时，在 Protobuf 选项中编写可移植约束，包括必需键、显式 null、有限选项及集合边界。投影无法保留的字段语义需要在迁移前解决。目录用于查找定义，类型含义由声明的 ID 和模式决定。

**注册条目。** Build 解析 Protobuf 导入，并输出确定且版本化的描述符清单。条目包含规范类型身份、消息选择器、生成的描述符及源码摘要。集合使用精确引用，同一定义的重复引用共享一个条目。同一身份对应不同的模式、编解码器或字节界限时拒绝注册。安装来源单独记录。软件包节点通过已注册类型身份声明类型化端口。

生成的类型目录可按下列形式投影软件包类型。软件包验证器将目录与其引用的 Protobuf 字节一同绑定到发行摘要。

```json
{
  "schema_version": 1,
  "types": [{"id": "vendor.counter.sample@v0.1", "proto": {"path": "counter.proto", "message": "vendor.counter.Sample"}, "codec": "json_v1", "max_payload_bytes": 4096}]
}
```

**范围与准入。** 管理器将规范清单和精确选择的软件包合成为只读目录。各归属方在目录中解析其支持的实现、端口和路由。类型一致提供载荷兼容性，归属方准入决定投递、资源使用、实例化及执行器权限。Rust 和 EI 绑定应复用同一组描述符与冲突夹具。[数据类型契约][doc:sdk.node.unified-datatype-registration]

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

**当前默认路径。** 源码启动使用检出目录的 `config/` 和 `data/isos/`。安装后启动使用 `$XDG_CONFIG_HOME/isos` 存放可编辑配置，使用 `$XDG_DATA_HOME/island/isos` 存放数据。下表描述目标布局。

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

**计划中的 CLI。** `isos new` 可作为现有 `isos pkg new` 流程的简短入口。为所选接口创建完整的默认模板，其中包括包身份、源码目标、Protobuf 示例类型、SDK 节点、可编辑配置以及验收探针。EI 阶段及 EOS 软件模板采用相同布局，并选用所属归属方的构建输入。新模板使用随附默认值即可通过常规 CLI 构建和注册。

| 文件 | 用途 |
| --- | --- |
| `isos-package.toml` | 软件包元数据、源码根及 SDK 目标的默认可编辑编写入口。 |
| `config/package.toml` | 软件包及部署设置的默认可编辑入口，带默认值及单位注释。 |
| `config/package.example.jsonc` | 手写的自定义指南，说明重要字段、默认值与修改时机。 |
| `release.json`、`node-types.json`、`types.json` | 构建输出及已验证软件包中的机器生成严格 JSON。 |

源码与部署的可编辑配置使用 TOML。只有显式覆盖值进入编写及配置解析流程。默认值由所属声明维护，脚手架注释与 JSONC 指南显示同样的值。JSONC 指南说明自定义方式，生成的 JSON 向读取方报告软件包及其声明。默认 TOML 源码格式作为版本化变更引入。当前入口与替代入口各有编写契约，替代入口通过验收后移除已停用读取器。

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

1. **先统一注册验证。** 通过版本化 SDK 绑定向 EI 提供与归属方无关的 Rust 验证器。用 Rust 直接调用和 Python 调用运行同一组描述符、身份、冲突及非法输入夹具，分别在源码与已安装构建中验证导出、发现和 Apply。
2. **增加软件包构建与发行契约。** 定义版本化 TOML 编写入口，以及发行清单中的生成目录引用。构建使用本地 Protobuf 和精确依赖导入的 EI 与 EOS 软件包，验证确定性导出、源码与归档摘要、冲突拒绝和现有精确发行版核验。替代流程通过验收后再退役现有引导式读取器。
3. **生成方和读取方就绪后迁移布局。** 盘点手写模式、生成投影、活跃 Protobuf 导入及历史锁定项。生成方与使用方都切换后再迁移产物。保留已发布身份，并在替代来源可重现其语义前保留手写输入。独立迁移默认配置根目录，并验证显式覆盖。
4. **验收受支持的接口矩阵。** 在源码构建和隐藏源码目录的对应安装包中重放同一已验证软件包及图。记录产品、归档、图及 Run 身份、类型化输出、拒绝结果和已确认的 Stop。补齐 EI 原生库与直接可执行阶段的覆盖，并在支持的发行平台运行矩阵。在吞吐量敏感路径上测量端到端成本。

<!-- doc-links:start -->
[doc:contracts]: <docs_cn/api/type/descriptors_cn.md#doc-contract-sources>
[doc:develop.node-execution]: <docs_cn/develop/node-execution_cn.md>
[doc:foundation.design:en]: <foundation_design.md>
[doc:sdk.node.registry-and-inspection]: <docs_cn/api/node/registry-and-inspection_cn.md>
[doc:sdk.node.unified-datatype-registration]: <docs_cn/api/type/descriptors_cn.md#doc-sdk-node-unified-datatype-registration>
[doc:sdk.package.scaffolds]: <docs_cn/api/package/scaffolds_cn.md>
[doc:system.overview]: <docs_cn/architecture_cn.md>
<!-- doc-links:end -->
