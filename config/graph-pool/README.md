# Graph pool guide

Choose a graph for its intended workload and prepare its exact packages and services before Check, Apply and Run. Software delivery, simulator control and live hardware use separate configurations.

| Tracked graph | Intended use | Current limitation |
| --- | --- | --- |
| [Software demo](demo.nodes.json) (formerly `demo-temp`) | Check, Apply, Run and Stop with the IsOS button and EI trigger. | The button activation API requires the full chain in the [Mock control fixture](../../tests/fixtures/graph/mock-control.nodes.json). |
| [MuJoCo / RoboCasa demo](demo-mujoco.nodes.json) | Requires a matching MuJoCo package and a configured RoboCasa service. | Uses the structured Context `request` → model `request` connection and task feedback. Configure the selected model and simulator service before Check; this configuration still requires runtime qualification. |
| [Native MuJoCo fixture](../../tests/fixtures/graph/native-mujoco.nodes.json) (formerly `demo-mujoco-native`) | The native simulator wiring is maintained in the test fixtures directory. | There are no EI nodes to deliver a Robot Goal to a model. |

[中文][doc:start.graph-pool:zh]

<!-- doc-links:start -->
[doc:start.graph-pool:zh]: <README_cn.md>
<!-- doc-links:end -->
