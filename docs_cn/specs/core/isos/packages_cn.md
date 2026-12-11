# 软件包管理器设计

[English][doc:design.isos.pkg:en] | [图部署与进程监督][doc:design.isos] > 软件包管理器设计

IsOS 软件包管理器验证目录条目、给定归档或显式注册的源码目录对应的软件包。来源信任和已验证快照与已安装载荷及回执共同支持发现。安装写入存储。当配置档为图选择软件包时，准入解析精确选择，并向执行归属方提供已验证输入。

<a id="doc-design-isos-pkg-build-registration"></a>

## 构建输入与注册

[系统架构][doc:system.overview.package-execution]说明已验证软件包如何交接给其执行归属方。管理器以同一条注册路径处理[软件包贡献][doc:sdk.package.contributions]。提供 `isos` 命令的产品构建、软件包进入存储的方式，以及运行各项贡献的归属方接口，是三个独立的选择。已安装产品默认使用随附的归属方程序和 SDK，开发产品使用已准备的源码构建产物和 SDK 路径。两种产品形式共用软件包验证器及图选择规则。

**编写。** `isos-package.toml` 是引导式构建器的统一源码入口。每个节点目标声明归属方接口与构建目标。目前引导式构建支持 EI Python 阶段和 EOS v1 软件库。授权安装源码目录时，管理器若发现源码入口，就调用同一 CLI 的 `pkg build`。通过自定义 `build.sh` 入口构建的目录，也可将其他受支持的接口作为同一格式的 `release.json` 清单与归档交付。已声明的 EOS 运行时服务也可以与节点目标一同打包。格式见[源码入口与脚手架契约][doc:sdk.package.scaffolds]。

**注册。** 管理器暂存签名发行版、给定清单及载荷或显式授权检出构建提供的归档。发布回执前，管理器按发行版贡献核对[生成目录][doc:sdk.package.package-release-contract]。源码构建可发布开发用 `source` 槽位。清单保留数字构建版本，回执记录源码来源。图的 `source` 选择解析为已验证的开发槽位，精确数字版本则解析为选定的命名或 UUID 槽位。[操作流程][doc:packages]给出命令和批准步骤。

**宿主选择。** 所选贡献声明归属方、实现种类、版本化 ABI 或工作进程协议，以及所需的服务绑定。管理器解析精确的文件、声明与资源授权，再交接给相应归属方。归属方验证宿主能力，然后加载库、启动直属子进程或绑定所选服务套接字。编程语言、归档来源和安装成功本身均不授予执行能力。

## 从目录到安装回执

注册来源时记录信任设置。刷新或离线导入时，管理器按配置的源站及其修订下限验证快照。镜像通过另一传输路径提供信封，信任与缓存身份仍由源站决定。验证成功后才替换缓存。刷新失败时，磁盘保留上次验证的快照，其原有时效限制继续生效。

规划器从选中的签名快照解析每项精确依赖，将依赖排在使用者之前。批准摘要将计划绑定到快照与选中的发行版。执行时，管理器使用当前已验证快照重建计划，核对批准后才开始获取。逐项复查可复用的安装槽位，或将选中的归档交给验证器。

```mermaid
flowchart TD
    A["源站、镜像或离线索引"] --> B["验证签名、来源与修订"]
    B --> C["提交已验证的来源快照"]
    C --> D["解析精确依赖闭包并排序"]
    D --> E["重建计划并核对批准"]
    E --> F{"已有匹配的已验证槽位？"}
    F -->|是| G["复用安装回执"]
    F -->|否| H["验证归档并暂存载荷"]
    H --> I["发布槽位与回执"]
    I --> J["保存图选择前验证完整依赖闭包"]
    G --> J
```

具名槽位使用原始清单 ID 与版本。UUID 槽位使用 UUID 与版本，保留原始清单 ID，并验证已建立的 Center 授权。回执绑定已检查的发行元数据、载荷字节和签名获取证据（如有）。源码安装将构建产物交给归档验证器。本地链接记录载荷指纹，使用时须重新核对。存储通过锁与暂存发布保护安装槽位。多包同步失败时保留原 profile 选择，已验证的下载可用于重试。

