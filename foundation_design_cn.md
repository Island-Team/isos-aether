# 基础库与统一注册表设计

[English][doc:foundation.design:en] | [系统架构][doc:system.overview]

**目标设计。** 作者在所属 SDK 中声明一次端口，为新增共享载荷编写普通 Protobuf。模式生成器服务于节点和共享配置档契约。所属方内部代码直接使用实现类型。IsOS 将仓库和软件包源码暂存到同一个可配置的契约根目录，再生成类型头、节点端口配置档、模式和使用索引。当前可用接口见 [API][doc:interfaces] 与[执行路径指南][doc:develop.node-execution]。

## 模式与类型边界

软件包或节点作者需要用来构建、连线或配置自定义图节点的契约进入 Protobuf 池，包括面向图的端口数据类型、参与图组合的节点声明及对图作者公开的模块配置档。同一核心内两个节点之间的端口，也和跨核心端口一样需要精确载荷身份。

| 契约 | 来源与用法 |
| --- | --- |
| 节点间交换的载荷 | 手写 Protobuf 消息定义共享值。生成器产出类型头、模式和类型化 SDK 句柄。 |
| 节点接口 | 所属 SDK 一次性声明端口、设置和依赖。IsOS 将共享声明投影为内部目录 Protobuf，并生成发现、检查和准入使用的模式。 |
| 共享模块配置档 | 由 IsOS 维护的 Protobuf 定义描述软件包或图作者配置共享模块所用的配置档。生成器产出保存或组装配置值时使用的模式。 |
| 所属方内部数据 | 模块直接导入或链接其所属的 Rust、Python 或 TypeScript 类型，由所属代码负责校验和默认值。此类类型留在共享模式目录和软件包锁之外。 |

IsOS、EI 和 EOS 使用相同规则。例如，EI 节点可以直接把 Python 内部张量或规划中间记录交给辅助模块。其公开输出端口使用已注册的共享载荷。私有模块配置档和软件包内部辅助模块同样直接使用实现类型。软件包仅为调用库而导入的类型仍属于语言层面的依赖。作者将该类型公开为图端口时，提供或复用相应的已注册载荷契约。

各核心也拥有自己的服务器 API。IsOS Web 客户端和 TUI 从 `contract/isos/client/` 直接导入共用的 TypeScript API 类型。通过 HTTP 或 IPC 交换消息时，由所属方的类型化边界代码解码和校验。现有所属方 API 保留各自的线协议契约。EI 审阅过的北向快照和 IsOS HTTP 响应模式投影服务当前读取器，待类型化边界校验和实际路由测试覆盖等价行为后逐项停用。生命周期、传输和准入校验仍由所属方负责。

**已实现的编写边界。** 软件包 Build 从图端口声明生成已验证的类型使用索引，管理器对 IsOS、EI 和 EOS 图目录应用相同投影。EI 仅所属方可用的输入可直接使用 Python 模型，在运行时保持类型校验，并留在生成的图契约之外。Protobuf 迁移期间，现有共享载荷模式继续使用当前源码。

## 统一 Protobuf 池

IsOS 管理的 Protobuf 池为仓库构建和软件包构建提供一个共用的文件系统根目录，供编译器和目录生成器读取。仓库和软件包检出目录仍是源码编辑位置。每次构建从池中选用一份只读快照，包含仓库或已安装产品的规范输入、软件包源码和已验证的精确依赖闭包。IsOS 在快照中解析导入，拒绝缺失导入、含糊路径、重复的完整符号名，以及直接导入未声明的依赖。传递导入使用声明方锁定的依赖闭包。

**编写输入。** 使用已注册类型的节点只需一个实现文件，外部软件包还需一份包内共用的构建入口。引入载荷的软件包可用一个 `proto/types.proto` 服务包内所有节点。IsOS 导出选定构建目标的公开端口所使用的本地顶层消息。尚无公开端口使用的消息可在包入口声明为独立导出项。来自产品或已验证依赖的导入复用已有的精确类型句柄。辅助消息保留在可达的描述符集合中。

