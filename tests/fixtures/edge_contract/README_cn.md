# 连线契约夹具

[English][doc:tests.fixtures.edge-contract:en]

JSON 夹具用于验证 EOS 对 IsOS 所拥有的 0.2.0 图格式及唯一 isos 核心的读取。测试在内存中复制夹具，检查类型化输入、传输、基数、QoS、命令准入和环路。图夹具不授予运行时命令路由。

| 夹具 | 契约 |
| --- | --- |
| valid_evidence.json | 用于类型化图验证的相机和原语声明。 |
| valid_bindings.json | 固定的底盘和机械臂各有一个与 Dispatcher 准入一致的原语绑定。 |

变异测试对无效的数据类型、传输、基数、QoS、命令来源和环路报告精确的图指针。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [贡献指南][doc:contributing]
<!-- doc-reading:end -->

<!-- doc-links:start -->
[doc:contributing]: <../../../docs_cn/contributing_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:tests.fixtures.edge-contract:en]: <README.md>
<!-- doc-links:end -->
