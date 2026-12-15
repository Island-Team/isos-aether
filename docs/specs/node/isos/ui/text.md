# Text

[中文][doc:node.isos-ui.text:zh] | [IsOS UI nodes][doc:node.isos-ui] | [Hear](../../../../../crates/isos-builtin-nodes/ui/text/hear_text.rs), [Speak](../../../../../crates/isos-builtin-nodes/ui/text/speak_text.rs), [shared implementation](../../../../../crates/isos-builtin-nodes/ui/text/text.rs)

<a id="isos-ui-text-input"></a>

The built-in Workbench nodes `isos.ui.text.hear_text@v0.2` and `isos.ui.text.speak_text@v0.2` display EOS speech and send operator text. Wire either direction for a one-way panel, or both for a chat panel as in `demo-mujoco`.

## Ports

Each direction works independently. Both ports use `unix_socket` event delivery and protocol `shared/string/0.1`.

**`text`** on `hear_text`, input, required connection, `string@v0.1`\
Displays the `speak_text` output from the [EOS Speak][doc:node.ei-bridge.output].

**`text`** on `speak_text`, output, optional connection, `string@v0.1`\
Publishes the submitted string once. The submission endpoint requires exactly one authored connection to `hear_text` on [Environment][doc:nodes.ei.cognition.context].

## Types

The shared datatype owns the JSON string encoding. These protobuf text scalar literals illustrate the values.

**`text`** on `hear_text`, EI `string@v0.1`. [Datatype contract][doc:types.cognition]

```textproto
"Ready."
```

**`text`** on `speak_text`, EI `string@v0.1`. [Datatype contract][doc:types.cognition]

```textproto
"Begin the task."
```

## Limits and safety

Confirmed deployment Stop fences delivery for the run.

**`text`** on `hear_text`. The input requires a string. Speech becomes available in Monitor after delivery.

**`text`** on `speak_text`. Submissions must contain 1–16,384 characters, including at least one non-whitespace character. IsOS checks the active run and authored binding. EI Environment retains admitted event identities within its configured capacity. Retry with the same event ID and exact text. Draft edits emit nothing.

Both nodes have empty settings and event-driven ports.

## Links and verification

Check the declarations and shared implementation for direction, required connections and text validation. Check the server contract for submission and retry behavior. [Text submission endpoint][doc:interfaces.server.isos.text-input]

With the source binaries and EI environment prepared, run `ei/.venv/bin/python tests/rust/isos/mock_product_lifecycle.py --ui-events --evidence data/test/text-input` from the repository root. The fixture checks message 257, identical retries, conflicting text under a reused event ID, and confirmed Stop.

<!-- doc-links:start -->
[doc:interfaces.server.isos.text-input]: <../../../../api/server/isos.md#doc-interfaces-server-isos-text-input>
[doc:node.ei-bridge.output]: <../../eos/hardware/speech.md>
[doc:node.isos-ui]: <../ui.md>
[doc:node.isos-ui.text:zh]: <../../../../../docs_cn/specs/node/isos/ui/text_cn.md>
[doc:nodes.ei.cognition.context]: <../../ei/cognition/context.md>
[doc:types.cognition]: <../../../../api/type/cognition.md>
<!-- doc-links:end -->
