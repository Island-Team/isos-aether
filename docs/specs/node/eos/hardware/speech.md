# Speech

[中文][doc:node.ei-bridge.output:zh] | [EOS hardware][doc:nodes.eos.hardware] > Speech

The built-in `eos.hardware.speech.speak@v0.2` forwards model replies to Workbench. Place it at `eos/<instance>/hardware/speech/<id>` and connect the `speech` output of Mission or Llama. The MuJoCo demo uses Mission so Python cell displays reach Chat with either supported inference provider. The EOS owner supplies the run-scoped transcript to IsOS over its private interface.

<a id="bridge_output"></a><a id="bridge_output--cognition--intent"></a><a id="bridge--output"></a><a id="bridge_output--forwarder"></a><a id="forwarder"></a><a id="bridge_output--eibridgeoutputforwarderv02"></a><a id="eibridgeoutputforwarderv02"></a><a id="eibridgeoutputmodel_monitorv02"></a>

## Ports

The selected EI node sends the operator-facing message by Unix socket event. EOS Speak forwards the text to Hear Text over the admitted Unix socket event route.

**`text`**, input, required, EOS/IsOS shared `text_message@v0.1`\
Receives one source-attributed completed reply.

**`speak_text`**, output, optional, shared `string@v0.1`\
Publishes the reply text.

**`history`**, output, optional, EOS `eos.speech_history@v0.1`\
Retains the latest ordered transcript for the owner’s monitor read.

## Types

The linked datatype contracts own JSON serialization. The examples use protobuf text notation for the corresponding fields.

**`text`**, [Shared cognition datatype contract][doc:types.cognition]

```textproto
message_id: "goal-1"
source_id: "ei/cognition/model/llama"
source_time: "2026-12-15T00:00:00Z"
sequence: 0
text: "Ready."
```

**`speak_text`**, [Shared cognition datatype contract][doc:types.cognition]

```textproto
"Ready."
```

**`history`**, node-owned bounded array of `text_message@v0.1`

```textproto
messages [{
  message_id: "goal-1"
  source_id: "ei/cognition/model/llama"
  source_time: "2026-12-15T00:00:00Z"
  sequence: 1
  text: "Ready."
}]
```

## Limits and safety

Blank replies and repeated IDs within the retained history produce no publication. Each accepted reply receives an ascending sequence within the run. The transcript retains up to `retained_messages` items (1–32, default 16), with a 128 KiB encoded budget. Oldest entries leave first. Stop clears the transcript and closes the run-fenced read.

## Links and verification

[Node declaration](../../../../../crates/eos-builtin-nodes/hardware/speech/speak.rs), [Workbench text nodes][doc:node.isos-ui.text], [EOS owner API][doc:interfaces.server.eos].

<!-- doc-links:start -->
[doc:interfaces.server.eos]: <../../../../api/server/eos.md>
[doc:node.ei-bridge.output:zh]: <../../../../../docs_cn/specs/node/eos/hardware/speech_cn.md>
[doc:node.isos-ui.text]: <../../isos/ui/text.md>
[doc:nodes.eos.hardware]: <../hardware.md>
[doc:types.cognition]: <../../../../api/type/cognition.md>
<!-- doc-links:end -->
