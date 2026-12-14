# Workbench design

[中文][doc:design.isos.ui.webui:zh] | [Graph deployment and process supervision][doc:design.isos] > Workbench design

The Workbench gives operators a browser interface for editing graphs, controlling deployments, and monitoring a live run. The browser owns its draft state and how it presents data. IsOS and runtime owners provide saved, admitted, and live state.

See the [UI source structure][doc:design.isos.ui.source] for entry points and where to place new code.

The main panes use a single reading column. Each opens with its purpose or current state, then presents details and editing controls. Buttons use the shared Workbench style.

**UI dependency verification (2026-12-12).** From `ui/`, `npm ci --engine-strict --strict-peer-deps` completed without deprecation warnings and `npm audit` reported zero vulnerabilities. `npm test` passed 426 tests, and `npm run build` verified both browser bundles and built the TUI. A loopback smoke test started `npm run dev` and retrieved the HTML, its entry scripts and favicon, a fallback route with `Accept: text/html`, and `/isosui-runtime.json`.

## Graph editor

<a id="owner-projections-and-editor-state"></a>

The top-left version display shows the open graph’s format version and the connected IsOS manager version.

Press **Tab** to switch between Graph and Control. Graph contains the canvas and draggable Monitor windows. Control opens as a centered window with a compact sidebar. The Control sidebar buttons open Graph controls, Node library, Wiring guide and Settings in the main pane. Adding an EOS node uses the graph’s existing EOS instance or creates the first one automatically. The Control window toolbar contains the graph and plane picker plus Save, Reload, New and Check. The screen header keeps canvas and deployment tools in view. Left-click operates the foreground layer and right-click operates the background layer. The most recently clicked layer receives keyboard input and middle-button gestures.

**Canvas planes.** Main opens with the current graph. Memory and Pool start empty. Move a node with **Graph plane** in its inspector, or add a node on the destination plane. An existing connection across planes ends at a fixed, unselectable via on each side. Each via names the other plane and shows the remote port on hover. The wire keeps its declared ports and data path. To create a connection across planes, wire the nodes together on one plane and then move one of them. Dragging, arrow-key movement, and cursor placement snap to the 20-unit canvas grid. Save the file to share plane assignments with other browsers.

**Canvas verification.** From `ui/`, `npm test -- --maxWorkers=2` passed 431 tests and `npm run build` built both browser bundles and the TUI. From the repository root, `cargo test -p isos-server --bin isos app::server::routes::graph_pool::` passed six tests for layout round trips, custom planes and revision fencing.

The browser owns unsaved graph drafts and local panel geometry. IsOS owns saved bytes, exact package inventory, revisions, admission and deployment identity. EOS owns live actuator admission and observation. The terminal client consumes the same owner state through shared services. Neither client can redefine readiness or Stop outcomes.

**Package drafts.** **New package graph** creates an empty current-format graph locally, independently of the disk demo and saved graph. A conflicted demo does not prevent creating a new package graph; saving still requires a new pool name, and Apply retains normal verification.

**Hardware node IDs.** The editor suggests the next available ID when adding EOS hardware. Manipulators use `arm-0`, `arm-1` and so on across packages. The suggested ID identifies the graph node. The adapter still uses its declared device selector.

**Software demo.** Select `demo` from the graph pool to open the graph and its layout. This graph connects a built-in button to EI activation and requires no external package or EOS instance. Load, save, Apply, and Run remain separate actions.

The Package library can display installed releases while the owner services are offline. If Graph reports `selected_catalog_unavailable`, you can still edit and save the current-format draft. Use the inspector’s authored and undeclared fields to repair a draft when a definition is unavailable. Check the owner health badges and the manager logs if IsOS cannot load the [selected node definitions][doc:interfaces.server.isos.catalog-http-api].

Workbench opens the remembered or default graph-pool file and its saved positions and mirror settings before loading the catalogs. Positions and mirrors can be changed and saved while packages are missing or owners are offline. **Save file** writes only the layout when those are the only changes. **Check graph** can still request diagnostics for a current-format graph. Guided controls that need node definitions wait for the catalog. Check, Apply, and Run submit the draft to the server for validation and admission.

