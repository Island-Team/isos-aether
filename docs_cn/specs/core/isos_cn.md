<a id="isos-运行时设计"></a><a id="isos-管理器设计"></a>

# 图部署与进程监督

Island OS（IsOS）管理器拥有 `isos` 节点命名空间，并将已保存的图转化为受监督的部署。它验证所选软件包，检查并应用图，分配运行标识，并协调已配置归属方的启动与 Stop。

公开契约位于 [应用程序接口（API）][doc:interfaces.server.isos]、[节点][doc:nodes.isos]与[软件包][doc:sdk.package]；操作流程位于[首次使用][doc:isos.first-use]。

- **[架构][doc:system.overview.isos]** 核心整体目标、当前基础与未来重点。
- **[初始化：构建与部署准备][doc:design.isos.init]** 构建产物、节点目录、Check 和配置 Apply。
- **[运行生命周期][doc:design.isos.runtime]** 启动、就绪、进程监督、重连与 Stop。
- **[内置节点发现与外部工作进程托管][doc:design.isos.sdk]** 编译内置发现、共享 Rust 基础设施及外部工作进程托管。
- **[软件包验证与清单][doc:design.isos.pkg]** 验证算法、不可变清单与准入限制。
- **[日志聚合与游标恢复][doc:design.isos.logger]** 生产者归属、持久聚合与游标恢复。
- **[图编辑与工作台状态][doc:design.isos.ui.webui]** 客户端投影、编辑代次与展示状态。
- **[仿真机器人的模型控制][doc:design.isos.robot]** 跟踪模型决策如何到达模拟执行器。
- **[IsOS 节点软件开发工具包（SDK）][doc:sdk.isos]** 节点声明、本地路由与外部工作进程接口。

[English][doc:design.isos:en]

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [核心模块][doc:design.core]

**深入阅读：**

- [IsOS 节点 SDK 与外部工作进程][doc:sdk.isos]
- [日志聚合设计][doc:design.isos.logger]
- [软件包管理器设计][doc:design.isos.pkg]
- [模型控制仿真机器人][doc:design.isos.robot]
- [IsOS 构建与部署准备][doc:design.isos.init]
- [图准入与部署生命周期][doc:design.isos.runtime]
- [内置节点发现与外部工作进程托管][doc:design.isos.sdk]
- [工作台设计][doc:design.isos.ui.webui]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/core</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [上下文、推理与任务执行](ei_cn.md)
  - [硬件资源与命令准入](eos_cn.md)
- 下级目录：
  - [ei/](ei/)
  - [eos/](eos/)
  - [isos/](isos/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.core]: <../core_cn.md>
[doc:design.isos.init]: <isos/init_cn.md>
[doc:design.isos.logger]: <isos/logs_cn.md>
[doc:design.isos.pkg]: <isos/packages_cn.md>
[doc:design.isos.robot]: <isos/robot_cn.md>
[doc:design.isos.runtime]: <isos/deployment_cn.md>
[doc:design.isos.sdk]: <isos/node-host_cn.md>
[doc:design.isos.ui.webui]: <isos/workbench_cn.md>
[doc:design.isos:en]: <../../../docs/specs/core/isos.md>
[doc:interfaces.server.isos]: <../../api/server/isos_cn.md>
[doc:isos.first-use]: <../../start_cn.md>
[doc:nodes.isos]: <../node/isos_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:sdk.isos]: <isos/node-sdk_cn.md>
[doc:sdk.package]: <../../api/package_cn.md>
[doc:system.overview.isos]: <../../architecture_cn.md#doc-system-overview-isos>
<!-- doc-links:end -->
