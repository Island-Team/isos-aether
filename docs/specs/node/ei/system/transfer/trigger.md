# Trigger

[中文][doc:node.ei-bridge.input:zh] | [Transfer][doc:node.ei-system.transfer] | [`trigger`](../../../../../../ei/node/system/transfer/trigger/__init__.py)

The built-in `ei.system.transfer.trigger@v0.2` admits operator activation events for the EOS demo skill.

<a id="bridge_input"></a><a id="bridge_input--bridge--input"></a><a id="bridge--input"></a><a id="bridge_input--arm-status"></a><a id="arm-status"></a><a id="bridge_input--eibridgeinputarmstatusv02"></a><a id="eibridgeinputarm_statusv02"></a><a id="bridge_input--trigger"></a><a id="trigger"></a><a id="bridge_input--eibridgeinputtriggerv02"></a><a id="eibridgeinputtriggerv02"></a>

## Ports

Trigger receives and sends Unix socket events through the run-fenced owner interfaces.

**`activation`** on `trigger`, input, required connection, `button_activation@v0.2`\
Receives the click event at the EI owner boundary.

**`activation`** on `trigger`, output, optional connection, `button_activation@v0.2`\
Sends the activation over the admitted route to the EOS demo skill.

## Types

The linked contracts own JSON serialization. The examples use protobuf text notation for the corresponding fields.

**`activation`** on `trigger`, `button_activation@v0.2`. [Shared activation contract][doc:types.button-activation]

```textproto
event_id: "click-1"
kind: "activate"
```

**`activation`** on `trigger`, `button_activation@v0.2`. [Shared activation contract][doc:types.button-activation]

```textproto
event_id: "click-1"
kind: "activate"
```

## Limits and safety

Stop closes run-scoped delivery.

**`activation` input**. Owner admission checks the active run and revision.

**`activation` output**. The EOS Dispatcher must separately admit any command issued by the demo skill.

### Settings

**`ei.system.transfer.trigger@v0.2`**

<!-- ei-node:ei.system.transfer.trigger@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.system.transfer.trigger@v0.2:settings:end -->

## Links and verification

Compare trigger wiring with the [IsOS button reference][doc:nodes.isos.ui.input].

See the [arm observation input][doc:node.ei-cognition.input].

<!-- doc-links:start -->
[doc:node.ei-bridge.input:zh]: <../../../../../../docs_cn/specs/node/ei/system/transfer/trigger_cn.md>
[doc:node.ei-cognition.input]: <../../cognition/input.md>
[doc:node.ei-system.transfer]: <../transfer.md>
[doc:nodes.isos.ui.input]: <../../../isos/ui/button.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:types.button-activation]: <../../../../../api/type/descriptors.md#doc-types-button-activation>
<!-- doc-links:end -->