**类型头。** IsOS 为每个导出类型生成目录元数据，记录精确类型 ID、编解码器、媒体类型、用途和编码字节上限。生成器根据类型 ID 派生描述符版本和 JSON Schema 的 `$id`。类型头和生成的模式共同投影为现有的七字段注册描述符。软件包新增类型 ID 使用 `pkg.p<不含连字符的 UUID>.<Protobuf 完整符号>@v<版本>`，注册前验证 UUID 的归属。符号映射保留大小写并拒绝冲突。作者可在包入口显式锁定稳定名称。软件包改名时保留 UUID 命名空间，规范及已发布 ID 保留原定义。归档索引绑定精确源码符号和字节、依赖来源、生成器版本与生成产物。

**端口配置档与使用索引。** 生成的配置档记录每个输入或输出的精确类型及端口投递契约。构建按精确类型 ID 对配置档建立反向索引，每条记录包含声明端口的发行版、节点类型、端口名与方向。依赖类型句柄保留所选提供方的精确身份。检查时在所选目录或图中关联类型头与使用记录。新增消费端、重命名端口或收紧获准的端口字节上限会更新相关配置档或使用记录，类型头逐字节保持一致。Run、修订和数据源元数据保留在所属方的投递上下文或现有传输信封中。

**投影。** 第一阶段锁定 `json_v1` 预设，支持由 `int32` 和 `bool` 字段组成的封闭记录。普通标量键必须出现，以 Protobuf `optional` 表示键可以省略。在 JSON 边界保留键缺失、零与 false 的区别。必填键是 IsOS 的投影规则，Protobuf 二进制表示遵循自身的[字段存在性规则][protobuf-field-presence]。预设生成用途说明，并给出 4,096 字节的编码上限。契约需要单位、额外约束、精确枚举字符串、可空性、其他受支持的编解码器或不同字节上限时，可显式配置导出项。投影无法保留语义时拒绝并定位源码字段。迁移期间，已有的约束投影继续服务其已发布契约。

**版本。** 延用现有软件包源码格式及所属方接口。脚手架提供软件包发行版本，SDK 提供初始节点后缀和载荷版本。后续构建复用已验证契约清单的锁定项。规范化的线协议定义和运行时描述符决定能否复用已发布的类型。注释、新增消费端和仅修改实现的变更保留类型 ID。已发布字段编号、模式、编解码器或描述符字节上限变化时，须在包入口为受影响类型指定一次新版本，例如在 `[protobuf.exports."counter.Reading"]` 下设置 `version = "1.1"`。节点公开接口发生变化时，其 ID 遵循相同规则。发布时对照当前已验证注册表检查这些精确 ID。缓存摘要用于识别构建输入与产物。

## 共用契约目录

**软件包构建已实现。** 在活动的 IsOS 管理器配置中设置 `contracts.root`，指定由 IsOS 管理的绝对路径。软件包构建从仓库或安装版暂存规范输入、编译器导入和选定的软件包源码。仓库独立生成器接入同一契约池仍属于目标设计。源码版和安装版默认使用 `<data-root>/cache/contracts/`。`isos pkg build` 使用 IsOS 配置加载器解析该设置，仓库生成器接入契约池时可复用此加载器。软件包清单声明各自的输入，并使用已选定的 IsOS 根目录。

```toml
# isos.toml
[contracts]
root = "/srv/isos/contract-pool"
```

```text
<contracts.root>/
├── sources/sha256/<file-digest>
├── snapshots/<snapshot-digest>/
│   ├── inputs.json
│   └── proto/
│       ├── options/
│       ├── isos/
│       └── packages/p<package-uuid>/types.proto
└── generated/
    ├── types/<type-input-digest>/
    │   ├── contracts.pb
    │   ├── schemas/
    │   └── bindings/
    └── builds/<build-digest>/
        ├── sdk/node-declarations.json
        ├── node-profiles.pb
        ├── type-heads.pb
        └── type-usage.json
```

