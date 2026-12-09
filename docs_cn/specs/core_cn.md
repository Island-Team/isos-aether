# 核心模块

节点类型 ID 的第一段是核心命名空间，用来标识执行归属方。各归属方的指南将运行机制和开发接口对应到具体模块。

- **[Island OS（IsOS）管理器][doc:design.isos]**（`isos`） 验证软件包，将已保存的图转化为受监督的部署。
- **[具身智能（EI，Embodied Intelligence）][doc:design.ei]**（`ei`） 将观测与操作员目标转化为上下文、计划和动作请求。
- **[具身操作系统（EOS，Embodied OS）][doc:design.eos]**（`eos`） 将图连接到设备和模拟器，保留观测并负责执行器命令准入。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [运行时实现规格][doc:design]

**深入阅读：**

- [上下文、推理与任务执行][doc:design.ei]
- [硬件资源与命令准入][doc:design.eos]
- [图部署与进程监督][doc:design.isos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README_cn.md)
- 同级文档：
  - [内置节点](node_cn.md)
- 下级目录：
  - [core/](core/)
  - [node/](node/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design]: <../specs_cn.md>
[doc:design.ei]: <core/ei_cn.md>
[doc:design.eos]: <core/eos_cn.md>
[doc:design.isos]: <core/isos_cn.md>
[doc:project]: <../../README_cn.md>
<!-- doc-links:end -->
