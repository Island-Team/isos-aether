# Execute

<a id="bridge-command-translation"></a>

[中文][doc:nodes.ei.bridge.command:zh] | [EI Mission][doc:nodes.ei.mission] > Execute | [Declaration](../../../../../ei/node/mission/command/execute/__init__.py)

`ei.mission.command.execute@v0.2` validates one selected Plan step and awaits its correlated Dispatcher result.

| Port | Direction | Datatype | Use |
| --- | --- | --- | --- |
| `next` | Action request | `mission_event@v0.1` | Accept one step through `execute_step`. |
| `result` | Action result | `mission_event@v0.1` | Return the correlated step outcome to Plan. |
| `snapshot` | Input, one source, Unix socket | `robot_snapshot@v0.1` | Connect the selected EOS status snapshot. |
| `step` | Output, Unix socket | `robot_step@v0.1` | Connect to the one selected EOS remote Dispatcher `step` input. |
| `current` | Output | `mission_event@v0.1` | Publish the current result to Memory. |

Execute uses the `applied_robot_profile_v1` dependency to match generated actions to the exact saved Dispatcher and snapshot source. It compares each control with the current EOS snapshot, checks observation prerequisites, validates arguments against the registered datatype and any legacy policy, and enforces distinct hardware targets within the complete step. EOS validates the typed batch and owns release. The EOS step carrier admits 1–16 actions and at most 32,768 encoded bytes. [Dispatcher parts][doc:nodes.eos.dispatcher]

Each step is a parallel group. EOS checks the complete batch for conflicting parts before releasing actions concurrently. The recorded request order identifies actions for inspection. Hardware determines the physical start times. Execute publishes resolved action details before dispatch and retains available receipts and per-action outcomes when a step is rejected or effect verification fails.

Execute reads the matching `robot_step_receipt@v0.1` through the owner session. A completed receipt reports command completion. With effect verification enabled and adapter-declared checks for every action, Execute also waits for fresh matching measurements. Results identify completion, rejection or uncertainty and report whether effects were verified. An uncertain release blocks further submissions from this Execute instance until Stop. Mission can continue observing and recording outcomes. Stop fences subsequent submissions and results. EOS owns physical Stop. [Robot profile][doc:design.isos.robot-profile]

## Settings

**`ei.mission.command.execute@v0.2`**

<!-- ei-node:ei.mission.command.execute@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |
| `task_verify_effects` | boolean | `true` | false | — |
| `task_verification_seconds` | number | `5` | false | 0.1..60 |
| `observation_timeout_seconds` | number | `5` | false | 0.1..60 |
| `max_snapshot_age_ms` | integer | `5000` | false | 1..60000 |
| `stop_timeout_seconds` | number | `3` | false | 0.1..30 |
| `feedback_timeout_seconds` | number | `90` | false | 0.1..600 |
| `poll_interval_seconds` | number | `0.05` | false | 0.01..1 |

<!-- ei-node:ei.mission.command.execute@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:design.isos.robot-profile]: <../../../core/isos/robot-profile.md>
[doc:nodes.ei.bridge.command:zh]: <../../../../../docs_cn/specs/node/ei/mission/command_cn.md>
[doc:nodes.ei.mission]: <../mission.md>
[doc:nodes.eos.dispatcher]: <../../eos/dispatcher/parts.md#doc-nodes-eos-dispatcher>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
<!-- doc-links:end -->
