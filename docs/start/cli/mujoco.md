# MuJoCo vision model demo

Start with a working IsOS installation. Prepare the simulator, robot assets, and model service separately for `demo-mujoco`. These are requirements of this graph and are supplied outside the IsOS bundle.

<a id="model-controlled-robot-example"></a><a id="doc-isos-first-use-vision-model-robot-graph"></a>

## Vision model robot graph

The canonical [demo graph](../../../config/graph-pool/demo-mujoco.nodes.json) follows the [robot design][doc:design.isos.robot]:

```mermaid
flowchart LR
  Inputs[Full-body status + selected agent image pool + retained text] --> Context[ei.cognition.context.robot@v0.2]
  Context --> Model[ei.cognition.model.llama@v0.2]
  Model --> Dispatch[ei.bridge.command.dispatch@v0.2]
  Dispatch --> Ingress[eos.interface.ingress.command@v0.2]
```

Open `demo-mujoco` in the graph pool after installing its package. If the pool has no copy, run `isos graph new demo-mujoco --template demo-mujoco`. The default software demo is `demo`.

**Install and configure the simulator.** Use the same IsOS home or profile as the demo. Prepare the [simulator build prerequisites and RoboCasa assets](https://github.com/Island-Team/isos-mujoco-sim/blob/HEAD/docs/start.md#prerequisites) and set `MUJOCO_ROOT` to the absolute path of your MuJoCo 3.3.1 installation. The checkout has its own location. The package CLI automatically installs the verified build into the selected IsOS store.

1. **Released IsOS.** This command fetches a missing checkout under the default user install prefix, then calls the package CLI. It reuses an existing checkout. Set `ISOS_INSTALL_ROOT` first if you use a custom product install prefix.

```sh
sim_src="${ISOS_INSTALL_ROOT:-$HOME/.local/isos}/src/isos-mujoco-sim"
(
  set -e
  if [ ! -e "$sim_src" ]; then
    mkdir -p "$(dirname "$sim_src")"
    git clone https://github.com/Island-Team/isos-mujoco-sim.git "$sim_src"
  fi
  isos pkg install island/mujoco-sim --source "$sim_src" --version source --allow-source-build
)
```

2. **Source development.** From the IsOS repository root, set `sim_src` to your prepared checkout before running the package CLI. This repository uses the sibling checkout by default. A successful install records its canonical absolute path in the selected IsOS configuration.

```sh
sim_src=../isos-mujoco-sim
./isos pkg install island/mujoco-sim --source "$sim_src" --version source --allow-source-build
```

3. **Configure the installed package.** Review the dependency and build plan, then run `isos pkg configure island/mujoco-sim@source --service robocasa`. Use `./isos` from a source checkout.

The saved demo uses `version:"source"` on every MuJoCo node and adapter reference, and `source` in `requirements.packages`; the manager reads the verified files installed under that source pin. Follow [package configuration][doc:packages.configure-and-compose] to configure the installed RoboCasa service's assets, Python interpreter, robot and task. The committed demo uses `PandaOmron`; its hardware manifest digest must match the configured robot.

**Use a published simulator package.** If a compatible signed simulator release is available, [install the exact version][doc:packages] in the selected home before making a local copy of the demo. Adjust the paths below for a separate home or profile. Set `release` to that exact installed version. The copy changes the package pin wherever it appears and leaves the shared demo intact.

```sh
# Set the exact installed release and paths in the selected home.
release=REPLACE_WITH_INSTALLED_VERSION
template=config/graph-pool/demo-mujoco.nodes.json
draft=config/graph-pool/my-mujoco-release.nodes.json

python3 - "$release" "$template" "$draft" <<'PYCODE'
import json
import sys
from pathlib import Path

version, template, draft = sys.argv[1:]
package = "island/mujoco-sim"
graph = json.loads(Path(template).read_text())

def replace_pin(value):
    if isinstance(value, dict):
        if value.get("id") == package and value.get("version") == "source":
            value["version"] = version
        for item in value.values():
            replace_pin(item)
    elif isinstance(value, list):
        for item in value:
            replace_pin(item)

replace_pin(graph)
graph["requirements"]["packages"][package] = version
with Path(draft).open("x") as output:
    json.dump(graph, output, indent=2)
    output.write("\n")
PYCODE

isos pkg configure "island/mujoco-sim@$release" --service robocasa
isos graph check my-mujoco-release
```

Apply the checked copy and open `my-mujoco-release`. If Check rejects the hardware manifest or service declaration, compose a graph from the installed simulator’s discovery output.

**Run the prepared demo.** Use the saved graph name you prepared. For the bundled graph with the source selector:

```sh
isos graph check demo-mujoco && isos graph apply demo-mujoco
isos deployment start
isos status
isos deployment stop
```

In the workbench, submit a goal once the selected services are ready. Inspect the model monitor and Dispatcher receipts for the current run, then confirm Stop.

**Check the installed simulator type.** The graph cards use the declarations in the installed package. When the card reports a missing command endpoint, refresh the `source` installation from a checkout with the actuator service declarations, then reload the graph catalog. The demo uses bounded services for actuator setpoints. To see action cards, open the [SDK example graph][doc:sdk.isos.run-the-single-file-example].

**Verify the simulator service.** After applying and starting the demo, inspect the mobile base, send a neutral 50 ms command and read its independent observation. A successful receipt confirms the adapter accepted the setpoint. The demo opts in the four actuator `command` endpoints. When composing a graph for another robot, select the desired services with `debug_endpoints` on each instance before Apply.

```sh
base=eos/primary/hardware/base/mobile-base
isos node info "$base" --json
printf '%s\n' '{"axes":{"x":0,"y":0,"yaw":0},"lease_ms":50}' |
  isos node call "$base" command --id base-neutral --deadline-ms 5000 --file -
isos node echo "$base" observation --once --timeout 15
```

**Compose for another robot:** Generate discovery with the package's `tools/robot_graph.py`, then:

```sh
ei/.venv/bin/python scripts/robot_graph.py FRAGMENT.json --model-port 18011 --output GRAPH.nodes.json
# If discovery emitted numeric references for a registered source checkout,
# set every MuJoCo node/adapter package version to source, then refresh:
isos pkg requirements --graph GRAPH.nodes.json
```

Review and save to the selected home graph pool, then validate and Apply its exact revision.

**llama inference:** External vision-capable llama.cpp address/port and optional model alias. Direct mode defaults to `enable_thinking=false`; use `true` only with provider support. Reasoning output is never an actuator command.

**Cameras:** Adjustable 1280×720 defaults, capture frequency and JPEG quality. Agent views stay in separate pools; one selected view reaches the model via a fenced binary JPEG lane.

**Model camera selection:** Rebind the image-interface resource or compose with `--model-camera DEVICE_ID`. Only the independent free camera connects to UI Monitor.

**Bounds / tuning:** Source payload, pool/resource and model image/request bounds reject oversize; no silent resizing. The compositor preserves settings: tune in the inspector, Apply and restart Run.

Run the validated/applied graph and wait for actual owner/hardware readiness. In Monitor or the text node, **Send goal** retains intent; **Start** begins a finite session. Inspect session state and commands; these do not verify task success.

**Stop control:** Cancel the session and close touched Dispatcher admission; a new Run is required to restart that stopped controller.

**Stop deployment:** Monitor toolbar, including fullscreen; returns the complete physical Stop outcome.

**`iteration_limit`:** Configured action budget exhausted; another explicit Start is required.

**Completed EOS receipt:** Adapter command completed, not proof of goal success.

**Edit a local copy.** Create a new pool entry with `isos graph new my-mujoco --template demo-mujoco`. Open it in Graph and save any node and layout edits to that entry. Each home or profile owns its graph pool. The editor rejects a malformed or conflicted saved graph. After changes, Check and Apply the exact saved revision.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [IsOS CLI guide][doc:isos.commands]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: start/cli</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [IsOS command reference](commands.md)
  - [CLI configuration and local files](configuration.md)
  - [Debug nodes from the CLI](debug.md)
  - [EI first use](ei.md)
  - [EOS first use](eos.md)
  - [IsOS package manager](packages.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.isos.robot]: <../../specs/core/isos/robot.md>
[doc:isos.commands]: <../cli.md>
[doc:packages]: <packages.md>
[doc:packages.configure-and-compose]: <packages.md#doc-packages-configure-and-compose>
[doc:project]: <../../../README.md>
[doc:sdk.isos.run-the-single-file-example]: <../../specs/core/isos/node-sdk.md#doc-sdk-isos-run-the-single-file-example>
<!-- doc-links:end -->
