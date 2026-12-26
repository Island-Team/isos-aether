# IsOS UI target file structure

[中文][doc:design.isos.ui.source:zh] | [Workbench design][doc:design.isos.ui.webui] > IsOS UI source structure

The browser Workbench and the Ink terminal client share the IsOS manager protocol. The target groups Workbench code by feature and merges small files when they serve the same responsibility.

## Directory tree

The tree lists the target source files, static entry page, and build scripts. Root configuration and dependency files stay at the project root.

```text
ui/
├── public/
│   └── index.html
├── scripts/
│   ├── build-tui.mjs
│   ├── verify-bundles.mjs
│   └── write-manifest.mjs
└── src/
    ├── index.tsx
    ├── App.tsx
    ├── hooks/
    │   ├── useNavigation.ts
    │   └── useDeploymentStop.ts
    ├── pages/
    │   ├── SettingsPage.tsx
    │   └── settings.scss
    ├── types.ts
    ├── env.d.ts
    ├── assets/
    │   └── brand/
    │       ├── isos-mark.svg
    │       ├── isos-lockup.svg
    │       └── isos-lockup-dark.svg
    ├── tui/
    │   └── index.tsx
    ├── components/
    │   ├── layout/
    │   │   ├── WorkbenchHeader.tsx
    │   │   ├── WorkbenchMenu.tsx
    │   │   └── workbench.scss
    │   ├── ui/
    │   │   ├── CollapsibleFieldset.tsx
    │   │   ├── ControlInput.tsx
    │   │   ├── ExplorerFolderIcon.tsx
    │   │   ├── StructuredValue.tsx
    │   │   └── ToggleButton.tsx
    │   └── isos/
    │       ├── WorkspaceLayers.tsx
    │       ├── preferences.ts
    │       ├── graph/
    │       │   ├── NodeGraphManager.tsx
    │       │   ├── GraphControlNav.tsx
    │       │   ├── _graph-toolbar.scss
    │       │   ├── GraphInspector.tsx
    │       │   ├── GraphPoolExplorer.tsx
    │       │   ├── GraphPlanes.tsx
    │       │   ├── GraphErrorBoundary.tsx
    │       │   ├── FlowNode.tsx
    │       │   ├── GraphPorts.tsx
    │       │   ├── NodeDetails.tsx
    │       │   ├── NodeLimitsInspector.tsx
    │       │   ├── SettingEditor.tsx
    │       │   ├── CatalogSelector.tsx
    │       │   ├── EdgeInspector.tsx
    │       │   ├── edge-editing.ts
    │       │   ├── graph-canvas-state.ts
    │       │   ├── graph-validation.ts
    │       │   ├── node-extensions.ts
    │       │   ├── node-graph-edits.ts
    │       │   ├── node-visuals.ts
    │       │   ├── graph-card.scss
    │       │   └── node-graph-manager.scss
    │       ├── deployment/
    │       │   ├── CoreStatusBadge.tsx
    │       │   ├── DeploymentPanel.tsx
    │       │   ├── deployment-panel.scss
    │       │   ├── deployment-control.ts
    │       │   └── deployment-feedback.ts
    │       ├── monitor/
    │       │   ├── MonitorPanel.tsx
    │       │   ├── ArmMonitor.tsx
    │       │   ├── ChatMonitor.tsx
    │       │   ├── GraphVision.tsx
    │       │   ├── IsosLogsPanel.tsx
    │       │   ├── ModelMonitor.tsx
    │       │   ├── UiMessages.tsx
    │       │   ├── VisionCanvas.tsx
    │       │   ├── log-cursor-state.ts
    │       │   ├── isos-logs-panel.scss
    │       │   └── monitor-windows.scss
    │       └── packages/
    │           ├── CatalogBrowser.tsx
    │           ├── PackageCenterSources.tsx
    │           ├── PackageConfigPanel.tsx
    │           ├── PackageDiscovery.tsx
    │           ├── PackageLibrary.tsx
    │           └── packages.scss
    ├── services/
    │   └── isos/
    │       ├── api-client.ts
    │       ├── transport.ts
    │       ├── node-graph.ts
    │       ├── packages.ts
    │       ├── deployment.ts
    │       ├── logs.ts
    │       ├── monitor.ts
    │       ├── node-events.ts
    │       ├── ui-messages.ts
    │       └── vision.ts
    └── styles/
        ├── global.scss
        ├── _buttons.scss
        ├── _canvas-card.scss
        ├── _controls.scss
        ├── _mixins.scss
        ├── _themes.scss
        ├── _variables.scss
        ├── _workbench-article.scss
        ├── css.d.ts
        └── fonts.css
```

