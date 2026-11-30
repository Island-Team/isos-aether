# Core 运行机制

从[系统架构][doc:system.overview]继续阅读本页，了解组件职责如何落地。Core 设计解释运行机制：状态如何准入与保留、工作如何调度，以及失败与 Stop 如何传播。这些页面帮助贡献者理解或修改实现；公开扩展要求仍由 [SDK][doc:sdk]定义。

图准入和部署监督见 [IsOS 管理器设计][doc:design.isos]，认知与 Mission 执行见 [EI 设计][doc:design.ei]，硬件资源与 Dispatcher 准入见 [EOS 设计][doc:design.eos]。先理解各组件的生命周期，再沿概览进入具体机制。

[IsOS][doc:design.isos] · [EI][doc:design.ei] · [EOS][doc:design.eos]

各页面拥有所属模块的算法、状态、并发及限制。[架构][doc:system.overview]拥有系统数据流，[贡献指南][doc:contributing.documentation-ownership]拥有文档边界。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [文档地图][doc:docs]

**深入阅读：**

- [EI Core][doc:design.ei]
- [EOS 运行时设计][doc:design.eos]
- [IsOS 管理器设计][doc:design.isos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：core</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README_cn.md)
- 下级目录：
  - [ei/](ei/README.md)
  - [eos/](eos/README_cn.md)
  - [isos/](isos/README_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing.documentation-ownership]: <../contributing_cn.md#doc-contributing-documentation-ownership>
[doc:design.ei]: <ei/README.md>
[doc:design.eos]: <eos/README_cn.md>
[doc:design.isos]: <isos/README_cn.md>
[doc:docs]: <../README_cn.md>
[doc:project]: <../../README_cn.md>
[doc:sdk]: <../api/sdk_cn.md>
[doc:system.overview]: <../architecture_cn.md>
<!-- doc-links:end -->
