# P06 shared JSONL event fixtures

[中文][doc:crates.isos.tests.fixtures.jsonl-events:zh] · [Owner contract][doc:interfaces.server.isos.local-core-log-contract] · [Design][doc:design.isos]

`cases.json` freezes 37 success, rejection, suppression, lifecycle and reviewed-owner scenarios for IsOS P06. The case names are stable inputs for implementation tests. The fixture checker validates the case inventory and representative raw-child and stored-record wire boundaries, including the 8,064/8,065 and 8,192/8,193 byte edges. Run `python3 tests/fixtures/jsonl_events/check_cases.py`. The Rust unit and real-process tests exercise the runtime collector.

Implement each named case against `LogStore`, `Supervisor`, manager status and a selected stub child. In particular, rejected raw or normalized-overfull records increment a bounded `log_ingest_rejected` reason counter without copying the line; draining an overlong raw line must leave the next valid line readable. Bind selected `eos`, `bridge`, `config` and `ei` sources to direct-child roles, compare `run_id` with the active run, and reject raw `pid`, node member pointers, EOS claims to EI nodes, unknown child codes, and child claims to IsOS suppression codes. Manager `log_append` spoof cases keep `accepted:true` for valid nonreserved requests while checking that stored source/code/message become fixed `external_input` manager values; reserved sources still reject. EI event admission uses the reviewed 20-code A03 `ei-role-policy.json` owner catalog. Test manager-session prelaunch failure, exact package pin and verified receipt provenance, candidate/recovery run IDs, suppression, rotation and nonblocking stop. Replay real EOS and EI stderr as the final owner boundary test.

A03 pins the exact owner `ei-jsonl-role-policy-a03-v3` fixture with 20 codes, SHA-256 `d72c34573302a83dc50e916b2f858f38ad12315695a672844d7fbaa019618353`. Rust tests cover closed code/field/level admission, distinct execution rejection correlation and reason, retry after failed first append, and terminal summary order.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Log aggregation design][doc:design.isos.logger]
<!-- doc-reading:end -->

<!-- doc-links:start -->
[doc:crates.isos.tests.fixtures.jsonl-events:zh]: <README_cn.md>
[doc:design.isos]: <../../../../../docs/specs/core/isos.md>
[doc:design.isos.logger]: <../../../../../docs/specs/core/isos/logs.md>
[doc:interfaces.server.isos.local-core-log-contract]: <../../../../../docs/api/server/isos.md#doc-interfaces-server-isos-local-core-log-contract>
[doc:project]: <../../../../../README.md>
<!-- doc-links:end -->