Workbench reads the active graph and its selected node definitions together. It uses those definitions for an open pool file only when the file name and revision match the snapshot. Other graph-pool files use the global catalog, including built-in EI declarations read independently of the active graph and its packages. Late catalog responses leave the open file and unsaved geometry in place. Package inventory, health and readiness load independently.

A missing optional metadata array is an empty presentation collection, never inferred runtime authority. Adapter choices originate from the owner-validated draft: stale choices remain visible but disabled until a current response arrives. Selection copies stable IDs and declared settings, never a private service endpoint.

**Dependency failures and retry.** A package or selected catalog failure preserves the canvas and saved graph with an actionable diagnostic. Draft editing and saving remain available. Workbench reports each unresolved definition with its node type and exact package pin, when present. The Logs panel records each catalog notice and each graph validation error and warning. While Graph and the browser tab are visible, unavailable catalogs, draft options or failed initial graph reads retry every five seconds, without overlapping an unfinished scheduled read or exhausting an attempt count. Recovery clears the temporary fault and updates only revision-checked catalogs, preserving unsaved graph and layout edits. Successful HTTP replies with unavailable selected choices also keep retrying; the diagnostic identifies the first unavailable node, setting, value and provider reason. Retries wait for an in-flight options read instead of periodically cancelling slow reads. Failed recovery keeps retrying; hiding, unmounting or successful recovery stops scheduled retries. Background reads never replay Apply, Run or command publication.

<a id="catalog-rates-and-visual-semantics"></a><a id="part-node-cards"></a>

**Single-part Dispatcher configuration.** In the configuration pane in the Control layer, set the hardware, command input, and direct or delta mode. Their fixed command handles reflect the selected hardware output and configured input representation. Binding and mode edits preserve graph revision fencing. Already-owned hardware and hardware from another EOS instance are unavailable for selection. Incompatible producer edges must be corrected when the selected input contract changes. Detailed joint directions remain saved node configuration, not browser-only layout state. The [part-node contract][doc:nodes.eos.dispatcher] defines supported modes and conversion semantics.

<a id="node-settings-and-limit-inspection"></a>

**Node profile.** The inspector shows the node’s path, type, lifecycle, ports, and runtime information first. The saved profile settings follow in a fixed order: Identity, Node parameters, Hardware configuration, graph placement and connections, Hardware limits, Resources and pools, and Advanced. Groups appear when their fields apply. A guided editor owns the fields it edits, so those fields are omitted from the generic editor. Records and arrays render recursively as fields and lists.

Resource readers expose every field in the shared resource-binding schema, including freshness, leases, copies, borrowed bytes, handles, tasks, waiters, rates and release grace. Related pools expose sample size, capacity, history and freshness; the selected EOS instance exposes its total budget. Editing one value preserves unrecognized fields and other EOS instances. Adapter nodes show observation, health and movement fields even when unset. Camera sampling shows the authored value or catalog default for the declared capture setting. Model image/request budgets appear through their registered settings, without browser defaults.

Transport and payload descriptors, including nested schema bounds, are read-only contract data. The inspector uses individual fields for authored values and preserves adjacent configuration when a field is edited or cleared. Identity changes use the node identity controls. Draft changes still require graph validation and Apply; viewing or editing this panel does not change the running owner or grant actuator admission.

<a id="graph-interaction-and-configuration"></a>

The selected file and revision remain bound to the draft. Restoring the last browser-selected pool file falls back to the demo or first available file. Switching files or exact package pins protects unsaved work. Saving replaces the bound file; a missing file requires a new name. Apply uses the exact saved revision for an unchanged named graph. For a changed draft, the editor saves only after a passing Check and can reuse a result for the same draft and catalog scope. The manager verifies admission for the saved revision. A newer draft or validation refusal prevents that request. If a save has already completed, its revision remains the saved checkpoint and newer edits remain unsaved. Returning browser focus or tab visibility preserves a healthy catalog, draft choices and graph-check results without another catalog request. An unavailable catalog retries on return through the same nonoverlapping recovery path as the five-second timer. Explicit reload and package-change events still refresh the catalog, preserving the canvas until a response passes revision checks; external package refresh does not replace unsaved graph bytes. A rendering failure keeps Logs and Retry display accessible without reloading the page.

