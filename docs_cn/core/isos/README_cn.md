<a id="isos-运行时设计"></a>

# IsOS 管理器设计

IsOS 拥有图持久化、精确软件包准入、Apply 与部署身份。本目录解释决策、状态转换、数据流和实现限制。公开契约位于 [API][doc:interfaces.server.isos]、[节点][doc:nodes.isos]与[软件包][doc:sdk.package]；操作流程位于[首次使用][doc:isos.first-use]。

| 设计 | 范围 |
| --- | --- |
| [架构][doc:system.overview.isos] | 当前所有者职责与受支持基础。 |
| [运行时][doc:design.isos.runtime] | 图准入、Apply、启动、就绪、重连与停止。 |
| [节点 SDK][doc:design.isos.sdk] | 编译内置发现、共享 Rust 基础设施及外部工作进程托管。 |
| [软件包][doc:design.isos.pkg] | 验证算法、不可变清单与准入限制。 |
| [日志][doc:design.isos.logger] | 生产者归属、持久聚合与游标恢复。 |
| [WebUI][doc:design.isos.ui.webui] | 客户端投影、编辑代次与展示状态。 |

[English][doc:design.isos:en]

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [Core 运行机制][doc:design]

**深入阅读：**

- [日志聚合设计][doc:design.isos.logger]
- [软件包准入设计][doc:design.isos.pkg]
- [模型控制仿真机器人][doc:design.isos.robot]
- [IsOS 运行时设计][doc:design.isos.runtime]
- [IsOS 节点 SDK 运行时][doc:design.isos.sdk]
- [工作台设计][doc:design.isos.ui.webui]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：core/isos</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README_cn.md)
- 同级文档：
  - [日志聚合设计](logger_cn.md)
  - [软件包准入设计](pkg_cn.md)
  - [模型控制仿真机器人](robot_cn.md)
  - [IsOS 运行时设计](runtime_cn.md)
  - [IsOS 节点 SDK 运行时](sdk_cn.md)
- 下级目录：
  - [ui/](ui/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design]: <../README_cn.md>
[doc:design.isos.logger]: <logger_cn.md>
[doc:design.isos.pkg]: <pkg_cn.md>
[doc:design.isos.robot]: <robot_cn.md>
[doc:design.isos.runtime]: <runtime_cn.md>
[doc:design.isos.sdk]: <sdk_cn.md>
[doc:design.isos.ui.webui]: <ui/webui_cn.md>
[doc:design.isos:en]: <../../../docs/core/isos/README.md>
[doc:interfaces.server.isos]: <../../api/server/isos_cn.md>
[doc:isos.first-use]: <../../start/isos_cn.md>
[doc:nodes.isos]: <../../node/isos/README_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:sdk.package]: <../../api/sdk/package_cn.md>
[doc:system.overview.isos]: <../../architecture_cn.md#doc-system-overview-isos>
<!-- doc-links:end -->
