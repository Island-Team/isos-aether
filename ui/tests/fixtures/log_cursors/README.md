# P07 IsosUI log cursor fixtures

[中文][doc:ui.tests.fixtures.log-cursors:zh] | [Log aggregation design][doc:design.isos.logger] > P07 IsosUI log cursor fixtures

[UI contract][doc:interfaces.server.isos.logcursors] · [Design][doc:design.isos.ui.webui]

These cases describe how the Workbench log view keeps its selection and cursor aligned with the service response.

`cases.json` freezes 30 UI state and service-boundary cases. `check_log_cursors.py` validates stable IDs, bounds, exact P07 query/response names, required safety assertions and English/Chinese documentation links. These fixtures specify target behavior, not implemented UI. Implementation tests should turn every case into a reducer or stub HTTP replay, including an actual IsOS rotation and collector recovery replay. Save complete output under ignored `data/test/<run-id>/`.

<!-- doc-links:start -->
[doc:design.isos.logger]: <../../../../docs/specs/core/isos/logs.md>
[doc:design.isos.ui.webui]: <../../../../docs/specs/core/isos/workbench.md>
[doc:interfaces.server.isos.logcursors]: <../../../../docs/api/server/isos.md#doc-interfaces-server-isos-logcursors>
[doc:ui.tests.fixtures.log-cursors:zh]: <README_cn.md>
<!-- doc-links:end -->