**Focus recovery verification (2026-11-29).** From `ui/`, `npm test -- --run ../tests/ui/components/isos/graph/NodeGraphManager.selected-catalog.test.tsx` passed 39 cases, including unchanged focus/visibility, nonoverlapping unavailable-catalog recovery and package-change invalidation. The saved-graph subscription adds four cases for unchanged reconnects, changed revisions and offline recovery. The full UI suite passed 354 tests; `npm run build` passed type checking, both browser builds and the TUI build.

**Inspection.** Hover opens a node information card after about half a second; focus or its information button opens it immediately. Touch uses the same button. Cards separate catalog and instance descriptions and show live health only when reported by its owner. They stay inside the viewport without blocking dragging or wiring. Selecting or dragging raises a node above its neighbors. R swaps the selected node's port sides and wire endpoints as local geometry only.

**Port shapes.** Each card uses a flat layer color. Compact ports keep wider pointer targets, and wires remain selectable along a wider hit area. The card shows the versioned type using ` > ` between catalog segments, followed by the node ID, label, and ports. A **Sub** input cuts into the card edge and a **Pub** output projects from it. Service ports stack two standard-sized marks and action ports stack three, with one connection anchor per endpoint. The card shows response details within the endpoint. A response with an independently wired consumer retains its source handle. Shared handles appear once. Mirroring preserves the bindings.

Port colors identify payloads. Wire color indicates priority and its pattern indicates the frequency cap. Static declarations have a dashed outline. Hover over a handle to see its glow, carrier, and delivery mode. Starting a wire highlights candidate cards and handles using the same local compatibility rules as graph editing. IsOS still verifies the route on drop. If the graph enables a debug endpoint missing from the selected definition, the card names it. These visual cues grant no runtime authority.

The node information card and inspector pair each declared service request and reply, and each action goal, result and optional feedback. Port names and payload types come from the exact catalog definition selected for the instance. The endpoint details show the draft's debug opt-in. For an unchanged graph in an active run, the inspector can check availability through the same node-debug API as the CLI. Results are bound to the selected node, run and revision.

**QoS editing.** Selecting a wire and checking the graph obtains owner-confirmed route classification. Only an admitted eligible nonfixed edge offers priority editing. Port rates remain source declarations and destination preferences; the destination inspector edits the latter. Committing a change invalidates route authority, so another check is required before a further QoS edit. Invalid values block saving. Exact ranges and scheduling meaning belong to the graph contract.

**Settings.** Select a node to edit required and optional settings in the configuration pane in the Control layer. Simple settings appear as direct controls labeled by their keys. Field notes show the declared defaults, and Boolean settings use toggle buttons. Expand groups to edit structured settings. An override appears only after editing, and resetting removes it. Stale owner choices remain visible but disabled while the current draft resolves. A failed refresh shows a repair reason. Enter/Space operate controls, Escape closes the card, and the full inspector retains ports and diagnostics.

**Package library.** Node and package views share one inspector. Node view groups by core/layer/group/node and exact package pin; package view includes installed releases without nodes and narrows contributions to the selected pin. Switching views does not change inspection. A contributed node carries its exact pin. Package configuration drafts survive other selections; changing pins protects dirty state. Reload rereads saved configuration, while Refresh rereads inventory/catalogs. Typed fields and Raw TOML share the observed configuration revision; saving uses that revision and cannot alter an active run.

The package library reads named and UUID receipts in one request and keys configuration by the exact installed slot. It labels UUID releases with their Center and UUID. Find a UUID-selected package’s node definitions in the bound graph’s catalog. When the installed slot and its content digests match the saved graph, the configuration panel sends that graph revision for Check. IsOS verifies the complete package binding, including a reviewed historical successor when applicable. Other installed releases use draft Check.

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

Home loads graph, package inventory, setup and readiness independently of runtime observation. The shell, Home, Graph and Monitor share the Workbench process status and owner health. Graph validation can proceed while owner health is displayed. Run and Stop still read fresh status at their command boundaries.

