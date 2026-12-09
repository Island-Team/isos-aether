# 软件包管理器设计

[图部署与进程监督][doc:design.isos] · [软件包 SDK][doc:sdk.package] · [操作指南][doc:packages] · [English][doc:design.isos.pkg:en]

IsOS 软件包管理器将目录记录、归档或显式登记的源码检出转化为已验证的软件包选择。它维护三类状态：来源信任与已验证快照、已安装载荷与回执，以及各 profile 的图选择。发现流程读取前两类状态，安装修改存储，图准入使用精确选择并向执行归属方交接已验证输入。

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

## 更新与移除

签名更新发现按已验证身份选取最高安装版本，从当前授权来源的已验证缓存逐个检查后续补丁。缺少或不支持的补丁会终止连续探测。发现的候选版本仍须经过精确安装计划与批准，现有图引用保持原选择。

经审查的卸载以精确存储槽位与回执摘要标识目标。执行时，管理器在移除锁保护下重新验证回执并检查引用，包括已登记 profile、已应用图和活动运行。引用检查失败时阻止移除。未应用的普通图池草稿不参与检查。

实现入口见 [packages 模块](../../../../crates/isos/src/domain/packages/mod.rs)、[安装规划器](../../../../crates/isos/src/domain/packages/plan.rs)和[资格重放](../../../../crates/isos/src/domain/packages/replay.rs)。验证入口见[仓库贡献指南][doc:contributing.verify-the-changed-boundary]。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [图部署与进程监督][doc:design.isos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/core/isos</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [图准入与部署生命周期](deployment_cn.md)
  - [IsOS 构建与部署准备](init_cn.md)
  - [日志聚合设计](logs_cn.md)
  - [内置节点发现与外部工作进程托管](node-host_cn.md)
  - [IsOS 节点 SDK 与外部工作进程](node-sdk_cn.md)
  - [模型控制仿真机器人](robot_cn.md)
  - [工作台设计](workbench_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../../contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:design.isos]: <../isos_cn.md>
[doc:design.isos.pkg:en]: <../../../../docs/specs/core/isos/packages.md>
[doc:interfaces.server.isos.bound-package-process-handoff]: <../../../api/server/isos_cn.md#doc-interfaces-server-isos-bound-package-process-handoff>
[doc:packages]: <../../../start/cli/packages_cn.md>
[doc:packages.qualification-and-publication]: <../../../start/cli/packages_cn.md#doc-packages-qualification-and-publication>
[doc:project]: <../../../../README_cn.md>
[doc:sdk.package]: <../../../api/package_cn.md>
[doc:sdk.package.configuration]: <../../../api/package/configuration_cn.md>
[doc:sdk.package.qualification]: <../../../api/package/qualification_cn.md>
[doc:sdk.package.verification]: <../../../api/server/package-admission_cn.md>
<!-- doc-links:end -->
