# API reading map

Continue from the [repository introduction][doc:project] when you need an extension or client interface. Choose the contract by what you are building: the SDK defines how packages and nodes join the platform; server interfaces define how clients communicate with owners; shared types define the payload meaning used by both. Start with the overview for your task before reading exact fields or protocols.

For a new device or planner, begin with the [SDK][doc:sdk]. For a control application or integration client, begin with [server interfaces][doc:interfaces.servers]. Follow links to [shared types][doc:types] when a contract uses a reusable payload; the type reference defines those fields once.

[SDK][doc:sdk] is the main entry for package authors: supported implementations, registration, lifecycle, ports, schemas and compatibility. [Servers][doc:interfaces.servers] explains IsOS/EI/EOS collaboration and links their wire interfaces. [Types][doc:types] indexes shared payload definitions. These are separate contracts with independently versioned identities.

Concrete repository-supplied nodes are under [node][doc:nodes]; implementation algorithms are under [core][doc:design]. Start with [SDK][doc:sdk] to extend the system and follow its inner links for exact details.

[中文][doc:interfaces:zh]

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Documentation map][doc:docs]

**Read next:**

- [Server interfaces][doc:interfaces.servers]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: api</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Documents in this folder:
  - [Package and extension SDK](sdk.md)
  - [Server interfaces](server.md)
  - [Shared data types](type.md)
- Subfolders:
  - [sdk/](sdk/)
  - [server/](server/)
  - [type/](type/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design]: <../core/README.md>
[doc:docs]: <../README.md>
[doc:interfaces.servers]: <server.md>
[doc:interfaces:zh]: <../../docs_cn/api/README_cn.md>
[doc:nodes]: <../node/README.md>
[doc:project]: <../../README.md>
[doc:sdk]: <sdk.md>
[doc:types]: <type.md>
<!-- doc-links:end -->
