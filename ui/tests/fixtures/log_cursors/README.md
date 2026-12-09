# P07 IsosUI log cursor fixtures

[中文][doc:ui.tests.fixtures.log-cursors:zh] · [UI contract][doc:interfaces.server.isos.logcursors] · [Design][doc:design.isos.ui.webui]

`cases.json` freezes 30 UI state and service-boundary cases. `check_log_cursors.py` validates stable IDs, bounds, exact P07 query/response names, required safety assertions and English/Chinese documentation links. These fixtures specify target behavior, not implemented UI. Implementation tests should turn every case into a reducer or stub HTTP replay, including an actual IsOS rotation and collector recovery replay. Save complete output under ignored `data/test/<run-id>/`.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Log aggregation design][doc:design.isos.logger]
<!-- doc-reading:end -->

<!-- doc-links:start -->
[doc:design.isos.logger]: <../../../../docs/specs/core/isos/logs.md>
[doc:design.isos.ui.webui]: <../../../../docs/specs/core/isos/workbench.md>
[doc:interfaces.server.isos.logcursors]: <../../../../docs/api/server/isos.md#doc-interfaces-server-isos-logcursors>
[doc:project]: <../../../../README.md>
[doc:ui.tests.fixtures.log-cursors:zh]: <README_cn.md>
<!-- doc-links:end -->
