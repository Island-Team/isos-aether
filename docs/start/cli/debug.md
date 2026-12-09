# Debug nodes from the CLI

Inspect graph node status, output values and debug interfaces.

<a id="doc-isos-first-use-debug-graph-nodes"></a>

## Debug graph nodes

After applying and starting the graph, select a node in the workbench’s **Graph** view. The information card and inspector show its roles, exact payload types and the ports paired by each service or action. For an unchanged graph in a running deployment, choose **Check live debug availability** in the inspector or read `debug_capabilities` from `isos node info <node> --json`. Graph debug opt-in allows a request to reach admission. The owner determines which operations are available.

| Role | CLI operation | What it reports |
| --- | --- | --- |
| Publisher | `isos node echo <node> <output>` | Latest retained publications, read passively. |
| Subscriber | `isos node pub <node> <input> --file <file>` | Whether the runtime accepted one typed input for delivery. |
| Service | `isos node call <node> <endpoint> --id <id> --file <file>` | The result correlated with the request ID. |
| Action | `isos node action send/status/cancel` | Goal submission, status or a cancellation request. Status can include the result and declared feedback. |

[Build and link the SDK example package][doc:sdk.isos.run-the-single-file-example], then Apply and Run its graph. The scale service returns the computed value. Submit the delayed scale action, request cancellation promptly and use `status` to check its terminal outcome.

```bash
node=isos/ui/example/scale
printf '%s\n' '{"value":3}' | isos node call "$node" scale --id s1 --file -
printf '%s\n' '{"value":4}' | isos node action send "$node" scale_later --id g1 --file -
isos node action cancel "$node" scale_later --id g1
isos node action status "$node" scale_later --id g1
```

Start the IsOS server with `isos serve --no-ui`, then Apply and Run the desired graph through the normal workbench/runtime controls. Diagnostics use that server and do not start workers themselves. Inspect nodes and their declared output ports:

```sh
isos node list --owner ei
isos node list --json
isos node info ei/bridge/input/debug --json
isos node echo ei/bridge/input/debug activation --once --timeout 10
isos echo eos/primary/hardware/mock/arm_observer observation --count 5 --rate 5
```

`echo` emits JSON Lines for changed latest publications; media is summarized and skipped samples reported. [Debug contract][doc:interfaces.server.isos.post-apiisosv1nodesdebug] owns runtime retention and availability.

```sh
# Read one changed sample; --count N is the mutually exclusive alternative.
# Finite reads fail if the requested sample count is not reached.
isos node echo ei/bridge/input/debug activation --once --timeout 10
# --timeout: total polling seconds; default 30, range 1–3600.
# An in-flight owner request may take up to the 12-second HTTP timeout.
# --rate: polling Hz; default 5, range 1–20.
```

Ctrl-C detaches without stopping deployment. Owner failure, Stop or run/revision change ends reading.

**Test an isolated input:** Add its registered port to the software node's [debug_inputs][doc:sdk.node.debug-input-admission], then Save, Apply and Run. The example uses `ei.bridge.input.trigger@v0.2` at `ei/bridge/input/debug`, with no output wired to hardware. Save this fresh event to `payload.json`:

```json
{
  "event_id": "debug-1",
  "kind": "activate"
}
```

```sh
isos node pub ei/bridge/input/debug activation --file payload.json
cat payload.json | isos pub ei/bridge/input/debug activation --file -
```

Each command sends one message; the two examples are alternative invocations. Publication is never automatically retried. A successful reply reports input acceptance, not task or actuator completion. Direct hardware/Dispatcher publication and undeclared debug inputs reject. Restore the graph's empty/absent debug allowlist after testing and Apply/Run again.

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
  - [EI first use](ei.md)
  - [EOS first use](eos.md)
  - [MuJoCo vision model demo](mujoco.md)
  - [IsOS package manager](packages.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:interfaces.server.isos.post-apiisosv1nodesdebug]: <../../api/server/isos.md#doc-interfaces-server-isos-post-apiisosv1nodesdebug>
[doc:isos.commands]: <../cli.md>
[doc:project]: <../../../README.md>
[doc:sdk.isos.run-the-single-file-example]: <../../specs/core/isos/node-sdk.md#doc-sdk-isos-run-the-single-file-example>
[doc:sdk.node.debug-input-admission]: <../../api/node/registry-and-inspection.md#doc-sdk-node-debug-input-admission>
<!-- doc-links:end -->
