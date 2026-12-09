# P07 当前运行日志游标固定样例

[English][doc:crates.isos.tests.fixtures.log-cursors:en] · [归属接口][doc:interfaces.server.isos.managerlogcursors] · [设计][doc:design.isos]

cases.json 固定显式启用的端点、响应键、范围和锚点字段、筛选顺序、诊断顺序、边界，以及 22 个正反线协议用例和 12 个可执行状态场景。密钥轮换保留经独立证明的上一次运行，同时拒绝旧令牌，并将锚点及收集器连续性标为不可用。将 r812 篡改为 r999 的范围必须封闭失败。check_cases.py 通过 python3 tests/fixtures/log_cursors/check_cases.py 对状态场景执行参考准入／范围选择器并检查线协议夹具一致性；这是契约证据，不是运行时测试。实现测试必须驱动真实 LogStore／HTTP／CLI 路径，对比可观察的页面及状态。查询中的 lc1.* 值是场景标识，不是序列化令牌。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [日志聚合设计][doc:design.isos.logger]
<!-- doc-reading:end -->

<!-- doc-links:start -->
[doc:crates.isos.tests.fixtures.log-cursors:en]: <README.md>
[doc:design.isos]: <../../../../../docs_cn/specs/core/isos_cn.md>
[doc:design.isos.logger]: <../../../../../docs_cn/specs/core/isos/logs_cn.md>
[doc:interfaces.server.isos.managerlogcursors]: <../../../../../docs_cn/api/server/isos_cn.md#doc-interfaces-server-isos-managerlogcursors>
[doc:project]: <../../../../../README_cn.md>
<!-- doc-links:end -->