## Consolidation map

Paths in this table are relative to `ui/src/`. Each destination owns the listed code after the refactor.

| Target | Move or merge |
| --- | --- |
| `index.tsx`, `App.tsx`, `hooks/` and `pages/` | The entry applies preferences before the first render. App composes the pages, header and Monitor windows and keeps graph drafts mounted between pages. Separate hooks own navigation and Stop confirmation. Page styles live beside their components. |
| `components/isos/WorkspaceLayers.tsx` | Keep the inactive layer inert and preserve its layout. Handle Tab switching and canvas gestures here. |
| `components/isos/graph/NodeGraphManager.tsx` and `GraphInspector.tsx` | Keep revision and draft orchestration in the manager. Move node configuration, part binding, and pool writer editing into the inspector. Keep the reusable setting editor and node limits controls as separate components. |
| `components/isos/graph/GraphPlanes.tsx`, `FlowNode.tsx`, and `GraphPorts.tsx` | Move the canvas grid into the plane view, card positioning into the flow node, and port role resolution into the port renderer. Reuse the same layout calculation for display and save. |
| `components/isos/graph/EdgeInspector.tsx` and `edge-editing.ts` | Combine the IDL and QoS panels in one inspector. Give edge lookup, diagnostic matching, and QoS edits one shared module. |
| `components/isos/graph/CatalogSelector.tsx` and `graph-validation.ts` | Put option selection and refresh state together in the selector module. Keep draft validation stamps and the validate-before-Apply sequence in the validation module. |
| `components/isos/deployment/deployment-control.ts` and `deployment-feedback.ts` | Merge Run and Stop fences into the shared command module. Keep phase detection and startup, Run, and Stop feedback in one presentation module. |
| `components/isos/monitor/VisionCanvas.tsx` and `monitor-windows.scss` | Keep the camera input and session hook with the Vision canvas. Fold arm styles into the monitor styles. Keep the shell notification layout in `workbench.scss` so the monitor stylesheet can load with its feature. Keep the log panel styles with the log panel. |
| `components/isos/packages/PackageDiscovery.tsx` and `PackageLibrary.tsx` | Keep release details with discovery and installed-package update views with the library. Retain separate source management and configuration workflows. |
| `services/isos/node-graph.ts`, `packages.ts`, and `deployment.ts` | Limit graph requests to graph documents, layouts, catalogs, validation, and Apply. Move package discovery, configuration, acquisition, and removal requests to `packages.ts`. Move Run, Stop, readiness, health, and version requests to `deployment.ts`. Keep canonical path parsing and saved-revision subscriptions with graph requests. Keep live runtime status subscriptions with the deployment client. |
| `services/isos/transport.ts`, `logs.ts`, `monitor.ts`, `node-events.ts`, and `vision.ts` | Put envelope decoding with transport, log requests and formatting with logs, and arm/model observation requests with monitor. Keep event identity and input requests with node events. Keep camera requests and binary frame decoding with Vision. |
| `styles/_canvas-card.scss` | Move the card styles shared between the graph and monitor to the common styles directory. |

The shared styles own the canvas-card surface, focus rings, elevated panels, and scrollable content. Keep feature layout, sizing, port geometry, and interactive states in their owning stylesheet. Workbench and Settings share the shell stylesheet.