IsOS 按内容摘要将每份不同的 Protobuf 文件复制到池中一次，复用时核验字节。写入先在私有位置暂存，再原子发布不可变条目，确保并发构建只看到完整输入。IsOS 在 `snapshots/<snapshot-digest>/proto/` 下建立所选导入路径，优先使用指向池中源文件的只读链接，必要时使用已核验的副本。输入索引记录检出目录 `contract/proto/` 或安装产品已验证源码清单提供的规范输入，也记录软件包锁定项、导入路径和文件摘要。不同构建可通过不同快照选用同一软件包的不同发行版。编译器只从所选快照的 `proto/` 目录解析导入，该目录也包含锁定的编译器导入项。源码版与安装版使用相同的相对导入路径和精确依赖身份。

所属方 SDK 导出器通过正常工具链读取节点实现，将静态节点声明写到同一根目录下。生成器读取已封存的 Protobuf 快照和暂存的 SDK 声明，生成合成目录。可移植产物省略检出目录和池的绝对路径。验证、Check、Apply 和 Run 直接读取产品或已验证软件包中的产物。契约池可根据这些输入重建，安装仍使用已验证的软件包存储。

## 完整示例

此 EI 示例沿用现有 SDK 声明形式，并使用拟新增的 Python 生成模块。软件包统一选择同步工作进程接口。生成器读取载荷定义，再根据节点端口声明确定要导出的类型。

```text
counter/
├── isos-package.toml
├── worker.py
├── proto/types.proto
└── qualification/ei-worker.json
```

作者编辑这些文件。验收探针在软件包 Check 时验证类型化输入、输出和拒绝结果。SDK 脚手架提供起始探针。

**软件包入口。** `isos-package.toml` 保存软件包元数据和工作进程目标。拟新增的 `protobuf.mode = "pool"` 启用该流程，默认读取 `proto/types.proto`。需要选择其他文件时，可在 `protobuf.sources` 中列出相对于 Protobuf 源码目录的路径。迁移期间，已有的显式 Protobuf 声明使用共用暂存路径，并继续采用现有的注解投影。

```toml
format_version = 1

[package]
id = "vendor/counter"
version = "0.2.0"
uuid = "a5e5e8df-cad6-486a-acfa-7dbf48105c15"
kind = "component"

[[nodes]]
interface = "ei.owner.stage.v1"
target = "worker"

[protobuf]
mode = "pool"
```

**载荷。** `proto/types.proto` 定义一个有符号计数及该计数是否为正。

```proto
syntax = "proto3";
package counter;

message Reading {
  int32 value = 1;
}

message Sign {
  bool positive = 1;
}
```

**节点。** `worker.py` 使用生成的 SDK 类型，将每个端口的声明放在其回调或发布句柄旁。拟新增的 SDK 简写根据构建锁定的清单及初始默认值解析节点的精确后缀。

```python
from ei.lib.node import Node, Setup, node
from generated.types import Reading, Sign


@node("ei.cognition.pkg_vendor_counter.classify")
class Classify(Node):
  def setup(self, setup: Setup) -> None:
    self.sign = setup.output("sign", Sign)
    setup.input("reading", Reading, self.on_reading)

  def on_reading(self, value: Reading) -> None:
    self.sign.publish(Sign(positive=value.value > 0))
```

**内部 Protobuf。** IsOS 为所有软件包统一维护示例中的 `catalog.proto`。它定义类型头和节点配置档的端口部分。完整节点目录还包含设置、生命周期及实现元数据。回调接收类型化载荷。

```proto
syntax = "proto3";
package isos.catalog;

message TypeHead {
  string type_id = 1;
  string codec = 2;
  string media_type = 3;
  string purpose = 4;
  uint32 max_payload_bytes = 5;
}

message Port {
  string name = 1;
  string type_id = 2;
  string transport = 3;
  string delivery_mode = 4;
  string data_class = 5;
  string cardinality = 6;
  bool required = 7;

  message Protocol {
    string owner = 1;
    string id = 2;
    string version = 3;
  }

  Protocol contract = 8;
}

message NodePortProfile {
  string node_type = 1;
  string interface = 2;
  repeated Port inputs = 3;
  repeated Port outputs = 4;
}
```

