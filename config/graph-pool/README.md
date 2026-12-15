# Graph pool guide

[中文][doc:start.graph-pool:zh] | [IsOS first use][doc:isos.first-use] > Graph pool guide

Start with the software demo to exercise the deployment lifecycle. Choose a simulator graph when you need simulated observations or commands, and configure its exact packages and services before building the node library and applying the graph.

Initialization adds missing graph files and preserves saved drafts. Workbench opens the MuJoCo demo with the [bundled canvas layout](web-ui-demo-mujoco.json). Initialization supplies it when the layout file is missing and preserves any saved layout. The software and MuJoCo demos use flat graph format `0.2.2` with one robot per graph. In the MuJoCo demo, [Observations and Environment][doc:nodes.ei.cognition.context] build model input. The model sends results to Mission and Speak, and publishes eligible plans directly to Execute. Execute submits verified commands to the selected EOS Dispatcher through the Foundation data session. Use the current [prompt.md](../prompt.md) as the base for custom prompts. The MuJoCo free camera feeds the shared EOS Pool Ingest Writer, which publishes frames to its Vision pool. A separate image snapshot export reads the pool and sends frames to the Free Camera card. The same card sends pose events to a separate MuJoCo camera control node. Either card port can be left unwired. Apply saves, checks and prepares the draft before Launch.

| Tracked graph | Intended use | Current limitation |
| --- | --- | --- |
| [Software demo](demo.nodes.json) (formerly `demo-temp`) | Apply, Launch and Stop with the IsOS button and EI trigger. | The button activation API requires the full chain in the [Mock control fixture](../../tests/fixtures/graph/mock-control.nodes.json). |
| [MuJoCo / RoboCasa demo](demo-mujoco.nodes.json) | Uses `island/mujoco-sim@source` and a configured RoboCasa service. | Monitor discovers Chat from the separate `speak_text` and `hear_text` nodes. Configure the selected model and simulator service before Check; this configuration still requires runtime qualification. |
| [Native MuJoCo fixture](../../tests/fixtures/graph/native-mujoco.nodes.json) (formerly `demo-mujoco-native`) | The native simulator wiring is maintained in the test fixtures directory. | This fixture omits EI inference and chat. |

**MuJoCo source.** Run `isos pkg install island/mujoco-sim@source --source /absolute/isos-mujoco-sim` using the checkout for this IsOS development line. Configure `island/mujoco-sim@source` for the selected deployment. The source slot keeps the numeric package version in the verified manifest.

**Cutover of a saved graph.** For an existing MuJoCo draft, use the tracked template to compare the affected connections. Keep your camera selections, node settings, and layout. Select the MuJoCo source slot in the package references and graph requirements. Move EI Execute to Mission, Speak to Cognition, and the model monitor transfer to System. Move snapshot readers to EOS Pool. Connect the free-camera Vision export and the separate MuJoCo camera control node to the same UI card. Apply against the current saved revision, verify the selected ports, then launch the applied revision. Initialization leaves existing saved graphs in place.

The managed RoboCasa service uses its local monotonic clock to advance the simulation between commands. The graph configures the selected simulator service, observations, and command connections.

**System 2.** Use the current demo or pass `--system2-model MODEL_ALIAS` to `scripts/robot_graph.py`, optionally with `--model-port PORT`. The composer requires the alias for token counting and inference. After Launch, Environment listens to pool updates automatically. Use Chat to send tasks and answer questions. See [EI first use][doc:ei.first-use].

<!-- doc-links:start -->
[doc:ei.first-use]: <../../docs/start/ei.md>
[doc:isos.first-use]: <../../docs/start.md>
[doc:nodes.ei.cognition.context]: <../../docs/specs/node/ei/cognition/context.md>
[doc:start.graph-pool:zh]: <README_cn.md>
<!-- doc-links:end -->
