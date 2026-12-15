# Text nodes

[中文][doc:node.isos-ui.text:zh] | [IsOS UI nodes][doc:node.isos-ui] > Text nodes

**Node declarations** [`speak_text`](../../../../../crates/isos-builtin-nodes/ui/text/speak_text.rs), [`hear_text`](../../../../../crates/isos-builtin-nodes/ui/text/hear_text.rs)

<a id="isos-ui-text-input"></a>

Monitor discovers the text endpoints in the selected graph. Connect either direction for a send-only or receive-only panel. Connect both to use one chat panel as in `demo-mujoco`. Each endpoint has one port and no settings. Both use [`string@v0.1`][doc:types.cognition] events over `unix_socket` with protocol `shared/string/0.1`.

| Node | Port | Connection |
| --- | --- | --- |
| `isos.ui.text.speak_text@v0.2` | Output `text` | Submit operator text to [Environment][doc:nodes.ei.cognition.context] on `hear_text`. Blank submissions are rejected. |
| `isos.ui.text.hear_text@v0.2` | Input `text` | Display the [EI speech bridge][doc:node.ei-bridge.output] output `speak_text`. |

Each submission publishes the original string once. Editing a draft emits nothing. Stop fences delivery for the run. Deployment Stop remains on the Monitor toolbar.

Submit 1–16,384 characters, including at least one non-whitespace character. The [text endpoint][doc:interfaces.server.isos.text-input] checks the active Run and the authored binding. Each sender retains up to 256 distinct messages per Run. A retry reuses the event ID and exact text.

<!-- doc-links:start -->
[doc:interfaces.server.isos.text-input]: <../../../../api/server/isos.md#doc-interfaces-server-isos-text-input>
[doc:node.ei-bridge.output]: <../../ei/cognition/output.md>
[doc:node.isos-ui]: <../ui.md>
[doc:node.isos-ui.text:zh]: <../../../../../docs_cn/specs/node/isos/ui/text_cn.md>
[doc:nodes.ei.cognition.context]: <../../ei/cognition/context.md>
[doc:types.cognition]: <../../../../api/type/cognition.md>
<!-- doc-links:end -->
