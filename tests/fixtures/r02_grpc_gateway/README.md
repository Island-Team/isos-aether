# R02 gRPC gateway cases

[中文][doc:tests.fixtures.r02-grpc-gateway:zh] · [Owner contract][doc:interfaces.server.eos.grpc-r02-frozen-rust-subset] · [Design][doc:design.eos.gateway]

`cases.json` specifies 35 gateway success, rejection, stop, and recovery boundaries. The checker validates case structure; the Rust unit and integration suites supply behavior evidence. The cases cover durable Dispatcher command identity, journal recovery, movement admission, health watches, controlled and emergency stop, and result bounds.

Run `python3 tests/fixtures/r02_grpc_gateway/check_cases.py` and the focused Rust tests listed in the [development checks][doc:contributing.verify-the-changed-boundary]. Save complete output under ignored `data/test/<run-id>/`.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Contributing][doc:contributing]
<!-- doc-reading:end -->

<!-- doc-links:start -->
[doc:contributing]: <../../../docs/contributing.md>
[doc:contributing.verify-the-changed-boundary]: <../../../docs/contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:design.eos.gateway]: <../../../docs/specs/core/eos/gateway.md>
[doc:interfaces.server.eos.grpc-r02-frozen-rust-subset]: <../../../docs/api/server/eos.md#doc-interfaces-server-eos-grpc-r02-frozen-rust-subset>
[doc:project]: <../../../README.md>
[doc:tests.fixtures.r02-grpc-gateway:zh]: <README_cn.md>
<!-- doc-links:end -->