以下是 `counter.Reading` 类型头的 Protobuf 文本表示。其 JSON Schema 以 `urn:isos:type:<type_id>` 作为 `$id`，定义带必填 `value` 键的封闭对象，值域为有符号 32 位整数。IsOS 同时生成 `counter.Sign` 的类型头与模式。

```textproto
type_id: "pkg.pa5e5e8dfcad6486aacfa7dbf48105c15.counter.Reading@v1.0"
codec: "json_v1"
media_type: "application/json"
purpose: "Payload for counter.Reading"
max_payload_bytes: 4096
```

生成的配置档引用这些精确类型，并采用 EI 的本地事件端口默认值。工作进程通过私有请求响应套接字与所属方交互。图连接仍须满足 EI 为所选接口规定的路由证明。

```textproto
node_type: "ei.cognition.pkg_vendor_counter.classify@v0.2"
interface: "ei.owner.stage.v1"
inputs {
  name: "reading"
  type_id: "pkg.pa5e5e8dfcad6486aacfa7dbf48105c15.counter.Reading@v1.0"
  transport: "in_process"
  delivery_mode: "event"
  data_class: "event"
  cardinality: "many"
  required: true
  contract {
    owner: "ei"
    id: "pkg.pa5e5e8dfcad6486aacfa7dbf48105c15.counter.Reading"
    version: "1.0"
  }
}
outputs {
  name: "sign"
  type_id: "pkg.pa5e5e8dfcad6486aacfa7dbf48105c15.counter.Sign@v1.0"
  transport: "in_process"
  delivery_mode: "event"
  data_class: "event"
  cardinality: "many"
  required: false
  contract {
    owner: "ei"
    id: "pkg.pa5e5e8dfcad6486aacfa7dbf48105c15.counter.Sign"
    version: "1.0"
  }
}
```

索引记录 `classify.reading` 消费 `Reading@v1.0`，以及 `classify.sign` 生产 `Sign@v1.0`。索引以完整类型身份为键，并记录声明端口的精确发行版。另一个软件包消费 `Sign@v1.0` 时，其配置档会在合成目录中增加一条使用记录，并通过自身的已验证依赖锁定项解析提供方类型。

## 构建、检查与所属方准入

从软件包目录执行构建，选择尚无发行产物的输出目录。

```sh
isos pkg build --source . --output ./dist
```

| 步骤 | IsOS 自动执行的操作 |
| --- | --- |
| 解析与复制 | 读取活动的池配置和包入口。按摘要将所选产品、软件包及精确依赖的源码导入池中。复用已有字节并组装所选的只读快照。 |
| 生成类型 | 从快照编译描述符集，在 SDK 加载或构建节点前生成运行时模式投影和类型化绑定。锁定工具和投影输入。端口或导出项引用不受支持的公开载荷时报告问题。 |
| 生成节点元数据 | 将节点的静态 SDK 声明导出到池中。绑定端口类型，选择本地导出项，生成类型头、节点配置档和使用索引，并验证身份及与所属方无关的元数据。 |
| 打包与验证 | 将 Python 工作进程和探针复制到归档，包含软件包的精确 Protobuf 源码和所需生成绑定，写入生成目录及其摘要。归档携带已安装所属方使用的注册描述符和节点条目，检查时也可从这些条目派生使用索引。EI SDK 从已验证的软件包载荷加载 `generated.types`。通过精确身份引用产品规范输入和依赖。验证暂存归档并写出 `dist/release.json` 和 `dist/payload.tar.gz`。 |

Build 更新池及所选输出目录。输出先暂存，验证成功后才可见。重试可按摘要复用已完成的输入。仅修改节点时重新导出节点并打包，可复用类型产物。修改 Protobuf 时暂存新字节并重新生成受影响的类型产物。已发布描述符或节点接口发生变化时，构建会要求新的精确锁定项，然后才打包变更。检出目录仍是源码权威，作者负责修改手写文件，安装和发布各由自己的命令处理。

