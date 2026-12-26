# Workbench design

[中文][doc:design.isos.ui.webui:zh] | [Graph deployment and process supervision][doc:design.isos] > Workbench design

The Workbench gives operators a browser interface for editing graphs, controlling deployments, and monitoring a live run. The browser owns its draft state and how it presents data. IsOS and runtime owners provide saved, admitted, and live state.

See the [UI source structure][doc:design.isos.ui.source] for entry points and where to place new code.

The main panes use a single reading column. Each opens with its purpose or current state, then presents details and editing controls. Buttons use the shared Workbench style.

**UI dependency verification (2026-12-12).** From `ui/`, `npm ci --engine-strict --strict-peer-deps` completed without deprecation warnings and `npm audit` reported zero vulnerabilities. `npm test` passed 426 tests, and `npm run build` verified both browser bundles and built the TUI. A loopback smoke test started `npm run dev` and retrieved the HTML, its entry scripts and favicon, a fallback route with `Accept: text/html`, and `/isosui-runtime.json`.

## Graph editor

<a id="owner-projections-and-editor-state"></a>

The top-left logo links to [Island](https://www.os-island.com). The four icons on the right toggle the light or dark theme, switch languages, open Settings and toggle Monitor. Click outside the Control window or outside all Monitor windows to return to Graph.

The top-left version display shows the open graph’s format version and the connected IsOS manager version.

Press **Tab** to switch between Graph and Control. Graph contains the canvas and draggable Monitor windows. Control opens as a centered window with a compact sidebar. The Control sidebar buttons open Graph controls, Node library, Wiring guide, Deployment and Settings in the main pane. Adding an EOS node uses the graph’s existing EOS instance or creates the first one automatically. The Control window toolbar contains the graph and plane picker plus Reload and New. The screen header keeps canvas and deployment tools in view. Only the active layer is visible and accepts input. Right-click on any page to open the Workbench menu. It offers Graph and Settings, plus commands to copy selected text or a node path when available. Press Escape to dismiss it.

**Canvas planes.** Workbench fits the nodes on the selected plane when you open a graph. Main is the default plane, and EOS pool nodes appear on Pool. Use **Graph plane** in the inspector to move other nodes. A wire across planes appears as a pair of compact passage cards with a gray accent. One shows an input and the other shows an output. Both show the same declared datatype and the other plane. Workbench shows [transfer pins][doc:node.isos-system.transfer] for cross-plane wires. Click a passage pin to select it, then drag it to position it. The arrow icon opens the connected plane and centers on the linked node. Apply saves pin positions in the Web UI graph layout. Dragging, arrow-key movement, and cursor placement snap to the 20-unit canvas grid. Apply the graph to share plane assignments with other browsers.

**Canvas verification.** From `ui/`, `npm test` passed 381 tests, including draft wiring, Apply diagnostics, Delete and pointer routing across layers. `npm run build` verified both browser bundles and built the TUI.

The browser owns unsaved graph drafts and local panel geometry. IsOS owns saved bytes, exact package inventory, revisions, admission and deployment identity. EOS owns live actuator admission and observation. The terminal client consumes the same owner state through shared services. Neither client can redefine readiness or Stop outcomes.

**Package drafts.** **New package graph** creates an empty current-format graph locally, independently of the disk demo and saved graph. Choose a pool name when you first apply the new graph.

**Hardware node IDs.** The editor suggests the next available ID when adding EOS hardware. Manipulators use `arm-0`, `arm-1` and so on across packages. The suggested ID identifies the graph node. The adapter still uses its declared device selector.

**Software demo.** Open `demo` from the graph pool. This graph connects a built-in button to EI activation and requires no external package or EOS instance. Select Launch to apply and start the graph.

**Node library.** Workbench opens the graph and its layout independently of the [node library][doc:interfaces.server.isos.catalog-http-api]. The brief library index supplies browsing entries and canvas port signatures. Selecting a type or node loads its full profile by the exact library key. The inspector uses the profile for settings and defaults. The package inventory and owner status load independently.

**Dependency failures and retry.** When a definition is unavailable, Workbench preserves the canvas and draft and identifies the unresolved node type and its exact package pin. The inspector keeps authored fields available. While Graph and the browser tab are visible, Workbench retries an unavailable library or failed initial graph read every five seconds, waiting for any in-flight read to finish. Late library responses preserve unsaved graph and layout changes.

<a id="catalog-rates-and-visual-semantics"></a><a id="part-node-cards"></a>

**Single-part Dispatcher configuration.** In the configuration pane in the Control layer, set the hardware, command input, and direct or delta mode. Their fixed command ports reflect the selected hardware output and configured input representation. Binding and mode edits preserve graph revision fencing. Already-owned hardware and hardware from another EOS instance are unavailable for selection. Incompatible producer edges must be corrected when the selected input contract changes. Detailed joint directions remain saved node configuration, not browser-only layout state. The [part-node contract][doc:nodes.eos.dispatcher] defines supported modes and conversion semantics.

**Multi-part Dispatcher configuration.** Editing a hardware binding preserves the existing connections to the fixed control inputs, including the remote Dispatcher’s Mission `step` connection. Give each hardware part a distinct name outside the reserved control ports in the [Dispatcher contract][doc:nodes.eos.dispatcher].

<a id="node-settings-and-limit-inspection"></a>

**Node profile.** The inspector shows the node’s path, type, lifecycle, ports, and runtime information first. The saved profile settings follow in a fixed order: Identity, Node parameters, Hardware configuration, graph placement and connections, Hardware limits, Resources and pools, and Advanced. Groups appear when their fields apply. A guided editor owns the fields it edits, so those fields are omitted from the generic editor. Records and arrays render recursively as fields and lists.

Resource readers expose every field in the shared resource-binding schema, including freshness, leases, copies, borrowed bytes, handles, tasks, waiters, rates and release grace. Related pools expose sample size, capacity, history and freshness; the selected EOS instance exposes its total budget. Editing one value preserves unrecognized fields and other EOS instances. Adapter nodes show observation, health and movement fields even when unset. Camera sampling shows the authored value or catalog default for the declared capture setting. Model image/request budgets appear through their registered settings, without browser defaults.

Transport and payload descriptors, including nested schema bounds, are read-only contract data. The inspector uses individual fields for authored values and preserves adjacent configuration when a field is edited or cleared. Identity changes use the node identity controls. Apply validates authored values against the registered settings and owner contracts. Running owners use the admitted revision.

<a id="graph-interaction-and-configuration"></a>

**Apply and Launch.** The Apply button saves the current draft against the expected saved revision and saves its layout through the [layout API][doc:interfaces.server.isos.get-apiisosv1graph-poolnamelayout]. It then applies the exact saved revision. If the original file disappears, choose a new graph name. An Apply refusal keeps the saved draft and layout and leaves the prior deployment configuration intact. The inspection panel highlights the affected nodes or edges and Logs shows the diagnosis. Launch and Restart use the same Save and Apply sequence and start the revision returned by successful Apply.

**Inspection.** Hover opens a node information card after about half a second; focus or its information button opens it immediately. Touch uses the same button. Cards show the instance description and owner-reported health. Select the node to read the full profile in the inspector. They stay inside the viewport without blocking dragging or wiring. Selecting or dragging raises a node above its neighbors. R swaps the selected node's port sides and wire endpoints as local geometry only. In an editable graph, press **Delete** to remove the selected wire or nodes. Removing a node also removes its wires.

**Port shapes.** Each card uses a flat layer color. Compact ports keep wider pointer targets, and wires remain selectable along a wider hit area. The card shows the versioned type using ` > ` between catalog segments, followed by the node ID, label, and ports. In-process ports use round marks, with a notch for Sub and a tab for Pub. External ports use squares. Declaration-only ports use diamonds. A **Pool read** line shows which producer supplies a declared pool resource. Change the binding in the pool configuration. Service ports stack two standard-sized marks and action ports stack three, with one connection anchor per endpoint. The card shows response details within the endpoint. A response with an independently wired consumer retains its output port. Shared ports appear once. Mirroring preserves the bindings.

Port colors identify payloads. Wire color indicates data priority. Wires use solid curves. A wire with no configured priority uses 0. Pool binding lines use −10 on the same color scale as a visual cue. Theme-colored dots overlay the line when the current run reports throughput. Dot spacing transitions from the source output rate to the destination input rate, with denser dots at the faster end. A zero rate contributes no dots. Longer wires carry proportionally more dots at the same rate. A single available rate gives uniform spacing. Click a wire to open its inspector. Static declarations have a dashed outline. Hover over a port to see its glow, carrier, and delivery mode. Starting a wire highlights compatible directions, port roles and payload types. Connect any declared output to a declared input in the draft, including mismatched ports and inputs that already have a source. Apply verifies the route and reports connection errors. If the graph enables a debug endpoint missing from the selected definition, the card names it. These visual cues grant no runtime authority.

The node information card and inspector pair each declared service request and reply, and each action goal, result and optional feedback. Port names and payload types come from the exact catalog definition selected for the instance. The endpoint details show the draft's debug opt-in. For an unchanged graph in an active run, the inspector can check availability through the same node-debug API as the CLI. Results are bound to the selected node, run and revision.

**QoS editing.** The edge inspector shows the measured output and input rates from the current run. An input with multiple sources shows its aggregate rate. It also edits priority. Apply checks priority eligibility and value against the graph contract.

**Settings.** Select a node to edit its settings in the Control layer. The inspector shows profile defaults and bounds. Expand groups to edit records and arrays. Editing authors an override, and resetting removes it. Type a selector value when the library provides no static choices.

**Package library.** Node and package views share one inspector. Node view groups by core/layer/group/node and exact package pin; package view includes installed releases without nodes and narrows contributions to the selected pin. Switching views does not change inspection. A contributed node carries its exact pin. Package configuration drafts survive other selections; changing pins protects dirty state. Reload rereads saved configuration, while Refresh rereads inventory/catalogs. Typed fields and Raw TOML share the observed configuration revision; saving uses that revision and cannot alter an active run.

The package library reads named and UUID receipts in one request and keys configuration by the exact installed slot. It labels UUID releases with their Center and UUID. Find a UUID-selected package’s node definitions in the node library. When the installed slot and its content digests match the saved graph, the configuration panel sends that graph revision for Check. IsOS verifies the complete package binding, including a reviewed historical successor when applicable. Other installed releases use draft Check.

Open **Check history** in the configuration panel to read recent explicit CLI and Web results for that slot. The **Checked** indicator beside the editor reflects the current saved selection. Use Apply and Run for deployment admission and readiness.

From **Installed**, follow the [reviewed uninstall workflow][doc:packages]. The manager binds approval to the receipt for the selected named or UUID slot.

The package configuration editor sends a static validation request to IsOS after edits pause. It discards responses for superseded drafts and shows a field diagnostic beside the relevant form input. The TOML editor lists diagnostics with their paths. See the [package configuration API][doc:interfaces.server.isos.packages-http-api].

## Client consistency

The editor accepts the current flat saved graph with an empty EOS instance map for software-only deployments. It preserves named EOS paths and pool bindings in hardware graphs. Opening and saving require flat graph format 0.2.2.

<a id="client-consistency"></a><a id="command-generations-and-uncertainty"></a>

**Command generations and uncertainty.** Each command record belongs to one run, saved revision, selected binding and generated command identity. Only the current generation can update the visible result. Binding change, run replacement, Stop or unmount aborts pending reads and invalidates late replies. Browser storage cannot preserve command authority across runs.

Before a send, the client rereads saved graph and process state, checks the selected binding and target, finishes the final IsOS fence, then obtains EOS process-local monotonic time. It rechecks current local state immediately before sending. This ordering prevents blocking graph reads from consuming a command deadline that has already started. A lost or timed-out send retains its identity and displays uncertainty; it never causes automatic movement resubmission.

A correlated owner reply supplies the actual command state. Unknown identity, malformed response or unrecognized status is a protocol failure, never inferred completion. Result reads allow one pending request per command, start after one second, back off to at most ten seconds and stop automatically after sixty seconds or twelve attempts. Hidden documents pause reads; resuming rechecks run and revision. A failed follow-up retains the last known result and distinguishes unavailable evidence from a new terminal outcome.

<a id="stop-evidence-and-reconciliation"></a>

**Stop evidence and reconciliation.** The client fences pending command reads as soon as Stop is clicked and prevents invocation for the captured run. A local click stays pending until a governed manager response arrives. Confirmed Stop requires matching run identity and well-formed terminal evidence covering all stopped children. Missing, malformed or mismatched proof stays unconfirmed; owner-reported uncertainty stays explicit. A command cancellation does not establish physical Stop.

After Stop, a fresh status read reconciles live state independently. Failure of that read cannot erase the recorded Stop outcome. All workbench controls use the same interpretation, and Stop remains reachable through offline owners, stale graphs, unknown command outcomes and floating panels. Transport failure displays unavailable evidence without automatically retrying a lifecycle operation.

<a id="logs-and-subscription-generations"></a>

**Logs and subscription generations.** One visible Logs consumer owns its opaque cursor for one scope and filter set. Filter change resets the cursor; run change invalidates it. The startup anchor remains visible independently of filters. Failed reads retain rows and cursor, retrying after two, five, ten and at most thirty seconds. Visibility recovery triggers an immediate recheck.

A hidden or collapsed monitor, Vision or Logs panel closes or pauses its observation. Reopening verifies current binding, run and revision before accepting new data. Vision keeps only the newest admitted output sequence and clears stale images when a live stream disconnects. A completed single-frame subscription keeps its snapshot within the current run and revision. Bounded reconnect fetches bindings afresh; it never replays control. These are client consistency algorithms; transport fields, exact messages and errors remain in the owning API.

<a id="independent-views-and-subscriptions"></a>

The Deployment panel loads graph, package inventory, setup and readiness independently of runtime observation. The shell, Deployment, Graph and Monitor share the Workbench process status and owner health. Graph validation can proceed while owner health is displayed. Run and Stop still read fresh status at their command boundaries.

The workbench keeps a fixed-height message line at the bottom, including when empty. Workbench notices from Graph and Deployment appear once in this line. Startup notices link to Logs. Info is green, warnings are yellow, and errors are red. Scroll horizontally to read long or overlapping notices. The Graph header displays owner health from the shared runtime observation. Starting, Idle, Running and Unavailable describe observed owner state. A starting owner shows its current launch target on the badge. Open it for the process inventory and per-target status. The progress bar uses the fraction of known launch targets that are ready. As an owner discovers targets, the denominator can grow. The bar reaches 100% once launch succeeds and all targets are ready. EI identifies in-process nodes separately from subprocesses. Identity and deployment readiness requests start alongside graph loading. The Graph page rechecks deployment readiness on a saved revision change, Apply, a package change, or an explicit graph refresh. Live owner status updates independently. The badge shows when readiness is being checked, and its details can show the setup binary path and version before deployment verification completes. A ready setup server in idle state does not show runtime launch progress.

**Readiness.** A slow catalog read is not cancelled by the background timer. Invoke remains disabled until the applied graph, process and discovery agree. Missing optional inputs produce addressed warnings; they do not invent data or routes.

> **Tip:** After repairing a graph, Apply it again before running the new path.

**Status cadence.** Visible views share one status stream; hiding the tab closes it. Before a stream snapshot arrives and after a disconnect, one Workbench poller reads process status and owner health every 1.5 seconds, with up to one request of each kind in flight. A stream snapshot supersedes pending HTTP reads. Saved graph changes have a separate 30-second fallback. On visibility return, the shell waits for the reconnected status stream to report a changed saved revision before rereading an already loaded graph. An initial unavailable graph can retry immediately, and offline polling retains its 30-second fallback. Streamed saved-revision changes trigger graph refresh. Late responses cannot overwrite a newer refresh or lifecycle operation. The Deployment panel sends the saved revision currently displayed, and reported owner/run mismatches remain explicit.

**Result display.** Sending is local pending state. A failed send without a correlated reply retains its ID as submission outcome unavailable. A failed later read retains the last known owner state as result unavailable; paused progress shows a Refresh action, never implied completion. Draft changes block new submissions but cannot invent a terminal outcome for an existing command. Command IDs and log correlation IDs are different identities: prefill a log filter only from a valid correlated owner event; otherwise show the command ID separately and open unfiltered current-run logs.

**Log display.** The first current-scope ready/failure anchor stays above filters and may remain pending. Empty filtered results are not evidence of success or a retention gap. Scope unavailability retains old rows marked stale while live status recovers identity; the browser never substitutes a manager session for a deployment run. Stop preserves the selected run until a new run is admitted. Explicit Stop refusal, unavailable response and unconfirmed proof have separate labels.

## Monitor and camera input

<a id="monitor-workspace-and-camera-input"></a><a id="scope-and-current-implementation"></a>

**Scope and current implementation.** Monitor windows sit on the Graph canvas alongside node cards. The canvas opens with Monitor windows hidden. Select **Monitor** in the header or press **H** to show or hide them together. Opening **Logs** from Deployment also shows Monitor. Each camera monitor node in the graph open in the editor gets a labeled view. Select and open `demo-mujoco` in the Graph Pool to see its Free camera view. The view shows its status before launch, then streams when the selected graph matches the active run and IsOS admits the binding. Use the **Windows** list in **Window controls** to open cameras, logs, chat, Mission, model status, model request context, process status and graph diagnostics. A window without a matching node or binding shows what is missing. Logs can be opened before launch and after Stop. Windows use the same card styling as graph nodes. Drag a title to move a card or its lower corner to resize it. Both controls accept arrow keys. The browser saves position and size per robot. Open Settings to change Monitor window opacity or reset positions and sizes. Graph cards stay opaque and use a light tint and outline for selection. The log window reads persisted core and browser diagnostics through one IsOS stream. Browser diagnostics appear after IsOS writes them to its log files.

**Mission window.** When the selected graph includes EI Memory, open **Mission** from **Windows**. The **Mission** tab renders the deployment's current Markdown file and can show its exact source. **Plans** shows the selected run's saved plan and finished task cards. Open a card to see its steps in plan order. Open a step to inspect the parallel actions by robot part, available results, receipts, and effect evidence. **History** shows the saved mission revisions, plan changes, dispatch attempts, results, and errors for the selected run. The run picker includes earlier runs recorded with a run identity. This window reads saved records after Stop and shares the other Monitor windows' move, resize, and visibility controls.

Run `npm --prefix ui test -- MissionMonitor` to verify Markdown, saved plans, and action details. Run `ei/.venv/bin/pytest -q tests/ei/ei/test_mission_monitor.py tests/ei/ei/test_mission_cutover.py` to verify file reads and journal records from completed and rejected dispatcher batches.

**Chat discovery.** Monitor finds the connected [text nodes][doc:node.isos-ui.text] in the selected graph. A `speak_text` node connected to one Environment enables the composer. A `hear_text` node connected to the speech bridge enables incoming messages. Both appear together in one floating Chat panel when both routes exist. Multiple senders or receivers require a selection for that direction. Sending submits plain text once without a Start request. Response polling runs once per second while visible and deduplicates retained messages by source and message ID. The panel shows up to 64 incoming and locally accepted outgoing messages. Changing endpoints, Run or revision clears the conversation.

`isos.ui.model.monitor@v0.2` consumes only the `result` and `info` outputs of one EI inference node through an explicit `ei.system.transfer.model_monitor@v0.2` carrier. The bundled `demo-mujoco` graph connects both outputs directly to the transfer. The result shows model text; request info shows identity, status, model, input/output/total tokens, elapsed time, finish reason and errors. Unavailable values display “—”. Run or revision mismatch clears data. Camera and model monitoring can continue during a degraded run while the manager reports data admission open. The [model reference][doc:node.isos-ui.model] defines the connections and payload constraints.

Camera viewing follows the admitted direct camera or pool-export binding to `isos.ui.monitor.camera@v0.2`. Workbench displays JPEG through the browser image decoder and packed RGB8 on a canvas. Ordinary cameras remain read-only; only a source whose virtual-view capability EOS confirms can be controlled. Click a live free-camera image to acquire mouse capture and a short control session. Mouse movement changes direction, WASD translates relative to the view, Shift boosts speed and Escape exits. Control leaves physics stepping, agent cameras and actuators unchanged. Blur, hiding, capture loss, disconnect, Stop and run replacement clear input and release control; reconnect never resumes it automatically. Unsupported or denied mouse capture uses a focused WASD mode with drag-to-look; Escape still releases it. Vision lists stream and frame metadata under **Details**. A compact hint in the lower-right corner of a controllable feed shows the camera shortcuts.

Input integrates monotonic frame time, normalizes diagonals and clamps suspended frame intervals to 50 ms. The browser follows the [camera control source rate bound][doc:nodes.isos.ui.monitor.camera-control-source], retaining one in-flight request and the latest local pose. The IsOS server contract owns the wire and lease rules. Camera sockets resolve the same runtime API origin as HTTP.

**Canvas layout.** Monitor windows share the graph editor’s dotted canvas. The Control layer stays available through the layer shortcut. Camera windows preserve frame aspect ratio and fit their positions and dimensions to the canvas. Disconnect keeps the surface with visible stale state. Browser fullscreen retains access to deployment Stop; fullscreen and pointer capture require independent user gestures. Layout editing and camera input do not run simultaneously.

**Remaining acceptance.** Automatic view discovery, Orbit, vertical movement, adjustable speed and visible directional controls remain unavailable. Qualify real-browser layout, capture/fullscreen denial, focus loss, reconnect, lease expiry and Stop under image/control saturation. Measure acknowledgement-to-display latency with model execution and verify spectator input leaves physics, sensor poses and actuators unchanged.

<a id="image-decoding-limits"></a>

**Image decoding.** The browser validates packet framing, bounded headers, current binding/run, JPEG representation and output sequence before accepting a frame. It uses the selected source’s finite admitted byte bound rather than a fixed global media cap. Exact wire fields and bounds belong to the Vision contract.

**Frame presentation.** The React Vision window displays the first accepted JPEG immediately. After that, it keeps one pending frame and presents the newest accepted frame at the next browser animation callback. Only displayed frames allocate an image URL. Frame details refresh at most four times per second. Disconnect, Stop, and binding changes discard pending frames.

**Snapshot display.** The arm-status monitor is a snapshot consumer, not another hardware node. Its display preference is 1–5 Hz, default 5 Hz, and never changes hardware sampling.

**Interface verification.** Run `npm test` and `npm run build` from `ui/`, and `cargo test -p isos-server --bin isos app::server::routes` from the repository root. The local MuJoCo profile smoke test passed graph validation, matched the saved graph and catalog revisions, retained all seven pools, received the first runtime status WebSocket snapshot and confirmed that stopped camera and model endpoints reject reads.

## Implementation limits

<a id="limits-and-future-direction"></a>

The browser is a projection client with its own failure modes. A render error boundary keeps the shell and logs accessible; browser exceptions require browser diagnostics. A healthy API does not prove a React view rendered successfully. Presentation descriptors currently lack a verified owner publisher, so the generic presentation route is unavailable. Broader verified asset selectors and run-scoped stage and drop diagnostics remain target work.

## Application settings

<a id="application-settings"></a>

The Web client keeps every preference it owns in one record, `isosui:preferences:v1`, managed by the Settings page instead of scattered browser keys. The record holds the theme (`system`, `light` or `dark`), the accent, the interface language, text size, shortcut hints, model visibility and Monitor opacity. Each field is validated on read: a corrupt record, an unknown value or an unavailable storage falls back to the defaults instead of blocking the launch.

**Text size.** In **Settings → Interface**, choose **Small**, **Default** or **Large** next to **Language**. The Workbench applies the choice immediately and remembers it in the current browser.

**Launch.** The client opens Graph unless the URL specifies `?page=settings`. Older page preferences are ignored. A URL prefix (`/en/` or `/cn/`) decides the interface language before the stored preference and the browser language.

**Terminal entry.** The Settings page exposes the TUI entry. Until that route ships, the entry reports that the terminal workbench is under development, and `isos tui` remains the current way to start the terminal client.

<a id="doc-design-isos-ui-defaults"></a>

### Client defaults

IsOS resolves the following defaults from its UI settings. Use `web` or `tui` for the default interface and `en` or `cn` for the locale. The CLI startup wait accepts 1000–60000 ms, and the TUI refresh interval accepts 500–10000 ms.

```toml
[ui]
default_interface = "web"
locale = "en"

[connection]
startup_timeout_ms = 30000
poll_interval_ms = 2000
```

Set overrides in the active configuration directory’s `ui.toml` or select an absolute file with `ISOSUI_CONFIG`. IsOS serves non-secret client settings at `/api/isos/v1/system/ui-config`. The Workbench Settings page stores browser preferences and leaves this file alone.

## Graph controls

<a id="card-inputs"></a>

On a narrow portrait screen, Workbench asks the operator to rotate the device or use a larger display. The prompt retains the deployment Stop control. Fieldsets start collapsed and animate unless reduced motion is enabled. Use **Add node** in the unified library to add nodes. The Control inspector holds node settings, hardware and resource bindings, and pool writer configuration.

Drag with the left button from empty canvas to box-select nodes. The rectangle previews the area until release. Only the visible portions of measured cards that overlap the rectangle count. Press Escape to cancel. Hold Space and drag or use the middle button to pan Graph. Node and wire drags keep the viewport fixed. The lower-left hint lists layer switching, Monitor visibility, node mirroring and canvas panning. Use **Window controls → Shortcut hints** to hide or restore it. Workbench remembers the choice in the current browser.

Drag the grip on a port card to reorder it on its side, or focus the grip and use Up and Down. Save the canvas layout to keep the order. A side with one port needs no grip. The canvas draws a local action call from the caller to the provider's request port. The saved action binding still selects the provider by its result port.

<!-- doc-links:start -->
[doc:design.isos]: <../isos.md>
[doc:design.isos.ui.source]: <ui.md>
[doc:design.isos.ui.webui:zh]: <../../../../docs_cn/specs/core/isos/workbench_cn.md>
[doc:interfaces.server.isos.catalog-http-api]: <../../../api/server/isos.md#doc-interfaces-server-isos-catalog-http-api>
[doc:interfaces.server.isos.get-apiisosv1graph-poolnamelayout]: <../../../api/server/isos.md#doc-interfaces-server-isos-get-apiisosv1graph-poolnamelayout>
[doc:interfaces.server.isos.packages-http-api]: <../../../api/server/isos.md#doc-interfaces-server-isos-packages-http-api>
[doc:node.isos-system.transfer]: <../../node/isos/system/transfer.md>
[doc:node.isos-ui.model]: <../../node/isos/ui/model.md>
[doc:node.isos-ui.text]: <../../node/isos/ui/text.md>
[doc:nodes.eos.dispatcher]: <../../node/eos/dispatcher/parts.md#doc-nodes-eos-dispatcher>
[doc:nodes.isos.ui.monitor.camera-control-source]: <../../node/isos/ui/monitor.md#doc-nodes-isos-ui-monitor-camera-control-source>
[doc:packages]: <../../../start/packages.md>
<!-- doc-links:end -->
