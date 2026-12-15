# Transfer

[中文][doc:node.isos-system.transfer:zh] | [Workbench design][doc:design.isos.ui.webui] | [Input pin](../../../../../crates/isos-builtin-nodes/system/transfer/pin_in.rs), [output pin](../../../../../crates/isos-builtin-nodes/system/transfer/pin_out.rs), [shared declaration](../../../../../crates/isos-builtin-nodes/system/transfer/transfer.rs), [projection](../../../../../ui/src/components/isos/graph/GraphPlanes.tsx)

Workbench uses the built-in `isos.system.transfer.pin_in@v0.2` and `isos.system.transfer.pin_out@v0.2` profiles to show a graph connection across canvas planes.

## Ports

The registered profiles have empty input and output lists. Workbench projects one `passage` port on each side of an existing cross-plane edge and inherits its exact payload type. The underlying edge carries data directly between the two runtime nodes.

**`passage`** on `pin_in`, projected input, bound to the existing edge, inherited payload type\
Shows where the edge leaves the producing plane.

**`passage`** on `pin_out`, projected output, bound to the existing edge, inherited payload type\
Shows where the edge enters the consuming plane.

## Types

Both projected ports display the same type. The bound datatype owns serialization. For example, with a `string@v0.1` edge, each end represents the same JSON string. The example is a protobuf text scalar literal. [String datatype][doc:types.cognition]

**`passage`** on `pin_in`, inherited from the bound edge

```textproto
"Ready."
```

**`passage`** on `pin_out`, inherited from the bound edge

```textproto
"Ready."
```

## Limits and safety

The underlying producer and consumer own runtime delivery, admission and Stop. Workbench saves passage positions as layout.

**`passage`** on `pin_in`. A saved graph that selects the pin as a node receives `editor_projection_only` on validation.

**`passage`** on `pin_out`. The same validation applies to the receiving pin profile.

The profiles have no node settings.

## Links and verification

Check the declarations and Workbench projection for the empty registered port lists and inherited displayed types. See the Workbench design for layout editing and navigation. [Workbench design][doc:design.isos.ui.webui]

<!-- doc-links:start -->
[doc:design.isos.ui.webui]: <../../../core/isos/workbench.md>
[doc:node.isos-system.transfer:zh]: <../../../../../docs_cn/specs/node/isos/system/transfer_cn.md>
[doc:types.cognition]: <../../../../api/type/cognition.md>
<!-- doc-links:end -->