```text
dist/
├── release.json
└── payload.tar.gz
    ├── worker.py
    ├── proto/types.proto
    ├── qualification/ei-worker.json
    └── generated/
        ├── types.py
        ├── catalog.json
        ├── node-types.json
        └── types.json
```

拟新增的 `isos proto generate --source .` 预览同一流程，报告所选快照、解析后的类型及版本、端口绑定和源码诊断。预览产物先暂存到池中，再通过下文的软件包输出路径提供。将来若采用以模式为先的流程，可以静态端口配置档作为节点的唯一声明来源，并据此生成类型化回调绑定。构建拒绝同一节点配置档存在多个声明来源。

共享注册表验证 IsOS、EI 和 EOS 的元数据。所选 SDK 或所属方接口提供受支持的载体及生命周期默认值。作者在节点旁声明特殊投递要求、依赖和设置。Check、Apply 和 Run 使用精确发行版与已验证产物。IsOS 根据活动 Run 和修订准入界面事件。EI 管理回调与工作进程生命周期。EOS 保留资源与 Dispatcher 准入。各所属方验证其路由并确认 Stop。当前接口见[发行契约][doc:sdk.package.package-release-contract]和[软件包编写指南][doc:sdk.package.scaffolds]。

## 软件包模式生成与锁定

普通软件包仅需一份手写载荷源码 `proto/types.proto`，端口声明仍在实现旁。包入口选择 Protobuf 源码，也可用 `protobuf.output` 覆盖输出位置。拟定的默认路径是软件包检出目录中被 Git 忽略的 `build/contracts/`。IsOS 先在共用池中生成，再将生成产物展开到所选包输出路径。输出路径不参与类型身份。

```sh
isos proto generate --source .
isos proto generate --source . --write-lock
isos proto generate --source . --check
```

普通生成写出可供检查的候选产物并报告拟变更的锁定项。审阅预期变更后，显式使用 `--write-lock`。生成的 `contracts.lock.json` 与 Protobuf 及节点源码一同提交，记录公开类型和节点 ID、模式及描述符指纹、精确导入与提供方身份，以及所选生成策略。输入相同时，源码版和安装版 IsOS 产生相同的锁。本地路径、构建时间及临时预览模式省略。修改已发布定义需要新精确身份，发布时对照已验证注册表检查。

IsOS 在输出目录写出索引，供 JSON 读取器定位生成产物。以下节选展示拟新增的路径引用，每个路径相对于目录索引所在位置。

```json
{
  "type_heads": "type-heads.pb",
  "node_profiles": "node-profiles.pb",
  "schemas": ["schemas/counter/Reading.json", "schemas/counter/Sign.json"]
}
```

已验证的软件包携带索引及其读取器需要的生成模式和绑定。软件包清单的生成元数据将索引标识为 `generated/catalog.json`。软件包 Build 在组装归档前核验已审阅的锁，并将索引和文件绑定到发行摘要。软件包配置显式引用生成模式时，使用相对于目录索引的路径或精确类型 ID，并从已验证的软件包目录解析。Check、Apply 和 Run 读取已验证产物。

## 待完成的契约与产物布局

**目标布局。** 仓库的 `contract/` 存放构建和初始化阶段共用的输入。保留本仓库拥有的 Protobuf 声明和手写节点配置档。声明可按核心、层和组组织，方便查找。

```text
contract/
├── profiles/                # 静态初始化配置档
└── proto/                   # 规范 Protobuf 导入根目录
    ├── shared/
    ├── isos/
    ├── ei/
    │   ├── shared/
    │   └── bridge/
    │       ├── shared/
    │       └── input/
    └── eos/
        └── hardware/
            └── camera/
```

此目录树展示规范 Protobuf 导入根目录内的目标组织方式。现有导入名保留到构建和安装使用方完成迁移。共享定义放在使用它的核心、层或组目录的同一级。组通常是叶子。准入依据已声明的归属与版本化接口，独立于目录结构。