Graph and package calls share the existing exact package identities. Graph reads and writes use the current flat graph format and canonical node paths. Layout saves retain the layout revision, and deployment controls retain their saved-revision and run fences. New package drafts start with the current empty graph. The editor rejects unsupported saved formats. Tests cover rejected inputs and the current [IsOS server API][doc:interfaces.server.isos].

Mirror the feature folders in `tests/ui/components/isos/`, keep API tests under `tests/ui/services/isos/`, and keep terminal tests under `tests/ui/tui/`. Update imports directly when moving files.

Workbench views share one runtime reader in `deployment-control.ts`. The graph editor records the saved file and revision together and uses one revision-checked write for Save, Apply, and Run. Layout-only saves use the layout revision. The settings inspector uses `SettingEditor.tsx` for ordinary catalog fields and keeps specialized editors for Dispatcher bindings and pool settings.

## Lifecycle dependencies

The lifecycle has a small directed acyclic graph of evidence dependencies. Build runs through the source build or release installation workflow. The browser observes its artifacts through the manager.

```mermaid
flowchart LR
    B["Build or install"] --> C["Global catalog"]
    B --> S["Saved graph + selected catalog"]
    C --> E["Graph editor"]
    S --> E
    E --> D["Changed draft"]
    D --> K["Draft Check"]
    K --> W["Revision-checked save"]
    W --> A["Manager Apply"]
    S --> A
    A --> L["Manager Run or Restart"]
    L --> R["Observed run and revision"]
    R --> M["Monitor"]
    R --> I["Interact"]
```

- **Snapshot.** One manager read pairs the bound pool name, saved revision, graph, and selected catalog. The global catalog loads independently. A failed catalog read leaves the graph available for inspection and editing.
- **Apply.** An unchanged named graph goes directly to Apply with its saved revision. A changed draft needs a passing Check before it is saved. Reuse a passing Check for the same draft generation and catalog scope. Apply verifies admission against the revision returned by Save. Layout has a separate revision.
- **Launch.** Run or Restart consumes the applied revision. The manager still checks that its bound graph, build artifacts, verified package inputs, and generated configuration are current. These can change after Apply completes. Stop fences pending startup.
- **Monitor and interact.** Resolve the selected known run against the exact saved and active revision once per view. Consumers keep their own visibility, data-admission, and port-permission rules. Commands and retained results carry the selected run identity. Refresh and retry update observations through a fresh pass through the graph.

## Verification

From `ui/`, run `npm run typecheck`, `npm test`, and `npm run build`. The build verifies the local and hosted browser bundles and builds the TUI.

**Layout verification (2026-12-15).** The first layout refactor reduced `ui/src/` from 100 to 77 files. All 420 UI tests passed, including the selected-edge priority workflow. The production build passed for both browser targets and the TUI. Comparing compiled CSS before and after consolidation matched the declarations and their per-selector order across 487 selectors and media scopes.

The reuse pass reduced `ui/src/` from 77 to 74 files and removed 283 net source lines. It kept Workbench and Settings styling in one stylesheet and consolidated graph and deployment helpers in their service modules.

The workflow refactor removed 144 net source lines and kept the file count at 74. All 422 UI tests passed, including shared status fallback and edits during a pending graph save. Both browser builds and the TUI build passed.

**Lifecycle verification (2026-12-15).** `npm test` passed 425 tests, including the same-read snapshot, Check reuse, saved-revision Apply, and run identity checks. `npm run build` passed for both browser targets and the TUI. From the repository root, `cargo test --locked -p isos-server --bin isos app::server::routes::graph` passed 20 manager route tests.

<!-- doc-links:start -->
[doc:design.isos.ui.source:zh]: <../../../../docs_cn/specs/core/isos/ui_cn.md>
[doc:design.isos.ui.webui]: <workbench.md>
[doc:interfaces.server.isos]: <../../../api/server/isos.md>
<!-- doc-links:end -->
