<a id="isos-运行时设计"></a><a id="isos-管理器设计"></a>

# 图部署与进程监督

[English][doc:design.isos:en] | [系统架构][doc:system.overview] > 图部署与进程监督

Island OS（IsOS）管理器将保存的图转为受监督的部署。它负责 `isos` 节点命名空间，验证精确的软件包选择，并执行图的 Check 和 Apply。每次 Run 都分配运行身份，并协调归属方启动和 Stop。

公开契约位于 [应用程序接口（API）][doc:interfaces.server.isos]、[节点][doc:nodes.isos]与[软件包][doc:sdk.package]；操作流程位于[首次使用][doc:isos.first-use]。

**部署。** 管理器负责初始化、准入与监督。

- **架构。** 平台中管理器与各执行归属方的职责。
- **[部署生命周期][doc:design.isos.runtime]。** 构建清单、Check、Apply、Run、就绪、进程监督与 Stop。

**托管与软件包。** 管理器为三个核心提供已验证的软件包输入。对于 IsOS 归属的外部 UI 节点，管理器将所选可执行文件绑定到当前 Run 的 Unix 套接字，并监督直属子进程直至 Stop。管理器还独立监管 EOS 硬件选择的已声明软件包服务，该路径的设备准入仍由 EOS 归属方负责。

- **[内置节点发现与外部工作进程托管][doc:design.isos.sdk]。** 编译内置发现、共享 Rust 基础设施及外部工作进程托管。
- **[软件包验证与清单][doc:design.isos.pkg]。** 验证算法、不可变清单与准入限制。

**操作端投影。** 日志和工作台展示管理器与各归属方的状态。

- **[日志聚合与游标恢复][doc:design.isos.logger]。** 生产者归属、持久聚合与游标恢复。
- **[图编辑与工作台状态][doc:design.isos.ui.webui]。** 客户端投影、编辑代次与展示状态。
- **[仿真机器人的模型控制][doc:design.isos.robot]。** 跟踪模型决策如何到达模拟执行器。

**编写。** SDK 声明内置及外部 IsOS 节点。

- **[IsOS 节点软件开发工具包（SDK）][doc:sdk.isos]。** 节点声明、本地路由与外部工作进程接口。

<!-- doc-links:start -->
[doc:design.isos.logger]: <isos/logs_cn.md>
[doc:design.isos.pkg]: <isos/packages_cn.md>
[doc:design.isos.robot]: <isos/robot_cn.md>
[doc:design.isos.runtime]: <isos/deployment_cn.md>
[doc:design.isos.sdk]: <isos/node-host_cn.md>
[doc:design.isos.ui.webui]: <isos/workbench_cn.md>
[doc:design.isos:en]: <../../../docs/specs/core/isos.md>
[doc:interfaces.server.isos]: <../../api/server/isos_cn.md>
[doc:isos.first-use]: <../../start_cn.md>
[doc:nodes.isos]: <../../architecture_cn.md#doc-specs-nodes-isos>
[doc:sdk.isos]: <isos/node-sdk_cn.md>
[doc:sdk.package]: <../../api_cn.md#doc-api-packages>
[doc:system.overview]: <../../architecture_cn.md>
<!-- doc-links:end -->
