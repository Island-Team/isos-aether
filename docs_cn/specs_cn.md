<a id="core-运行机制"></a>

# 运行时实现规格

各归属方的实现规格解释图运行时的算法、状态、并发与限制。可以从要追踪的运行阶段开始阅读。

- [保存的图如何开始运行？][doc:design.isos]
- [观测如何形成上下文、计划与动作？][doc:design.ei]
- [硬件观测如何保留，命令如何获得准入？][doc:design.eos]

跨进程的数据流见[系统架构][doc:system.overview]，类型声明与图中的实例见[节点配置][doc:sdk.node]，具体端口和设置见[内置节点参考][doc:nodes]。

按职责查看[核心模块][doc:design.core]，或按核心、层和组查阅[内置节点][doc:nodes]。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [文档地图][doc:docs]

**深入阅读：**

- [内置节点][doc:nodes]
- [核心模块][doc:design.core]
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
  - [共享契约与源码资源](contract_cn.md)
  - [贡献指南](contributing_cn.md)
  - [代码与文档规范](conventions.v2.0.2_cn.md)
  - [IsOS 统一发布](release_cn.md)
  - [IsOS 首次使用](start_cn.md)
  - [测试与基准结果](testing_cn.md)
- 下级目录：
  - [api/](api/)
  - [specs/](specs/)
  - [start/](start/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.core]: <specs/core_cn.md>
[doc:design.ei]: <specs/core/ei_cn.md>
[doc:design.eos]: <specs/core/eos_cn.md>
[doc:design.isos]: <specs/core/isos_cn.md>
[doc:docs]: <README_cn.md>
[doc:nodes]: <specs/node_cn.md>
[doc:project]: <../README_cn.md>
[doc:sdk.node]: <api/node_cn.md>
[doc:system.overview]: <architecture_cn.md>
<!-- doc-links:end -->