<a id="doc-design-isos-pkg-shared-registration"></a>

## 共享注册与运行时托管

IsOS 和 EOS 使用 `island-node-sdk` 复用声明、验证与本地托管机制。EI 将 Python 声明转换为共享格式。三个核心均使用 `island-foundation` 提供的底层原语。EI 通过随附的 Python 接口调用身份、时钟等共享操作，并通过共享传输契约与其他归属方交换数据。

**共享数据类型注册。** EI SDK 通过有界且版本化的绑定，把序列化数据类型描述符、贡献和引用交给 Rust `island-node-sdk` 验证器。源码构建准备共享库，安装版 Python wheel 随附共享库。注册校验描述符有效性、身份和精确冲突。整个节点声明的归属方无关校验是后续独立迁移步骤。仍由管理器验证发行回执和字节，由归属方决定可以准入的接口和路由。注册验证将声明作为数据读取，因此验证归档时不会执行其中的节点回调。

**运行时边界。** EI SDK 负责 Python 生命周期回调、队列、调度和取消。IsOS 和 EOS 使用 Rust SDK 的托管机制及各自归属方准入的 ABI、工作进程或服务适配器。注册阶段验证静态声明，归属方实例化选定的实现并确认本次运行的 Stop。

### Protobuf 构建与目录设计

软件包生成器将声明的源码、产品规范 Protobuf 和可用的编译器包含文件一起暂存。按摘要寻址的源码存储复用相同字节。每个快照包含路径到摘要的索引及只读导入树。IsOS 在复用前验证缓存字节，通过暂存目录重命名发布完整快照。发行清单中的依赖参与软件包选择。Protobuf 导入解析使用已暂存的软件包、产品和编译器源码。

对于普通 Protobuf，生成器投影候选载荷并读取 SDK 端口声明，保留引用的类型及显式独立导出项。审阅后的锁绑定已解析输入、类型标识及公开端口配置。Build 对照锁编译并校验导出的节点声明，再将目录写入归档。Verify 根据发行贡献重新计算类型使用情况与端口配置。Foundation 目录投影共享元数据，路线准入和运行权限由各归属方负责。

[软件包构建指南][doc:sdk.package.scaffolds]说明 Protobuf 源码暂存和锁文件审阅。[发行清单][doc:sdk.package.package-release-contract]定义生成目录及其验证规则。

## 图准入与 Check

准入流程收集选中图的精确引用，验证存储中的回执和载荷，然后解析类型放置、资源 ID 与实现绑定。启动前，管理器依据所需版本与能力检查选中的设置读取器、读取图的运行时和传输子进程。诊断按图指针排序，读取器错误还按可执行文件角色和能力 ID 排序。管理器在绑定运行的交接中传递精确验证的输入。EI 和 EOS 仍验证各自的贡献并报告就绪。EOS Dispatcher 负责命令准入。参见[读取器身份与诊断契约][doc:sdk.package.verification]和[进程交接][doc:interfaces.server.isos.bound-package-process-handoff]。

软件包配置 Check 解析精确包和配置范围，验证检查器及其运行时，并将声明的文件输入复制成只读快照。管理器对解析后的值与挂载字节计算指纹，因此格式调整可以保留已通过的 Check 结果。输入匹配的并发检查可复用已完成的结果。拒绝后再次显式发起检查时可以重新执行。Apply 只能复用精确选择的通过结果，并记录保存修订与选中输入，供 Run 在启动前独立复查。显式 Check 历史为已验证槽位记录有界结果，与 Apply 使用的回执独立。参见[检查器接口][doc:sdk.package.configuration]。

## 托管资格重放

Check 和检查发布在隔离安装中调用实际归属方的 API。管理器根据已验证的贡献声明和候选图选取重放路径。软件探测共用目标选择与载荷验证。验证器从 SDK 的规范描述符和图选中软件包的已验证贡献中解析端口类型。各归属方路径提供该路由所需的观测、准入结果与清理证据。探测格式和支持的路由见[软件包 SDK 契约][doc:sdk.package.qualification]。

