# R02 gRPC 网关用例

[English][doc:tests.fixtures.r02-grpc-gateway:en] · [所有者契约][doc:interfaces.server.eos.grpc-r02-frozen-rust-subset] · [设计][doc:design.eos.gateway]

`cases.json` 定义 35 条网关成功、拒绝、停止和恢复边界。检查器验证用例结构；Rust 单元和集成测试提供行为证据。用例覆盖 Dispatcher 命令的持久身份、journal 恢复、运动准入、健康 watch、受控和紧急停止以及结果上限。

运行 `python3 tests/fixtures/r02_grpc_gateway/check_cases.py` 和[开发检查][doc:contributing.verify-the-changed-boundary]所列的聚焦 Rust 测试。完整输出保存在忽略的 `data/test/<run-id>/` 下。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [贡献指南][doc:contributing]
<!-- doc-reading:end -->

<!-- doc-links:start -->
[doc:contributing]: <../../../docs_cn/contributing_cn.md>
[doc:contributing.verify-the-changed-boundary]: <../../../docs_cn/contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:design.eos.gateway]: <../../../docs_cn/specs/core/eos/gateway_cn.md>
[doc:interfaces.server.eos.grpc-r02-frozen-rust-subset]: <../../../docs_cn/api/server/eos_cn.md#doc-interfaces-server-eos-grpc-r02-frozen-rust-subset>
[doc:project]: <../../../README_cn.md>
[doc:tests.fixtures.r02-grpc-gateway:en]: <README.md>
<!-- doc-links:end -->
