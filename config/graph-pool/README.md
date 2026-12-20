# Graph pool guide

[中文][doc:start.graph-pool:zh] | [IsOS first use][doc:isos.first-use] > Graph pool guide

Start with the software demo to exercise the deployment lifecycle. Choose a simulator graph when you need simulated observations or commands, and configure its exact packages and services before building the node library and applying the graph.

Initialization adds missing graph files and preserves saved drafts. Workbench opens the MuJoCo demo with the [bundled canvas layout](web-ui-demo-mujoco.json). It supplies this layout when the layout file is missing and preserves saved layouts. The software and MuJoCo demos use flat graph format `0.2.2` with one robot per graph.

In the MuJoCo demo, [Environment][doc:nodes.ei.cognition.context] builds model requests from Memory, EOS pools and operator text. [Mission][doc:nodes.ei.mission] runs Python replies, Plan selects the next step, and Execute submits typed commands to EOS Dispatcher. Use the current [prompt.md](../prompt.md) as the base for custom prompts. The free camera uses a separate Vision export for the Free Camera card and an independent camera control node. Either card port may be left unwired.

| Tracked graph | Intended use | Current limitation |
| --- | --- | --- |
| [Software demo](demo.nodes.json) (formerly `demo-temp`) | Apply, Launch and Stop with the IsOS button and EI trigger. | The button activation API requires the full chain in the [Mock control fixture](../../tests/fixtures/graph/mock-control.nodes.json). |
| [MuJoCo / RoboCasa demo](demo-mujoco.nodes.json) | Uses OpenAI inference, `island/mujoco-sim@source` and a configured RoboCasa service. | Monitor discovers Chat from the separate `speak_text` and `hear_text` nodes. Set the model and save a private OpenAI connection in Workbench, then configure the simulator service before Check; this configuration still requires runtime qualification. |
| [MuJoCo Llama workspace](demo-mujoco-llama.nodes.json) | Uses local Llama inference and its [Workbench layout](web-ui-demo-mujoco-llama.json). | Import the graph and paired layout when using a local Llama server. |
| [Native MuJoCo fixture](../../tests/fixtures/graph/native-mujoco.nodes.json) (formerly `demo-mujoco-native`) | The native simulator wiring is maintained in the test fixtures directory. | This fixture omits EI inference and chat. |

**MuJoCo source.** Run `isos pkg install island/mujoco-sim@source --source /absolute/isos-mujoco-sim` using the checkout for this IsOS development line. Configure `island/mujoco-sim@source` for the selected deployment. The source slot keeps the numeric package version in the verified manifest.

**Cut over a saved graph.** Compare your saved MuJoCo graph with the tracked template. Preserve local hardware, package slot, service settings, camera selections and canvas layout. Replace the retired System 2 and History nodes and the direct model-to-Execute connection with the template's Mission, Plan, Memory and Execute wiring. Include the selected robot profile node and verify the effective catalog ports. Save against the exact current draft revision, then Apply and Launch the resulting revision.

The OpenAI demo requests arm, gripper, base and torso observations at 10 Hz through each hardware node’s `adapter.settings.frequency_hz`. The Llama workspace requests 45 Hz and enables `refresh_snapshot_each_poll` with `poll_interval_seconds` set to 0.1. Each movement command still covers 50 ms. After an arm delta, the next neutral step also spans 50 ms to preserve the settling response. Multiple observations can share a simulation timestamp. Count distinct `sample.source_time_ns` values per device to measure new samples.

## Hardware and scheduling settings

The demo's limits are explicit in its selected hardware nodes and pool bindings. The generic IsOS source scheduling ceiling is 1000 Hz. The installed hardware package defines the supported settings and device ranges. For the selected MuJoCo source package, the camera setting accepts 1–60 Hz (default 30 Hz), while the graph declares a 30 Hz observation bound. A pool resource may declare its own positive finite processing rate up to 1000 Hz. See [EOS adapter registration][doc:sdk.eos.hardware], [Pool SDK][doc:sdk.eos.pools] and [Dispatcher admission][doc:design.eos.dispatcher] for the owning contracts.

| Setting | OpenAI demo value |
| --- | --- |
| Body source cadence (arm, gripper, base, torso) | 10 Hz in `adapter.settings.frequency_hz`; observation declaration 50 Hz |
| Camera capture and observation | 30 Hz in `settings.capture_frequency_hz` and `observation.max_rate_hz`; 1280 × 720, JPEG quality 80 |
| Observation payload bounds | Body 65,536 bytes; camera 4,194,304 bytes |
| Hardware health timing | 100 ms poll interval; stale after 500 ms |
| Base movement | Linear speed 1 m/s, angular speed 1.5 rad/s, maximum lease 1000 ms |
| Arm and torso movement | Normalized axes from −1 to 1, maximum lease 1000 ms |
| Gripper movement | Binary command |
| Pool resource freshness | Maximum age 5000 ms; no explicit consumer rate cap |

The normalized and twist command schemas also specify the model-facing arguments, including a minimum lease of 50 ms. The adapter owns physical scaling and controller limits. Virtual camera control has its own [session and 30 Hz admission rule][doc:interfaces.server.isos.post-apiisosv1visioncontrol]; this is separate from camera capture.

**Mission runtime.** Use the current demo or pass `--system2-model MODEL_ALIAS` to `scripts/robot_graph.py`, with optional `--model-port PORT`. The alias selects the model for token counting and inference. The shipped demo waits for a Chat order after Launch. Check Environment’s `autonomous_turns` in older saved graphs before starting. Set the continuing goal in live `config/mission.md` and use Chat for additional instructions. [EI first use][doc:ei.first-use]

<!-- doc-links:start -->
[doc:design.eos.dispatcher]: <../../docs/specs/core/eos/dispatcher.md>
[doc:ei.first-use]: <../../docs/start/ei.md>
[doc:interfaces.server.isos.post-apiisosv1visioncontrol]: <../../docs/api/server/isos.md#doc-interfaces-server-isos-post-apiisosv1visioncontrol>
[doc:isos.first-use]: <../../docs/start.md>
[doc:nodes.ei.cognition.context]: <../../docs/specs/node/ei/cognition/context.md>
[doc:nodes.ei.mission]: <../../docs/specs/node/ei/mission.md>
[doc:sdk.eos.hardware]: <../../docs/specs/core/eos/adapters.md>
[doc:sdk.eos.pools]: <../../docs/specs/core/eos/pool-sdk.md>
[doc:start.graph-pool:zh]: <README_cn.md>
<!-- doc-links:end -->
