# IsOS UI 目标文件结构

[English][doc:design.isos.ui.source:en] | [工作台设计][doc:design.isos.ui.webui] > IsOS UI 源码结构

浏览器工作台与基于 Ink 的终端客户端共用 IsOS 管理器协议。目标结构按功能组织工作台代码，将职责相同的小文件合并。

## 目录树

下方列出目标源码、静态入口页和构建脚本。根目录的配置和依赖文件继续放在项目根目录。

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
    ├── types.ts
    ├── env.d.ts
    ├── assets/
    │   └── brand/
    │       └── IslandTeam.png
    ├── tui/
    │   └── index.tsx
    ├── components/
    │   ├── ui/
    │   │   ├── CollapsibleFieldset.tsx
    │   │   ├── ControlInput.tsx
    │   │   ├── ExplorerFolderIcon.tsx
    │   │   ├── StructuredValue.tsx
    │   │   └── ToggleButton.tsx
    │   └── isos/
    │       ├── IsosHome.tsx
    │       ├── SettingsPage.tsx
    │       ├── WorkspaceLayers.tsx
    │       ├── preferences.ts
    │       ├── workbench.scss
    │       ├── graph/
    │       │   ├── NodeGraphManager.tsx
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
    │           └── PackageLibrary.tsx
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

## 合并与移动清单

表中路径均相对于 `ui/src/`。重构完成后，相应代码由目标文件拥有。

| 目标 | 移动或合并 |
| --- | --- |
| `components/isos/WorkspaceLayers.tsx` | 将工作区文本选择逻辑移入处理鼠标和键盘事件的工作区层。 |
| `components/isos/graph/NodeGraphManager.tsx` 和 `GraphInspector.tsx` | 管理器负责版本和草稿协调。将节点配置、部件绑定与池写入编辑移入检查器。可复用的设置编辑器和节点限制控件保留为独立组件。 |
| `components/isos/graph/GraphPlanes.tsx`、`FlowNode.tsx` 和 `GraphPorts.tsx` | 将画布网格移入平面视图，卡片定位移入节点组件，端口角色解析移入端口渲染组件。显示与保存共用同一套布局计算。 |
| `components/isos/graph/EdgeInspector.tsx` 和 `edge-editing.ts` | 将 IDL 与 QoS 面板合并为一个检查器。连线查找、诊断匹配与 QoS 编辑共用一个模块。 |
| `components/isos/graph/CatalogSelector.tsx` 和 `graph-validation.ts` | 将选项选择和刷新状态归入选择器模块。草稿校验标记和 Apply 前的校验流程放在校验模块。 |
| `components/isos/deployment/deployment-control.ts` 和 `deployment-feedback.ts` | 将 Run 和 Stop 的防护逻辑归入共享命令模块。阶段检测及启动、Run 和 Stop 反馈放在同一个展示模块。 |
| `components/isos/monitor/VisionCanvas.tsx` 和 `monitor-windows.scss` | 将相机输入与会话 hook 放在 Vision 画布中。将机械臂样式合入监控样式，通知布局保留在 `workbench.scss`，使监控样式可以随功能加载。日志样式与日志面板放在一起。 |
| `components/isos/packages/PackageDiscovery.tsx` 和 `PackageLibrary.tsx` | 发布详情归入发现界面，已安装软件包更新视图归入软件包库。来源管理和配置保留为独立工作流。 |
| `services/isos/node-graph.ts`、`packages.ts` 和 `deployment.ts` | 图请求负责图文档、布局、目录、校验和 Apply。发现、配置、获取与卸载请求移入 `packages.ts`。Run、Stop、就绪状态、健康及版本请求移入 `deployment.ts`。规范路径解析和已保存版本订阅归入图请求模块，运行状态订阅归入部署客户端。 |
| `services/isos/transport.ts`、`logs.ts`、`monitor.ts`、`node-events.ts` 和 `vision.ts` | 信封解码归入传输模块，日志读取和格式化归入日志模块，机械臂和模型观测请求归入监控模块。事件标识和输入请求归入节点事件模块，相机请求和二进制帧解码归入 Vision。 |
| `styles/_canvas-card.scss` | 将图编辑和监控共用的卡片样式移入公共样式目录。 |

公共样式负责画布卡片表面、焦点环、浮层面板和滚动内容。布局、尺寸、端口形状和交互状态保留在所属功能的样式表中。工作台和设置页共用外壳样式表。

图和软件包调用共用现有的精确软件包标识。图读写使用当前扁平格式及规范节点路径。布局保存保留布局版本，部署控制保留已保存版本和运行防护。调用方完成切换后删除退役 UI 格式的适配器，保留不受支持输入的拒绝测试以及当前 [IsOS 服务端 API][doc:interfaces.server.isos] 的覆盖。

组件测试按功能目录放在 `tests/ui/components/isos/`，API 测试保留在 `tests/ui/services/isos/`，终端测试保留在 `tests/ui/tui/`。移动文件时直接更新导入路径。

工作台各视图通过 `deployment-control.ts` 共用一个运行状态读取器。图编辑器一起记录已保存文件及修订，Save、Apply 和 Run 共用同一个按修订校验的写入流程。仅保存布局时使用布局修订。设置检查器通过 `SettingEditor.tsx` 渲染普通目录字段，Dispatcher 绑定和池设置使用各自的专用编辑器。

## 验证

在 `ui/` 中运行 `npm run typecheck`、`npm test` 和 `npm run build`。构建会验证本地版及托管版浏览器产物，并构建终端客户端。

**布局验证（2026-12-15）。** 首次布局重构将 `ui/src/` 的文件数从 100 减至 77。420 项 UI 测试全部通过，包括所选连线的优先级编辑流程。两个浏览器目标及 TUI 的生产构建均通过。对比合并前后的编译 CSS，487 个选择器和媒体查询范围内的声明及各选择器内的声明顺序一致。

复用整理将 `ui/src/` 的文件数从 77 减至 74，源码净减 283 行。工作台和设置页共用一个样式表，图和部署的辅助逻辑分别归入对应服务模块。

工作流重构使源码净减 144 行，文件数保持为 74。422 项 UI 测试全部通过，包括共享状态回退及保存图期间发生编辑的场景。两个浏览器目标及 TUI 构建均通过。

<!-- doc-links:start -->
[doc:design.isos.ui.source:en]: <../../../../docs/specs/core/isos/ui.md>
[doc:design.isos.ui.webui]: <workbench_cn.md>
[doc:interfaces.server.isos]: <../../../api/server/isos_cn.md>
<!-- doc-links:end -->
