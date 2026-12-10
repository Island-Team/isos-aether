# R07 UI browser result design cases

[中文][doc:ui.tests.fixtures.browser-results:zh] | [Contributing][doc:contributing] > R07 UI browser result design cases

[UI contract][doc:interfaces.server.isos.browser-command-forwarding] · [Design][doc:design.isos.ui.webui]

These cases describe how the Workbench sends typed requests and displays results that the owner authorizes.

`cases.json` freezes 46 design cases for the IsosUI projection of EOS's R07 typed send and authorized browser result routes. `send` cases assert one operator-clicked active-binding `primitive_typed` body with exact graph target and payload length; `request` cases assert the result read has exactly `op`, `command_id` and `active_revision`; `owner_result` cases cover the six exact EOS statuses; `fence` cases separate an old run or revision from a current command; `owner_error`, `transport` and `protocol` cases keep missing evidence visibly unavailable. `log_link` cases require an owner-provided valid correlation ID before filtering, and Stop cases require independent IsOS deployment Stop during an EOS outage. This fixture is design evidence, not an implementation test.

Run `python3 tests/fixtures/browser_results/check.py` from the repository root. Implementation tests must exercise the same cases with stub IsOS/EOS services, the two UI bundles and a real cross-owner first-use replay before R07 or U04 is closed.

<!-- doc-links:start -->
[doc:contributing]: <../../../../docs/contributing.md>
[doc:design.isos.ui.webui]: <../../../../docs/specs/core/isos/workbench.md>
[doc:interfaces.server.isos.browser-command-forwarding]: <../../../../docs/api/server/isos.md#doc-interfaces-server-isos-browser-command-forwarding>
[doc:ui.tests.fixtures.browser-results:zh]: <README_cn.md>
<!-- doc-links:end -->