The workbench keeps a fixed-height message line at the bottom, including when empty. Workbench notices from Home, Graph and deployment appear once in this line. Startup notices link to Logs. Info is green, warnings are yellow, and errors are red. Scroll horizontally to read long or overlapping notices. The Graph header displays owner health from the shared runtime observation. Starting, Idle, Running and Unavailable describe observed owner state. A starting owner shows its current launch target on the badge. Open it for the process inventory and per-target status. The progress bar uses the fraction of known launch targets that are ready. As an owner discovers targets, the denominator can grow. The bar reaches 100% once launch succeeds and all targets are ready. EI identifies in-process nodes separately from subprocesses. Identity and deployment readiness requests start alongside graph loading. The Graph page rechecks deployment readiness on a saved revision change, Apply, a package change, or an explicit graph refresh. Live owner status updates independently. The badge shows when readiness is being checked, and its details can show the setup binary path and version before deployment verification completes. A ready setup server in idle state does not show runtime launch progress.

**Readiness.** A slow catalog read is not cancelled by the background timer. Invoke remains disabled until saved graph, selected catalog, process and discovery agree. Missing optional inputs produce addressed warnings; they do not invent data or routes.

> **Tip:** After repairing a graph, Apply it again before running the new path.

**Status cadence.** Visible views share one status stream; hiding the tab closes it. Before a stream snapshot arrives and after a disconnect, one Workbench poller reads process status and owner health every 1.5 seconds, with up to one request of each kind in flight. A stream snapshot supersedes pending HTTP reads. Saved graph changes have a separate 30-second fallback. On visibility return, the shell waits for the reconnected status stream to report a changed saved revision before rereading an already loaded graph. An initial unavailable graph can retry immediately, and offline polling retains its 30-second fallback. Streamed saved-revision changes trigger graph refresh. Late responses cannot overwrite a newer refresh or lifecycle operation. Home sends the saved revision currently displayed, and reported owner/run mismatches remain explicit.

**Result display.** Sending is local pending state. A failed send without a correlated reply retains its ID as submission outcome unavailable. A failed later read retains the last known owner state as result unavailable; paused progress shows a Refresh action, never implied completion. Draft changes block new submissions but cannot invent a terminal outcome for an existing command. Command IDs and log correlation IDs are different identities: prefill a log filter only from a valid correlated owner event; otherwise show the command ID separately and open unfiltered current-run logs.

**Log display.** The first current-scope ready/failure anchor stays above filters and may remain pending. Empty filtered results are not evidence of success or a retention gap. Scope unavailability retains old rows marked stale while live status recovers identity; the browser never substitutes a manager session for a deployment run. Stop preserves the selected run until a new run is admitted. Explicit Stop refusal, unavailable response and unconfirmed proof have separate labels.

## Monitor and camera input

<a id="monitor-workspace-and-camera-input"></a><a id="scope-and-current-implementation"></a>

**Scope and current implementation.** Monitor windows sit on the Graph canvas alongside node cards. Press **H** to hide or show all open Monitor windows together. Each camera monitor node in the graph open in the editor gets a labeled view. Select and open `demo-mujoco` in the Graph Pool to see its Free camera view. The view shows its status before launch, then streams when the selected graph matches the active run and IsOS admits the binding. Use the **Windows** list in the Window controls card to show or hide cameras, logs, chat, model status, process status and graph diagnostics. Logs can be opened before launch and after Stop. Windows use the same card styling as graph nodes. Drag a title to move a card or its lower corner to resize it. Both controls accept arrow keys. The browser saves position and size per robot. Open Settings to change card opacity or reset positions and sizes. The log window reads persisted core and browser diagnostics through one IsOS stream. Browser diagnostics appear after IsOS writes them to its log files.

**Chat discovery.** Monitor finds the connected [text nodes][doc:node.isos-ui.text] in the selected graph. A `speak_text` node connected to one Environment enables the composer. A `hear_text` node connected to the speech bridge enables incoming messages. Both appear together in one floating Chat panel when both routes exist. Multiple senders or receivers require a selection for that direction. Sending submits plain text once without a Start request. Response polling runs once per second while visible and deduplicates retained messages by source and message ID. The panel shows up to 64 incoming and locally accepted outgoing messages. Changing endpoints, Run or revision clears the conversation.

