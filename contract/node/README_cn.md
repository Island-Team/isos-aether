# IsOS 节点契约源码

[English][doc:contract.node:en] · [节点配置与注册][doc:sdk.node] · [原生 ABI][doc:sdk.native]

本目录保存编写的节点类型与实例模式，以及 Linux 进程内 ABI 头文件。公开含义、准入和兼容性由所属接口页定义。

saved-node-instance.schema.json 描述保存扁平图 0.2.1（及此前开发格式 0.3.0/0.3.1）使用的节点值，规范映射键提供实例 ID。node-instance.schema.json 描述归一化后的归属方实例，为现有 0.2.1 归属方投影保留 id。

后继 node-instance.v2.schema.json 和 saved-node-instance.v2.schema.json 添加可选的显式调试输入准入。原有实例模式保持固定不变。[节点契约][doc:sdk.node.debug-input-admission]拥有选项含义；图格式仍独立版本化。

`datatype-registry-v1.fixture.json` 保存[数据类型注册契约][doc:sdk.node.unified-datatype-registration]的跨 SDK 一致性测试向量。

端点声明使用 `node-type.v2.schema.json`，实例端点准入使用 `node-instance.v3.schema.json` 和 `saved-node-instance.v3.schema.json`。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [契约源码][doc:contracts.resources]
<!-- doc-reading:end -->

<!-- doc-links:start -->
[doc:contract.node:en]: <README.md>
[doc:contracts.resources]: <../README_cn.md>
[doc:project]: <../../README_cn.md>
[doc:sdk.native]: <../../docs_cn/api/node/native_cn.md>
[doc:sdk.node]: <../../docs_cn/api/node_cn.md>
[doc:sdk.node.debug-input-admission]: <../../docs_cn/api/node/registry-and-inspection_cn.md#doc-sdk-node-debug-input-admission>
[doc:sdk.node.unified-datatype-registration]: <../../docs_cn/api/type/descriptors_cn.md#doc-sdk-node-unified-datatype-registration>
<!-- doc-links:end -->
