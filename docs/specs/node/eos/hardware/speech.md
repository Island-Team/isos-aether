# Speech

[中文][doc:node.ei-bridge.output:zh] | [EOS hardware][doc:nodes.eos.hardware] > Speech

The built-in `eos.hardware.speech.speak@v0.2` is a hardware speech endpoint. Connect Execute’s `speech` output to `text` to deliver an explicit Mission speech step. The EOS owner exposes the latest `speak_text` value to the bound Workbench receiver.

<a id="bridge_output"></a><a id="bridge_output--cognition--intent"></a><a id="bridge--output"></a><a id="bridge_output--forwarder"></a><a id="forwarder"></a><a id="bridge_output--eibridgeoutputforwarderv02"></a><a id="eibridgeoutputforwarderv02"></a><a id="eibridgeoutputmodel_monitorv02"></a>

## Ports

For each accepted message, EOS Speak publishes one plain string on `speak_text`.

**`text`**, input, required, EOS/IsOS shared `text_message@v0.1`\
Receives one source-attributed completed reply.

**`speak_text`**, output, optional, shared `string@v0.1`\
Publishes the reply text.

## Types

The linked datatype contracts own JSON serialization. The examples use protobuf text notation for the corresponding fields.

**`text`**, [Shared cognition datatype contract][doc:types.cognition]

```textproto
message_id: "goal-1"
source_id: "ei/cognition/model/openai"
source_time: "2026-12-15T00:00:00Z"
sequence: 0
text: "Ready."
```

**`speak_text`**, [Shared cognition datatype contract][doc:types.cognition]

```textproto
"Ready."
```

## Limits and safety

Blank input produces no output. Speak keeps no transcript. The owner’s latest-output read is scoped to the active run. Stop closes that read.

## Links and verification

[Node declaration](../../../../../crates/eos-builtin-nodes/hardware/speech/speak.rs), [Workbench text nodes][doc:node.isos-ui.text], [EOS owner API][doc:interfaces.server.eos].

<!-- doc-links:start -->
[doc:interfaces.server.eos]: <../../../../api/server/eos.md>
[doc:node.ei-bridge.output:zh]: <../../../../../docs_cn/specs/node/eos/hardware/speech_cn.md>
[doc:node.isos-ui.text]: <../../isos/ui/text.md>
[doc:nodes.eos.hardware]: <../hardware.md>
[doc:types.cognition]: <../../../../api/type/cognition.md>
<!-- doc-links:end -->
