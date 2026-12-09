# R03 准入夹具

**状态：** R03 通过经评审的 EOS 与 IsOS 所有者合并及合并后全新主目录重放；本夹具仍是 EOS 聚焦证据。R05/R06 与 M3 总验收另行进行。参见[开发证据][doc:contributing.verify-the-changed-boundary]。 [English][doc:tests.fixtures.r03-admission-revision:en] · [gRPC 所有者契约][doc:interfaces.server.eos.grpc-r03-governed-actuator-admission-target-contract] · [硬件边界][doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary] · [设计][doc:design.eos.dispatcher]

**状态：设计用例已冻结；R03 已验收：** `cases.json` 保留 25 个编号，覆盖受管理修订来源、角色授权、精确 binding、假时钟新鲜度与期限、持久重放、停止恢复、操作所有权及当前各私有 socket 绕过入口。每行标明最低证据类别。[开发证据][doc:contributing.verify-the-changed-boundary]列出可复现的重放步骤和验证命令；修改预期结果仍须更新所有者契约并再次独立设计评审。运行 `python3 tests/fixtures/r03_admission_revision/check_cases.py` 校验表格与契约锚点。经评审的 EOS 与 IsOS 实现已经合并，合并后全新主目录 mock 底盘重放验收授权签发、启动交付及受治理的 gRPC 行为；输出位于 IsOS 主检出目录的 `data/test/20261102-r03-cross-repo/post-merge-primary.log`。R05/R06 仍负责 package hardware 物理隔离与停止/回收证明。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [贡献指南][doc:contributing]
<!-- doc-reading:end -->

<!-- doc-links:start -->
[doc:contributing]: <../../../docs_cn/contributing_cn.md>
[doc:contributing.verify-the-changed-boundary]: <../../../docs_cn/contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:design.eos.dispatcher]: <../../../docs_cn/specs/core/eos/dispatcher_cn.md>
[doc:interfaces.server.eos.grpc-r03-governed-actuator-admission-target-contract]: <../../../docs_cn/api/server/eos_cn.md#doc-interfaces-server-eos-grpc-r03-governed-actuator-admission-target-contract>
[doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary]: <../../../docs_cn/specs/node/eos/hardware/mock_cn.md#doc-nodes-eos-hardware-eos-mock-arm-hardware-boundary>
[doc:project]: <../../../README_cn.md>
[doc:tests.fixtures.r03-admission-revision:en]: <README.md>
<!-- doc-links:end -->
