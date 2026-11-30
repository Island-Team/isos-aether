# API 阅读入口

需要扩展或客户端接口时，从[仓库介绍][doc:project]继续阅读本页。按开发目标选择契约：SDK 定义软件包和节点如何加入平台；服务器接口定义客户端如何与归属方通信；共享类型定义两者使用的载荷含义。先读对应任务的概览，再查具体字段和协议。

新增设备或规划器时，从 [SDK][doc:sdk]开始；开发控制应用或集成客户端时，从[服务器接口][doc:interfaces.servers]开始。契约引用复用载荷时，再沿链接查阅[共享类型][doc:types]，由类型参考统一定义字段。

[SDK][doc:sdk]是包作者主入口：支持的实现、注册、生命周期、端口、模式与兼容性。[服务端][doc:interfaces.servers]解释 IsOS/EI/EOS 协作并链接线协议。[类型][doc:types]索引共享载荷定义。这些契约分别拥有独立版本身份。

具体仓库内置节点位于 [node][doc:nodes]，实现算法位于 [core][doc:design]。扩展系统时先读 [SDK][doc:sdk]，再沿内部链接查精确细节。

[English][doc:interfaces:en]

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [文档地图][doc:docs]

**深入阅读：**

- [服务器接口][doc:interfaces.servers]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：api</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README_cn.md)
- 同级文档：
  - [软件包与扩展 SDK](sdk_cn.md)
  - [服务器接口](server_cn.md)
  - [共享数据类型](type_cn.md)
- 下级目录：
  - [sdk/](sdk/)
  - [server/](server/)
  - [type/](type/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design]: <../core/README_cn.md>
[doc:docs]: <../README_cn.md>
[doc:interfaces.servers]: <server_cn.md>
[doc:interfaces:en]: <../../docs/api/README.md>
[doc:nodes]: <../node/README_cn.md>
[doc:project]: <../../README_cn.md>
[doc:sdk]: <sdk_cn.md>
[doc:types]: <type_cn.md>
<!-- doc-links:end -->
