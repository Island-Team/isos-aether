<a id="isos-operator-input"></a>

# Button

[中文][doc:nodes.isos.ui.input:zh] | [IsOS UI nodes][doc:node.isos-ui] | [Trigger implementation](../../../../../crates/isos-builtin-nodes/ui/button/trigger.rs)

The built-in Workbench node `isos.ui.button.trigger@v0.2` sends one activation event per click from `isos/ui/button/<id>`.

<a id="isos-ui-button-group"></a><a id="button"></a><a id="button--button-group-interface"></a><a id="button-group-interface"></a><a id="doc-nodes-isos-ui-input-button-group-interface"></a><a id="ports-timing-and-defaults"></a>

## Ports

A click originates in Workbench. IsOS delivers the event to EI over a run-fenced `unix_socket` event route using protocol `isos/button-activation/1`. The client reads the result separately by event ID. Any resulting movement requires EOS Dispatcher admission.

**`activation`**, output, optional connection, `button_activation@v0.2`\
Publishes the activation on the admitted EI route when wired.

<a id="button_activationv02-payload-schema"></a>

## Types

The registered datatype owns the JSON wire encoding. The following protobuf text notation illustrates the fields.

**`activation`**, IsOS `button_activation@v0.2`. [Datatype contract][doc:types.button-activation]

```textproto
event_id: "click-1"
kind: "activate"
```

## Limits and safety

IsOS accepts events for the active run and exact applied graph revision. Confirmed deployment Stop fences delivery for that run.

**`activation`**. Use a fresh event ID for each click. The ID accepts 1–64 ASCII letters, digits, underscores, periods, or hyphens. IsOS rejects invalid paths, stale run or revision identities, and missing routes before owner delivery. A duplicate ID returns its recorded status without dispatching another activation. The output is click-driven.

The node has no settings.

## Links and verification

Check the trigger implementation for the declaration and validation rules. Use the server contract to verify event submission, duplicate handling and result lookup. [IsOS server contract][doc:interfaces.server.isos]

<!-- doc-links:start -->
[doc:interfaces.server.isos]: <../../../../api/server/isos.md>
[doc:node.isos-ui]: <../ui.md>
[doc:nodes.isos.ui.input:zh]: <../../../../../docs_cn/specs/node/isos/ui/button_cn.md>
[doc:types.button-activation]: <../../../../api/type/descriptors.md#doc-types-button-activation>
<!-- doc-links:end -->
