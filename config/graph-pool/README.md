# Graph pool guide

[中文][doc:start.graph-pool:zh] | [IsOS first use][doc:isos.first-use] > Graph pool guide

Start with the software demo to exercise the deployment lifecycle. Choose a simulator graph when you need simulated observations or commands, and configure its exact packages and services before Check, Apply, and Run.

Initialization adds missing graph files and preserves existing drafts. In the MuJoCo demo, [Observations and Environment][doc:nodes.ei.cognition.context] build model input. Model results go to Mission for recording and to Bridge for parsing, speech and independently checked command execution. If the saved graph still uses `ei/cognition/context/robot` or `ei/bridge/command/task`, migrate its connections using the current template while preserving local hardware, service and model settings. Start from the current [prompt.md](../prompt.md) when migrating custom prompts. Preserve the Environment section order and remove the superseded Command block. Save, Check and Apply before Launch.

| Tracked graph | Intended use | Current limitation |
| --- | --- | --- |
| [Software demo](demo.nodes.json) (formerly `demo-temp`) | Check, Apply, Run and Stop with the IsOS button and EI trigger. | The button activation API requires the full chain in the [Mock control fixture](../../tests/fixtures/graph/mock-control.nodes.json). |
| [MuJoCo / RoboCasa demo](demo-mujoco.nodes.json) | Requires a matching MuJoCo package and a configured RoboCasa service. | Monitor discovers Chat from the separate `speak_text` and `hear_text` nodes. Configure the selected model and simulator service before Check; this configuration still requires runtime qualification. |
| [Native MuJoCo fixture](../../tests/fixtures/graph/native-mujoco.nodes.json) (formerly `demo-mujoco-native`) | The native simulator wiring is maintained in the test fixtures directory. | This fixture omits EI inference and chat. |

The managed RoboCasa service uses its local monotonic clock to advance the simulation between commands. The graph configures the selected simulator service, observations, and command connections. If a saved demo still contains a timer and clock receiver from a development checkout, select the current demo graph or remove both nodes and their connection before Check and Apply.

**System 2.** Use the current demo or pass `--system2-model MODEL_ALIAS` to `scripts/robot_graph.py`, optionally with `--model-port PORT`. The composer requires the alias for token counting and inference. After Launch, Environment listens to pool updates automatically. Use Chat to send tasks and answer questions. See [EI first use][doc:ei.first-use].

<!-- doc-links:start -->
[doc:ei.first-use]: <../../docs/start/ei.md>
[doc:isos.first-use]: <../../docs/start.md>
[doc:nodes.ei.cognition.context]: <../../docs/specs/node/ei/cognition/context.md>
[doc:start.graph-pool:zh]: <README_cn.md>
<!-- doc-links:end -->
