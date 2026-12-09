# 服务器接口

[架构][doc:system.overview] · [SDK][doc:sdk] · [共享类型][doc:types] · [English][doc:interfaces.servers:en]

| 服务器 | 客户端及传输 | 契约 |
| --- | --- | --- |
| [IsOS][doc:interfaces.server.isos] | Web／TUI／CLI 使用本地 HTTP／WebSocket，私有管理器 IPC | 图、目录、包、部署控制、所有者交接、状态、日志及监控 |
| [EI][doc:interfaces.server.ei] | 私有所有者 Unix HTTP，北向 WebSocket | 配置、生命周期、节点交付、操作员输入、任务及快照 |
| [EOS][doc:interfaces.server.eos] | 私有所有者 HTTP、资源／服务交换及兼容传输 | 配置、命令准入、结果、观测及 Stop |

<a id="identity-admission-and-failure"></a>
**身份与准入：** 遵循接收服务器规定的公开或所有者局部路径形式及传输检查。[图命名][doc:sdk.node.namespaces]定义身份，[架构][doc:system.overview]定义协作。共享载荷不建立可执行路由。

<a id="doc-interfaces-servers-versions-and-compatibility"></a><a id="versions-and-compatibility"></a>
**兼容性：** 各接口说明接受的协议与能力要求。[版本身份][doc:versions.current-version-identities]相互独立，产品升级不会选择新包固定版本或隐式迁移保存图。

<a id="doc-interfaces-servers-owner-node-debugging"></a>

[部署与数据追踪架构][doc:system.overview.time-trace]说明如何通过所有者契约关联部署、图端点和发布。

## 共享归属方节点调试

私有归属方接收 POST /v1/debug-read 和 POST /v1/debug-pub，请求包含数值 schema_version:1、自身 core、匹配的 op、精确 run_id/revision、归属方本地 node、注册 port、after_sequence 和 payload。IsOS 选择归属方；路径形式由各归属方接口定义。这些不是浏览器路由。[IsOS 调试契约][doc:interfaces.server.isos.post-apiisosv1nodesdebug]拥有公共字段和回复定义；[实例允许列表][doc:sdk.node.debug-input-admission]拥有发布准入定义。运行时读取已有保留发布，或接纳正常类型化软件输入；不能直接向硬件及 Dispatcher 输入调试发布。Stop 和过期身份拒绝；输出不可用或不受支持时明确报告，不伪造空观测。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [API 阅读入口][doc:interfaces]

**深入阅读：**

- [已验证软件包准入][doc:sdk.package.verification]
- [EI 服务端接口][doc:interfaces.server.ei]
- [EOS 服务端接口][doc:interfaces.server.eos]
- [IsOS 服务端接口][doc:interfaces.server.isos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：api</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README_cn.md)
- 同级文档：
  - [节点编写概览](node_cn.md)
  - [软件包编写与注册契约](package_cn.md)
  - [数据类型接口](type_cn.md)
- 下级目录：
  - [node/](node/)
  - [package/](package/)
  - [server/](server/)
  - [type/](type/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:interfaces]: <../api_cn.md>
[doc:interfaces.server.ei]: <server/ei_cn.md>
[doc:interfaces.server.eos]: <server/eos_cn.md>
[doc:interfaces.server.isos]: <server/isos_cn.md>
[doc:interfaces.server.isos.post-apiisosv1nodesdebug]: <server/isos_cn.md#doc-interfaces-server-isos-post-apiisosv1nodesdebug>
[doc:interfaces.servers:en]: <../../docs/api/server.md>
[doc:project]: <../../README_cn.md>
[doc:sdk]: <node/authoring_cn.md>
[doc:sdk.node.debug-input-admission]: <node/registry-and-inspection_cn.md#doc-sdk-node-debug-input-admission>
[doc:sdk.node.namespaces]: <node/declaration_cn.md#doc-sdk-node-namespaces>
[doc:sdk.package.verification]: <server/package-admission_cn.md>
[doc:system.overview]: <../architecture_cn.md>
[doc:system.overview.time-trace]: <../architecture_cn.md#doc-system-overview-time-trace>
[doc:types]: <type_cn.md>
[doc:versions.current-version-identities]: <../changelog_cn.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
