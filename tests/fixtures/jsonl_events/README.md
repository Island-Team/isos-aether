# P06 EOS event design fixtures

[中文][doc:tests.fixtures.jsonl-events:zh] | [Log aggregation design][doc:design.isos.logger] > P06 EOS event design fixtures

[owner contract][doc:interfaces.server.eos.eos-local-jsonl-log-contract] · [runtime design][doc:design.eos.dispatcher.eos-local-logs]

These fixtures give EOS a fixed set of event records for checking the common JSONL envelope and event fields.

`examples.jsonl` contains the three exact bilingual contract examples. `check_events.py` checks their UTF-8 JSONL envelope, field bounds, package digests, shared documentation links, English/Chinese equality and thirteen malformed variations. `cases.json` freezes 27 implementation and boundary replay cases by stable ID, mutation and expected result. The Rust producer is exercised by `cargo test -p aether-lib`, `cargo test -p aether-runtime --test events`.

The EOS tests capture stderr from all three persistent binaries, preserve runtime stdout ready, and launch a stub package hardware child to check startup, backend loss and stop-before-reap. Pair the IsOS P06 capture replay with the same `run_id`, and verify that a package/Apply failure before spawn has only the IsOS manager-session ID. Inspect parsed fields as well as raw bytes for secret, prompt, frame, argument, path and child-output leaks. `eos_ready` is a local runtime transition; IsOS status is the deployment-readiness authority.

Run `python3 tests/fixtures/jsonl_events/check_events.py` from the repository root. Keep full implementation test output in ignored `data/test/<run-id>/`.

`browser_result_cases.json` freezes the Q01 EOS bridge producer boundaries, including the deterministic 128-byte UTF-8 token, response mismatch, repeat suppression, bounded cache and sink failure. The bridge's Rust unit and private-runtime stub tests exercise these cases; IsOS selected-child admission and P07 replay have separate owner evidence.

<!-- doc-links:start -->
[doc:design.eos.dispatcher.eos-local-logs]: <../../../docs/specs/core/eos/dispatcher.md#doc-design-eos-dispatcher-eos-local-logs>
[doc:design.isos.logger]: <../../../docs/specs/core/isos/logs.md>
[doc:interfaces.server.eos.eos-local-jsonl-log-contract]: <../../../docs/api/server/eos.md#doc-interfaces-server-eos-eos-local-jsonl-log-contract>
[doc:tests.fixtures.jsonl-events:zh]: <README_cn.md>
<!-- doc-links:end -->
