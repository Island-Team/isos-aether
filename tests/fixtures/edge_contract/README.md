# Edge contract fixtures

[中文][doc:tests.fixtures.edge-contract:zh] | [Contributing][doc:contributing] > Edge contract fixtures

These fixtures give EOS validation tests typed graph edges with different transport and admission requirements.

The JSON fixtures exercise EOS validation of IsOS-owned format `0.2.0` graphs with one `isos` core. Tests clone them in memory to check typed inputs, transport, cardinality, QoS, command admission, and cycles. The graph fixtures do not grant a runtime command route.

| Fixture | Contract |
| --- | --- |
| `valid_evidence.json` | Camera and primitive declarations used for typed graph validation. |
| `valid_bindings.json` | Pinned base and manipulator each have one matching primitive binding under Dispatcher admission. |

Mutation tests report precise graph pointers for invalid data types, transports, cardinality, QoS, command sources, and cycles.

<!-- doc-links:start -->
[doc:contributing]: <../../../docs/contributing.md>
[doc:tests.fixtures.edge-contract:zh]: <README_cn.md>
<!-- doc-links:end -->