`isos.ui.model.monitor@v0.2` consumes only the `result` and `info` outputs of one EI inference node (generic infer or llama) through an explicit `ei.bridge.output.model_monitor@v0.2` carrier. The demo relays `result` through [Parse][doc:nodes.ei.bridge.command] and connects `info` directly. The result shows model text; request info shows identity, status, model, input/output/total tokens, elapsed time, finish reason and errors. Unavailable values display “—”. Run or revision mismatch clears data. Camera and model monitoring can continue during a degraded run while the manager reports data admission open. The [node contract][doc:nodes.isos.ui.monitor] owns exact connections and payload constraints.

Camera viewing retains the admitted camera → Vision egress → `isos.ui.monitor.camera@v0.2` binding and binary JPEG subscription. Ordinary cameras remain read-only; only a source whose virtual-view capability EOS confirms can be controlled. Click a live free-camera image to acquire mouse capture and a short control session. Mouse movement changes direction, WASD translates relative to the view, Shift boosts speed and Escape exits. Control leaves physics stepping, agent cameras and actuators unchanged. Blur, hiding, capture loss, disconnect, Stop and run replacement clear input and release control; reconnect never resumes it automatically. Unsupported or denied mouse capture uses a focused WASD mode with drag-to-look; Escape still releases it. Vision lists stream and frame metadata under **Details**. A compact hint in the lower-right corner of a controllable feed shows the camera shortcuts.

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

The Web client keeps every preference it owns in one record, `isosui:preferences:v1`, managed by the Settings page instead of scattered browser keys. The record holds the theme (`system`, `light` or `dark`), the accent, the interface language, the default page, whether to restore the last page, and that last page. Each field is validated on read: a corrupt record, an unknown value or an unavailable storage falls back to the defaults instead of blocking the launch.

**First launch.** With no stored record and no `?page=` in the URL, the client opens the node graph (2D). Later launches resolve the page in this order: an explicit `?page=` in the URL, then the remembered page while **remember the last page** is enabled, then the default page. A URL prefix (`/en/` or `/cn/`) still decides the interface language before the stored preference and the browser language.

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

On a narrow portrait screen, Workbench asks the operator to rotate the device or use a larger display. The prompt retains the deployment Stop control. Fieldsets start collapsed and animate unless reduced motion is enabled. Use **Add node** in the unified library to add nodes. The Control inspector holds node settings, hardware and resource bindings, port rates, and pool writer configuration.

Drag with the middle button to pan when Graph has keyboard focus. Drag with the left button to select text in the foreground or with the right button to select text behind the grid. Right-click a background text field to type into it, or drag a background Monitor window by its title using the right button. Press Escape to return keyboard focus to the foreground. The lower-right hint shows the layer shortcut.

<!-- doc-links:start -->
[doc:design.isos]: <../isos.md>
[doc:design.isos.ui.source]: <ui.md>
[doc:design.isos.ui.webui:zh]: <../../../../docs_cn/specs/core/isos/workbench_cn.md>
[doc:interfaces.server.isos.catalog-http-api]: <../../../api/server/isos.md#doc-interfaces-server-isos-catalog-http-api>
[doc:interfaces.server.isos.packages-http-api]: <../../../api/server/isos.md#doc-interfaces-server-isos-packages-http-api>
[doc:node.isos-ui.text]: <../../node/isos/ui/text.md>
[doc:nodes.ei.bridge.command]: <../../node/ei/bridge/command.md>
[doc:nodes.eos.dispatcher]: <../../node/eos/dispatcher/parts.md#doc-nodes-eos-dispatcher>
[doc:nodes.isos.ui.monitor]: <../../node/isos/ui/monitor.md>
[doc:nodes.isos.ui.monitor.camera-control-source]: <../../node/isos/ui/control.md#doc-nodes-isos-ui-monitor-camera-control-source>
[doc:packages]: <../../../start/packages.md>
<!-- doc-links:end -->