**基础契约。** `contract/foundation/` 存放不隶属于单一执行归属方的全仓库契约，其中包含基础库 C ABI、共用传输帧描述和传输一致性夹具。后续可加入类型头和端口配置档的内部 Protobuf，以及各核心共用的身份定义。生成的目录记录和绑定保留在契约池中。所属方设置和协议遵循上述核心归属规则。`island-foundation` 实现共用运行时原语。将契约放在 `foundation/` 下不会引入对该 crate 的运行时依赖。

**节点配置档。** 将本仓库拥有的静态初始化配置档存放在 `contract/profiles/`。Build 根据所属 SDK 的声明生成注册节点的端口配置档和目录条目。保存的部署、实例覆盖值和 Apply 生成的归属方配置档存放在所选数据根目录。

**生成产物。** 源码构建与软件包构建共用已配置的契约池，软件包构建将所需产物复制到选定的包输出位置。产品组装将已验证的规范产物放在稳定的安装路径，并保留来源和摘要。CI 从全新检出重新生成并比较身份和输出摘要。手写 ABI 头文件放在所属 SDK，夹具放在 `tests/`，源码清单及兼容性锁由所属构建或发布流程维护。

**模式切换。** 共享载荷、投影后的节点契约及共享模块配置档使用 Protobuf。现有校验器和客户端消费的 JSON 由构建生成。在生成器可重现有效约束和绑定前，共享校验器使用 `foundation/schemas/graph/` 中的现行图模式及规范载荷目录。已停用的模式定义移出活动源码树，其 ID 保留以防复用。历史产品使用其原始产物验证。

## 计划中的软件包脚手架

评估将 `isos new` 用作 `isos pkg new` 的快捷入口。每个模板应包括所选归属方的节点和验收探针。自定义载荷模板在默认路径添加一个普通 Protobuf 示例。使用规范类型的模板导入现有句柄。配置项旁标注默认值及单位；需要解释非默认值时附上 JSONC 自定义示例。同一模板应能通过计划中的生成器，在源码和安装产品中完成构建与验收。

## 后续工作与验收

1. **定义池契约和版本策略。** 定义软件包锁、相对于目录索引的模式引用及各核心接口归属。 定义可配置根目录、按内容寻址的源码副本与隔离快照、命名空间归属、导出符号、精确导入别名、锁定的来源证据、冲突及版本规则。
2. **实现 IsOS 生成器及 SDK 集成。** 增加 CLI 并让软件包 Build 使用同一实现，从普通消息生成类型头与 SDK 句柄，然后导出和校验节点配置档并建立使用索引。迁移期间保留已发布的描述符 ID 和原始证据。
3. **验证完整的软件包流程。** 在仓库和软件包构建中验证共用配置根目录、源码副本复用、并发构建的精确依赖视图隔离、冲突拒绝、版本复用与拒绝，以及隐藏源码检出后的离线编写。验证新增消费端或重命名端口只更新使用记录而保留类型头，修改字段编号或描述符后继续使用原 ID 会遭到拒绝。在匹配的源码及安装构建中验证全新的 EI 和 EOS 软件包夹具。
4. **完成注册表及目录布局。** 共享与归属方无关的节点元数据验证，将生成产物切换到新的生成及读取路径。保留手写契约源码和所需的已发布锁定项。
5. **完成归属方验收。** 在支持的发行平台覆盖 EI 原生库和可执行阶段，为每条受支持路径验证类型化 Run、拒绝及确认 Stop。

[protobuf-field-presence]: https://protobuf.dev/programming-guides/field_presence/

<!-- doc-links:start -->
[doc:develop.node-execution]: <docs_cn/develop/node-execution_cn.md>
[doc:foundation.design:en]: <foundation_design.md>
[doc:interfaces]: <docs_cn/api_cn.md>
[doc:sdk.package.package-release-contract]: <docs_cn/api/package/manifest_cn.md#doc-sdk-package-package-release-contract>
[doc:sdk.package.scaffolds]: <docs_cn/api/package/scaffolds_cn.md>
[doc:system.overview]: <docs_cn/architecture_cn.md>
<!-- doc-links:end -->
