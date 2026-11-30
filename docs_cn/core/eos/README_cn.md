# EOS 运行时设计

[架构][doc:system.overview.eos]定义 EOS 职责；[首次使用][doc:eos.first-use]负责操作。本目录解释机制。[节点][doc:nodes.eos]负责具体端口、设置和可用性；[SDK 与服务端参考][doc:system.overview]负责外部契约。

| 指南 | 机制 |
| --- | --- |
| [运行时][doc:design.eos.runtime] | worker 监督、就绪、隔离及关闭。 |
| [Dispatcher][doc:design.eos.dispatcher] | 持久准入、释放屏障与路由调度。 |
| [硬件][doc:design.eos.hardware] | 适配器选择、采样、写权限及故障。 |
| [池][doc:design.eos.pools] | 不可变存储、配额、租约、新鲜度与恢复。 |
| [网关][doc:design.eos.gateway] | 传输组合、结果及请求隔离。 |
| [节点运行时][doc:design.eos.sdk] | 编译发现、构造及执行。 |
| [Provider][doc:design.eos.providers] | 有界模型调用及传输取消。 |

开发命令属于[贡献指南][doc:contributing]。兼容性、来源布局和图可用性相互独立：移动声明不能为不支持的路由取得资格。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [Core 运行机制][doc:design]

**深入阅读：**

- [EOS Dispatcher][doc:design.eos.dispatcher]
- [EOS 网关][doc:design.eos.gateway]
- [EOS 硬件][doc:design.eos.hardware]
- [EOS 数据池运行时][doc:design.eos.pools]
- [EOS 推理提供方][doc:design.eos.providers]
- [EOS 运行时][doc:design.eos.runtime]
- [EOS 节点 SDK 运行时][doc:design.eos.sdk]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：core/eos</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README_cn.md)
- 同级文档：
  - [EOS Dispatcher](dispatcher_cn.md)
  - [EOS 网关](gateway_cn.md)
  - [EOS 硬件](hardware_cn.md)
  - [EOS 数据池运行时](pools_cn.md)
  - [EOS 推理提供方](providers_cn.md)
  - [EOS 运行时](runtime.md)
  - [EOS 节点 SDK 运行时](sdk_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing]: <../../contributing_cn.md>
[doc:design]: <../README_cn.md>
[doc:design.eos.dispatcher]: <dispatcher_cn.md>
[doc:design.eos.gateway]: <gateway_cn.md>
[doc:design.eos.hardware]: <hardware_cn.md>
[doc:design.eos.pools]: <pools_cn.md>
[doc:design.eos.providers]: <providers_cn.md>
[doc:design.eos.runtime]: <runtime.md>
[doc:design.eos.sdk]: <sdk_cn.md>
[doc:eos.first-use]: <../../start/eos_cn.md>
[doc:nodes.eos]: <../../node/eos/README_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:system.overview]: <../../architecture_cn.md>
[doc:system.overview.eos]: <../../architecture_cn.md#doc-system-overview-eos>
<!-- doc-links:end -->