```mermaid
flowchart TD
    A["验证候选归档、软件包选择与图"] --> B["选择重放路径并执行 Apply"]
    B --> C{"硬件和软件使用同一张图？"}
    C -->|是| D["启动一次，执行选中的全部重放路径"]
    C -->|否| E["分别启动并执行各条选中的重放路径"]
    D --> F["确认本次运行的 Stop"]
    E --> F
    F --> G["保留运行、探测与归属方证据"]
```

每次运行将请求绑定到选中的归属方和运行身份。直接探测通过归属方验证类型化值与拒绝结果。EOS 路由探测在同一次运行中，将持续推进的源端保留样本与软件输出对应起来。管理器确认 Stop，并收集各路径在 Stop 后所需的证据，再接受重放结果。重放结果如何约束发布见[操作指南][doc:packages.qualification-and-publication]。

**计划中的编写覆盖范围。** 扩展统一源码入口，使其能描述现有两种引导式预设之外受支持宿主的构建目标。作者可以继续使用自己的工具链，在一个入口声明版本化接口，并用同一 CLI 构建、注册和检查生成的软件包。兼容的现有软件包仍可使用自定义归档流程。

**计划中的发行版一致性验收。** 增加按归属方接口、支持平台和产品构建划分的验收矩阵。分别用源码构建的 CLI 和对应已安装发行版，对同一份由摘要绑定的软件包和图执行安装、清单检查、图 Check、Apply、类型化 Run 探测及确认 Stop。已安装重放应隐藏产品源码目录，并仅使用发行包随附的归属方程序。记录安装回执、选定的宿主与能力、图修订以及 Run／Stop 证据。通过同一 CLI 验证能力缺失、ABI 不兼容以及服务绑定缺失时的拒绝。现有产品门禁覆盖外部 EI Python worker，现有软件包重放覆盖 EI Python、EOS v1 软件及选定的 EOS 硬件服务配置。其他受支持接口，包括 EI 原生库和直接可执行阶段，需要补齐各自的受管重放用例后，才能声明完整矩阵已验收。

## 更新与移除

签名更新发现按已验证身份选取最高安装版本，从当前授权来源的已验证缓存逐个检查后续补丁。缺少或不支持的补丁会终止连续探测。发现的候选版本仍须经过精确安装计划与批准，现有图引用保持原选择。

经审查的卸载以精确存储槽位与回执摘要标识目标。执行时，管理器在移除锁保护下重新验证回执并检查引用，包括已登记 profile、已应用图和活动运行。引用检查失败时阻止移除。未应用的普通图池草稿不参与检查。

实现入口见 [packages 模块](../../../../crates/isos-server/src/domain/packages/mod.rs)、[安装规划器](../../../../crates/isos-server/src/domain/packages/plan.rs)和[资格重放](../../../../crates/isos-server/src/domain/packages/replay.rs)。验证入口见[仓库贡献指南][doc:contributing.verify-the-changed-boundary]。

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../../contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:design.isos]: <../isos_cn.md>
[doc:design.isos.pkg:en]: <../../../../docs/specs/core/isos/packages.md>
[doc:interfaces.server.isos.bound-package-process-handoff]: <../../../api/server/isos_cn.md#doc-interfaces-server-isos-bound-package-process-handoff>
[doc:packages]: <../../../start/packages_cn.md>
[doc:packages.qualification-and-publication]: <../../../api/package/qualification_cn.md#doc-packages-qualification-and-publication>
[doc:sdk.package.configuration]: <../../../api/package/configuration_cn.md>
[doc:sdk.package.contributions]: <../../../api/package/contributions_cn.md>
[doc:sdk.package.package-release-contract]: <../../../api/package/manifest_cn.md#doc-sdk-package-package-release-contract>
[doc:sdk.package.qualification]: <../../../api/package/qualification_cn.md>
[doc:sdk.package.scaffolds]: <../../../api/package/scaffolds_cn.md>
[doc:sdk.package.verification]: <../../../api/server/package-admission_cn.md>
[doc:system.overview.package-execution]: <../../../architecture_cn.md#doc-system-overview-package-execution>
<!-- doc-links:end -->
