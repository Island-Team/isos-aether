# P07 IsosUI 日志游标夹具

[English][doc:ui.tests.fixtures.log-cursors:en] | [日志聚合设计][doc:design.isos.logger] > P07 IsosUI 日志游标夹具

[UI 契约][doc:interfaces.server.isos.logcursors] · [设计][doc:design.isos.ui.webui]

这些用例说明工作台日志视图如何使选择和游标与服务响应保持一致。

`cases.json` 冻结 30 个 UI 状态与服务边界用例。`check_log_cursors.py` 校验稳定 ID、上限、精确 P07 查询／响应字段、必要安全断言和中英文文档链接。这些夹具规定目标行为，不表示 UI 已实现。实现测试应将每个用例转为规约器或桩 HTTP 重放，并包含实际 IsOS 轮转及收集器恢复重放。完整输出保存在忽略的 `data/test/<run-id>/`。

<!-- doc-links:start -->
[doc:design.isos.logger]: <../../../../docs_cn/specs/core/isos/logs_cn.md>
[doc:design.isos.ui.webui]: <../../../../docs_cn/specs/core/isos/workbench_cn.md>
[doc:interfaces.server.isos.logcursors]: <../../../../docs_cn/api/server/isos_cn.md#doc-interfaces-server-isos-logcursors>
[doc:ui.tests.fixtures.log-cursors:en]: <README.md>
<!-- doc-links:end -->
