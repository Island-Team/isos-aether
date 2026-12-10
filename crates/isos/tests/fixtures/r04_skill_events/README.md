# R04 selected EOS skill events — design fixtures

[中文][doc:crates.isos.tests.fixtures.r04-skill-events:zh] | [Contributing][doc:contributing] > R04 selected EOS skill events — design fixtures

[IsOS event owner contract][doc:interfaces.server.isos.local-core-log-contract] · [Cursor owner contract][doc:interfaces.server.isos.logcursors] · [EOS owner contract][doc:interfaces.server.eos.eos-local-jsonl-log-contract]

These cases define which EOS skill events can enter the selected run’s logs and how log readers resume from a cursor.

`cases.json` pins EOS SkillService `192fbfa6fbed1e9b6a20dd8dc95501625b02d081` and freezes 31 selected-child accept/reject cases plus ten P07 cursor scenarios. `python3 tests/fixtures/r04_skill_events/check_cases.py` checks fixture shape and a reference owner-policy validator; it does **not** run IsOS. The implementation tests exercise the selected EOS runtime branch and keep old P06 policy cases passing.

Positive cases include queued, running, completed, a selected `0..1` version with an empty dot segment, failed with an unknown physical outcome, failed with an unreaped worker, and the fixed stop failure. The empty-segment case records current P01/EOS producer compatibility while the separate pre-stop grammar gate remains open. The selected skill pin includes build metadata; neither a package hardware-only package field validator nor a lowercase-only version rule applies to it. Negative cases reject bridge/EI spoofing, wrong run, node claim, message/level/stage/reason mismatch, arbitrary `worker.*` suffix, internal error code, missing or extra fields, incorrect types, invalid pin and execution ID, raw PID spoofing, stop-field drift, shared suppression and an unknown guest event code. The selected EOS role, not a graph or child capability claim, is the only source of authority.

For the cursor scenarios, submit each accepted raw event through a real selected EOS child pipe and confirm the exact sanitized record appears in both `events/eos.jsonl` and `events.jsonl` with IsOS's observed PID. A rejected event appears in neither. Use a run whose first eligible record is a skill failure; queued/running records leave the anchor pending. Query `view=current` both unfiltered and with an excluding source or correlation filter: the anchor remains the failure. A later accepted event with the same code must appear as a separate position after the anchor. Cross a retained backup with the old cursor (`rotated:true`, no loss), then expire the segment (`log_cursor_expired`, sealed anchor retained). Inject an intake/write gap, report the known count or null, and retain the final run after Stop. Use status for live readiness. Save the full replay and log-rotation output under ignored `data/test/<run-id>/`.

The selected-skill P01 pin limit (96-byte package ID, 64-byte version and owner grammar) must also be enforced in IsOS candidate preflight before an active deployment is stopped. That preflight is a separate remaining implementation gate. EOS worker reap and R06 physical stop ordering require their own evidence; a log line never proves an actuator stopped.

<!-- doc-links:start -->
[doc:contributing]: <../../../../../docs/contributing.md>
[doc:crates.isos.tests.fixtures.r04-skill-events:zh]: <README_cn.md>
[doc:interfaces.server.eos.eos-local-jsonl-log-contract]: <../../../../../docs/api/server/eos.md#doc-interfaces-server-eos-eos-local-jsonl-log-contract>
[doc:interfaces.server.isos.local-core-log-contract]: <../../../../../docs/api/server/isos.md#doc-interfaces-server-isos-local-core-log-contract>
[doc:interfaces.server.isos.logcursors]: <../../../../../docs/api/server/isos.md#doc-interfaces-server-isos-logcursors>
<!-- doc-links:end -->
