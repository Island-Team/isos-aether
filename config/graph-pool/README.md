# Graph pool guide

[中文][doc:start.graph-pool:zh] | [IsOS first use][doc:isos.first-use] > Graph pool guide

Start with the software demo to exercise the deployment lifecycle. Choose a simulator graph when you need simulated observations or commands, and configure its exact packages and services before Check, Apply, and Run.

Initialization adds missing `demo` and `demo-mujoco` entries to the active home’s Graph Pool. Existing graph files are preserved.

| Tracked graph | Intended use | Current limitation |
| --- | --- | --- |
| [Software demo](demo.nodes.json) (formerly `demo-temp`) | Check, Apply, Run and Stop with the IsOS button and EI trigger. | The button activation API requires the full chain in the [Mock control fixture](../../tests/fixtures/graph/mock-control.nodes.json). |
| [MuJoCo / RoboCasa demo](demo-mujoco.nodes.json) | Requires a matching MuJoCo package and a configured RoboCasa service. | Uses the structured Context `request` → model `request` connection and task feedback. Configure the selected model and simulator service before Check; this configuration still requires runtime qualification. |
| [Native MuJoCo fixture](../../tests/fixtures/graph/native-mujoco.nodes.json) (formerly `demo-mujoco-native`) | The native simulator wiring is maintained in the test fixtures directory. | There are no EI nodes to deliver a Robot Goal to a model. |

The managed RoboCasa service uses its local monotonic clock to advance the simulation between commands. The graph configures the selected simulator service, observations, and command connections. If a saved demo still contains a timer and clock receiver from a development checkout, select the current demo graph or remove both nodes and their connection before Check and Apply.

<!-- doc-links:start -->
[doc:isos.first-use]: <../../docs/start.md>
[doc:start.graph-pool:zh]: <README_cn.md>
<!-- doc-links:end -->
