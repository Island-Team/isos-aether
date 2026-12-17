# Graph pool guide

[中文][doc:start.graph-pool:zh] | [IsOS first use][doc:isos.first-use] > Graph pool guide

Start with the software demo to exercise the deployment lifecycle. Choose a simulator graph when you need simulated observations or commands, and configure its exact packages and services before building the node library and applying the graph.

Initialization adds missing graph files and preserves saved drafts. Workbench opens the MuJoCo demo with the [bundled canvas layout](web-ui-demo-mujoco.json). It supplies this layout when the layout file is missing and preserves saved layouts. The software and MuJoCo demos use flat graph format `0.2.2` with one robot per graph.

In the MuJoCo demo, [Environment][doc:nodes.ei.cognition.context] builds model requests from Memory, EOS pools and operator text. [Mission][doc:nodes.ei.mission] runs Python replies, Plan selects the next step, and Execute submits typed commands to EOS Dispatcher. Use the current [prompt.md](../prompt.md) as the base for custom prompts. The free camera uses a separate Vision export for the Free Camera card and an independent camera control node. Either card port may be left unwired.

| Tracked graph | Intended use | Current limitation |
| --- | --- | --- |
| [Software demo](demo.nodes.json) (formerly `demo-temp`) | Apply, Launch and Stop with the IsOS button and EI trigger. | The button activation API requires the full chain in the [Mock control fixture](../../tests/fixtures/graph/mock-control.nodes.json). |
| [MuJoCo / RoboCasa demo](demo-mujoco.nodes.json) | Uses `island/mujoco-sim@source` and a configured RoboCasa service. | Monitor discovers Chat from the separate `speak_text` and `hear_text` nodes. Configure the selected model and simulator service before Check; this configuration still requires runtime qualification. |
| [MuJoCo OpenAI workspace](demo-mujoco-openai.nodes.json) | Uses the saved MuJoCo wiring and [Workbench layout](web-ui-demo-mujoco-openai.json). | Import the graph and its paired layout. Set the model and save a private connection in Workbench before Apply. |
| [Native MuJoCo fixture](../../tests/fixtures/graph/native-mujoco.nodes.json) (formerly `demo-mujoco-native`) | The native simulator wiring is maintained in the test fixtures directory. | This fixture omits EI inference and chat. |

**MuJoCo source.** Run `isos pkg install island/mujoco-sim@source --source /absolute/isos-mujoco-sim` using the checkout for this IsOS development line. Configure `island/mujoco-sim@source` for the selected deployment. The source slot keeps the numeric package version in the verified manifest.

**Cut over a saved graph.** Compare your saved MuJoCo graph with the tracked template. Preserve local hardware, package slot, service settings, camera selections and canvas layout. Replace the retired System 2 and History nodes and the direct model-to-Execute connection with the template's Mission, Plan, Memory and Execute wiring. Include the selected robot profile node and verify the effective catalog ports. Save against the exact current draft revision, then Apply and Launch the resulting revision.

The MuJoCo demo requests arm, gripper, base and torso observations at 45 Hz through each node’s `adapter.settings.frequency_hz`. Rebuild the RoboCasa source package for 45 Hz idle simulation. Each movement command still covers 50 ms. After an arm delta, the next neutral step also spans 50 ms to preserve the settling response. The demo enables `refresh_snapshot_each_poll` and sets `poll_interval_seconds` to 0.1 on Observations. Multiple observations can share a simulation timestamp. Count distinct `sample.source_time_ns` values per device to measure new samples.

**Mission runtime.** Use the current demo or pass `--system2-model MODEL_ALIAS` to `scripts/robot_graph.py`, with optional `--model-port PORT`. The alias selects the model for token counting and inference. The shipped demo waits for a Chat order after Launch. Check Environment’s `autonomous_turns` in older saved graphs before starting. Set the continuing goal in live `config/mission.md` and use Chat for additional instructions. [EI first use][doc:ei.first-use]

<!-- doc-links:start -->
[doc:ei.first-use]: <../../docs/start/ei.md>
[doc:isos.first-use]: <../../docs/start.md>
[doc:nodes.ei.cognition.context]: <../../docs/specs/node/ei/cognition/context.md>
[doc:nodes.ei.mission]: <../../docs/specs/node/ei/mission.md>
[doc:start.graph-pool:zh]: <README_cn.md>
<!-- doc-links:end -->
