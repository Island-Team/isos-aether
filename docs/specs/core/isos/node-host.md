<a id="isos-node-sdk-runtime"></a>

# Built-in discovery and UI event hosting

[中文][doc:design.isos.sdk:zh] | [Graph deployment and process supervision][doc:design.isos] > Built-in discovery and UI event hosting

IsOS builds repository-owned Rust node declarations from `crates/isos-builtin-nodes/<layer>/<group>/<node>.rs`. The compiled registry contains the type declaration and factory. For UI event nodes, discovery also registers the leaf's event binding and callback. The same build includes the Workbench components that render their declared presentation metadata.

## Select and invoke a node

The server resolves the exact node path from the applied profile and checks the active run and saved revision. The registry selects the built-in type, validates its effective settings, and invokes its registered Rust handler. The handler produces a value for its declared output. Schema and byte bounds are checked before owner routing.

The button converts an admitted activation into its typed output. The text node produces the attributed operator submission. The manager preserves event identity across request and reply. A stale or stopped run closes event delivery. The receiver enforces its own route and admission. See the [UI SDK][doc:sdk.isos] for authoring and the [server contract][doc:interfaces.server.isos] for validation and HTTP behavior.

Source and installed builds ship the same compiled registry and component mappings. Build-time discovery reads trusted repository declarations. External package declarations are resolved by their admitted EI or EOS interface.

<!-- doc-links:start -->
[doc:design.isos]: <../isos.md>
[doc:design.isos.sdk:zh]: <../../../../docs_cn/specs/core/isos/node-host_cn.md>
[doc:interfaces.server.isos]: <../../../api/server/isos.md>
[doc:sdk.isos]: <node-sdk.md>
<!-- doc-links:end -->
