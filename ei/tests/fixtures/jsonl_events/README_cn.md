# EI P06 事件夹具

[English][doc:ei.tests.fixtures.jsonl-events:en] · [归属接口][doc:interfaces.server.ei.ei-local-diagnostics] · [设计][doc:design.ei.runtime.runtime.event-mapping-and-durable-recovery]

`ei-role-policy.json` 是 20 个 EI 事件码、固定消息、级别（含按结果及停止状态变化的级别）、节点规则及类型化字段／枚举域的规范机器清单。EI 使用此审核目录写入本地生命周期 JSONL；IsOS 读取文件，不使用 stderr 事件传输。`cases.json` 命名 50 个成功、拒绝、抑制和故障案例，包括 `ei_stopped` 四种状态／级别组合，供实现测试使用。`python3 tests/fixtures/jsonl_events/check_cases.py` 验证目录及代表性 ID、角色、字段和字节边界。检查器是设计证据，不是运行时发射器测试。

实现时用假时钟、stub EOS 收据、隔离的本地核心 JSONL 逐案回放。然后在 IsOS 下选择真实 EI 子进程，检查 `data/ei/log/<deployment>/ei.jsonl` 中已接纳的事件，验证首个故障和终结事件，并证明本地日志写入失败时所有者控制仍持续。EI 不能安全发出事件之前的启动故障由 IsOS 监督记录。完整输出保存在忽略的 `data/test/<run-id>/`，命令和结果汇总在设计页。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [日志聚合设计][doc:design.isos.logger]
<!-- doc-reading:end -->

<!-- doc-links:start -->
[doc:design.ei.runtime.runtime.event-mapping-and-durable-recovery]: <../../../../docs_cn/specs/core/ei/supervision_cn.md#doc-design-ei-runtime-runtime-event-mapping-and-durable-recovery>
[doc:design.isos.logger]: <../../../../docs_cn/specs/core/isos/logs_cn.md>
[doc:ei.tests.fixtures.jsonl-events:en]: <README.md>
[doc:interfaces.server.ei.ei-local-diagnostics]: <../../../../docs_cn/api/server/ei_cn.md#doc-interfaces-server-ei-ei-local-diagnostics>
[doc:project]: <../../../../README_cn.md>
<!-- doc-links:end -->
