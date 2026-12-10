# R03 admission fixture

[中文][doc:tests.fixtures.r03-admission-revision:zh] | [Contributing][doc:contributing] > R03 admission fixture

This fixture anchors the R03 tests to a saved revision so admission can be checked against exact graph bytes.

**Status:** R03 passed reviewed EOS and IsOS owner merges plus a post-merge clean-home replay; the fixture remains focused EOS evidence. R05/R06 and M3 qualification are separate. See the [development evidence][doc:contributing.verify-the-changed-boundary]. [中文][doc:tests.fixtures.r03-admission-revision:zh] · [Owner gRPC contract][doc:interfaces.server.eos.grpc-r03-governed-actuator-admission-target-contract] · [Hardware boundary][doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary] · [Design][doc:design.eos.dispatcher]

**Status: frozen design cases; R03 qualified:** `cases.json` retains 25 IDs for managed revision provenance, role grants, exact binding, fake-clock freshness and deadlines, durable replay, stop recovery, operation ownership, and every current private-socket bypass. Each row names its minimum evidence level. The [development evidence][doc:contributing.verify-the-changed-boundary] lists reproducible replay steps and verification commands; changing an expected result still requires owner-contract and independent design review. Run `python3 tests/fixtures/r03_admission_revision/check_cases.py` to verify the table and contract anchors. Reviewed EOS and IsOS implementations merged, and the post-merge clean-home mock-base replay qualified grant issuance, launch handoff, and governed gRPC behavior; its output is in the primary IsOS checkout at `data/test/20261102-r03-cross-repo/post-merge-primary.log`. R05/R06 still own physical package hardware fencing and stop/reap proof.

<!-- doc-links:start -->
[doc:contributing]: <../../../docs/contributing.md>
[doc:contributing.verify-the-changed-boundary]: <../../../docs/contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:design.eos.dispatcher]: <../../../docs/specs/core/eos/dispatcher.md>
[doc:interfaces.server.eos.grpc-r03-governed-actuator-admission-target-contract]: <../../../docs/api/server/eos.md#doc-interfaces-server-eos-grpc-r03-governed-actuator-admission-target-contract>
[doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary]: <../../../docs/specs/node/eos/hardware/mock.md#doc-nodes-eos-hardware-eos-mock-arm-hardware-boundary>
[doc:tests.fixtures.r03-admission-revision:zh]: <README_cn.md>
<!-- doc-links:end -->
