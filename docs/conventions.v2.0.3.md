# Coding and Documentation Conventions

[中文][doc:conventions:zh] | [Contributing][doc:contributing] > Coding and Documentation Conventions

This convention defines shared rules for source code, interfaces, and documentation. Version 2.0.3 puts the overview and key takeaway directly under the title. It organizes detail by module or workflow and uses contextual links to reach focused guides.

**Convention version.** 2.0.3

Repository guides own project names, boundaries, directory layouts, tool versions, commands, and release exclusions. A component guide may add stricter rules for its scope. Public wire identities and compatibility rules belong to their owning contracts. Keep supported translations aligned. Convention, product, package, and wire versions are independent. Compatible additions increment the minor version. Corrections increment the patch version. Removing or replacing an established rule increments the major version.

Version 2.0.2 places every array in a JSON example on one line, including nested arrays and arrays of objects. Version 2.0.1 clarifies how to choose a presentation format for the reader’s task. The unnumbered PR-title rule introduced in 2.0.0 remains in effect.

## Source and module ownership

Give each module one concern and one clear owner. Separate admission and validation, domain decisions, runtime state, transport, and presentation so a field has one authoritative meaning. Depend on public contracts across process or component boundaries, not another component's private implementation. Keep functions focused. Put nontrivial algorithms and failure handling behind testable interfaces; thin wrappers need no artificial test module.

Use names from the domain. Prefer one-word filenames; use short established abbreviations if needed. Preserve stable public command and wire names even when internal names change. For a public module set or substantial subsystem, provide an overview explaining ownership, dataflow, and links to focused pages. A focused page links to its overview where that context helps the reader. Explain data origin, admission, transformation, lifecycle, observable failure, and verification before listing source files.

## Inline documentation

Comments and docstrings are in English and explain non-obvious constraints, units, ownership, concurrency, safety, or surprising failures beside the relevant code. Do not repeat a clear name or operation. Public C/C++ interfaces describe ownership, blocking, and error behavior when callers need it. Update comments when behavior changes; keep detailed design in documentation.

<a id="doc-conventions-documentation-structure-and-writing"></a>

## Documentation structure and writing

Keep hand-written documentation with its owning product or component, using the documentation roots and translation naming defined by the repository. Maintain equivalent headings, field meanings, examples and links across supported languages. Use one project entry point with language equivalents; subordinate indexes explain their own scope. Organize pages by reader task, with separate places for first use, running problems, extension work, contracts, architecture, type catalogs when applicable, and release or work tracking. A repository guide defines its exact folder names. Do not edit generated references by hand.

Write like an article: introduce a term before its first use, give each paragraph one idea, and make a standalone page understandable without its parent. Keep prose paragraphs on one physical Markdown line. Use ordinary prose for concepts and reasoning; choose a more structured form when it makes the information easier to understand or use. Avoid duplicating payload definitions in design, layer, or usage pages. Document implemented behavior in present tense.

**Overview and summary.** Use one descriptive H1. Put the overview and the key takeaway in the prose immediately below it, before navigation, examples, or implementation details. For a task, state the result and any prerequisite that determines whether the reader can proceed. For a system or reference, summarize the current behavior, scope, owner where relevant, and how the main modules fit together. A single short paragraph can cover both the overview and summary. Open substantial sections with their main point before explaining the details.

**Module details.** Use bold lead-ins for short module descriptions and fold very small parts into the overview. Start H2 sections where substantial module or workflow details begin. If those details would make the page difficult to scan, put them in a focused guide in the owning folder and link from the relevant description or instruction. Use contextual links to guide readers along the project’s reading path. Use descriptive noun phrases for concepts and action verbs for procedures. In English, use sentence case and the shortest unambiguous name within the parent topic. Preserve exact interface names, topic IDs, and anchors. Write explanations directly and name troubleshooting sections for the symptom.

**Relationships and flows.** Use Mermaid when a diagram explains ownership, dataflow or state transitions more clearly than prose. Introduce the point of the diagram in prose. Use `flowchart LR` for linear workflows and `flowchart TD` for complex graphs with branches or multiple relationships. Keep each block label brief. Show direction, exchanged data, and the relevant owner boundary. Use one diagram per flow or relationship.

**Commands and configuration.** Put runnable commands and valid configuration examples in language-labelled fenced blocks. Use brief inline comments where the language supports them, identify values readers must replace, and keep the example copyable. Use inline code for exact names, paths and short expressions within prose. Keep comments outside formats such as JSON that do not support them.

**Short explanations.** Use a semantic bold lead-in in the form `**Module.** Details` for a short introduction or note. Use a heading when readers need a scannable or linkable section.

**Lists and tables.** Use numbered lists for ordered procedures and bullets for genuine checklists or parallel items when they improve scanning. Avoid long bullet inventories of explanations. Small tables are appropriate for compact lists, choices or comparisons with meaningful columns; retain detailed field tables where a contract needs them. Do not force ordinary prose into tables or use many tables in succession.

**Troubleshooting.** Put a concrete error and its recovery beside the relevant action in a short blockquote, such as `> **Tip.**`. Use notes for information that helps the reader act, and link to the owning explanation for detail. A tip or example replaces corresponding prose rather than repeating it.

Keep related short explanations in one owning page when they describe the same boundary and reader task. Give a new page its own contract, module, layer, or substantial focused behavior; keep module and layer guides separate. Every README introduces its scope and summarizes the pages or folders beneath it. When consolidating pages, move their substantive content into the owning page and update inbound links in every supported language together.

Show JSON examples in `json` blocks. Indent objects outside arrays and keep each array on a single line, including arrays of objects and nested arrays. Keep real JSON Lines as the wire or log format where the contract requires it, but present individual records as formatted JSON in documentation. Prefer one coherent example that shows related fields together over several tiny code blocks; keep separate examples for distinct wire messages or outcomes. Use prose beside the block for notes so the example remains valid JSON.

Order first-use guides as a user encounters the system: prerequisites, dependency preparation, configuration and validation, admission when applicable, launch and readiness, monitoring, logs and debugging, stop, upgrade and recovery. Start a log guide with finding the current run and its first ready or failure event.

**Architecture.** Show the global target design and system boundaries. Mark major capabilities **Implemented**, **Partial**, or **Target**. For partial capabilities, state what works today and what remains. Label planned relationships in diagrams.

**Roadmap.** Record ordered steps, milestones, dependencies and acceptance criteria. Link from the roadmap to the owning design and module pages.

**Module status.** Describe current behavior first, including observable limits. Use a short **Planned.** paragraph for an agreed next change, with the relevant milestone name. Keep prospective fields, defaults and commands out of current contracts. In the PR that delivers behavior, update the owning page and its translation. Move delivered behavior into the current description, keep remaining work planned, update architecture when system status changes, and close milestones when their acceptance criteria are met.

## Interface contracts

Every hand-written HTTP, WebSocket, RPC, IPC, plugin, skill, hardware, or data contract has one authoritative home in the repository’s interface documentation and its supported translations. Identify caller and owner, transport or invocation, authentication and admission, input and output, lifecycle and timeouts, errors, and compatibility. For every public field state type, unit (or “—”), purpose, absence or default behavior, validation, and compatibility rule. Use small valid request, success, and error examples with actual wire names. Keep examples synchronized with schemas, handlers, and tests. Design pages explain why and link to the single owning contract.

For REST APIs, use one domain page per first path segment after the API root. Summarize the domain and interface groups under the H1, then cover authentication and routes in the order callers need them. Use a `## METHOD /path` heading per endpoint and show who may call it, what to send, success, and exact validation, authorization, not-found, and server-fault codes where applicable. Document JSON envelopes and exceptions, media types, enum literals, bounds, ID formats, and timestamp formats. Put shared authentication details in one auth page when repetition would be substantial. Keep endpoint bodies in their domain pages. A client mapping belongs in its own design page, not as alternate wire names in JSON examples.

Each current contract has one authoritative identity. Change wire identities only in the owning contract and update callers, examples, fixtures, and tests together. Source, package, data-format and protocol versions are independent; do not infer one from another.

## Code style and tooling

Repository configuration is the source of truth for formatting, lint, indentation, and type checking. Configure editors to use it; do not require an editor-specific settings folder. Use two spaces and no tabs unless an authoritative language formatter requires otherwise. Format, lint, and test with the tools declared by the repository before committing. Keep mechanical formatting commits separate from behavior changes when the diff would hide the behavior. Do not commit logs, build output, caches, credentials, or machine-specific files.

For Rust, follow the official Rust Style Guide and the repository-root `rustfmt.toml` across all targets. Do not add crate-local formatter overrides. Run `cargo fmt --all` and verify with `cargo fmt --all -- --check`; run Clippy and relevant tests. Keep unit tests near the implementation and integration tests in the package's `tests/` tree. Use structured logging, avoid secrets, propagate errors with context, and avoid blocking work in async contexts.

For TypeScript, use strict types, the repository linter and formatter, `.tsx` for JSX, and `.ts` for logic. Prefer explicit exported return types and accessible semantic controls. Centralize network access. Preserve shared visual tokens, responsive layouts, keyboard access and accessible pointer targets. For Python, target the repository-pinned version, type public functions, and keep type-check mode in shared configuration. For C/C++, use repository-pinned standards and root formatter configuration; keep public headers separate from private helpers and define each compiled module's dependencies explicitly in CMake.

## Language and interface implementation details

Rust applications may use `anyhow` for application errors and libraries may use `thiserror` for typed errors; prefer `Result` over panics and add context when propagating. Use `tokio` for async Rust where the repository uses that runtime, and move blocking work to a blocking worker. Name tests like sentences, such as `test_<what>_<condition>_<expected>()`. Test the boundary with mocks or stubs rather than depending on live hardware in unit tests.

TypeScript projects use the configured ESLint and Prettier rules. Prefer interfaces for object contracts and literal unions for finite choices when those represent the wire clearly. React projects use functional components. Components and entry files use `PascalCase.tsx`; helpers use concise lowercase names. Co-locate styles when practical. Follow the repository's semicolon and quote policy. Centralize HTTP and WebSocket code in a service layer. A frontend build is self-contained unless its documented deployment explicitly permits runtime external assets, and client-side routing needs a host fallback to `index.html`.

Frontend controls use semantic landmarks; actions use buttons and navigation uses anchors. Every control has visible text or an accessible name. Use the shared theme tokens for colors, typography, spacing, status, and focus; maintain readable contrast. Control sizes follow the product’s design system and accessibility requirements across layouts. Work pages favor scan-friendly rows, visible state, bounded scrolling, and keyboard access. Explanatory pages may use more space. Critical stop and failure state stays visible in floating, docked, and narrow layouts. Use responsive grid for page shells and flexible layout within components.

C and C++ modules use the language standard and supported toolchains declared by the repository. Set the CMake language standard explicitly and avoid undocumented compiler extensions. Follow the configured Google-style formatting with a 100-column target where applicable. Each compiled C/C++ module has its own `CMakeLists.txt`, declares its source files and public/private include paths and link dependencies, and puts generated interface targets behind a helper rather than referencing generated paths directly. Root CMake adds modules in dependency order. Public ABI and class headers belong in `include/`; private helpers stay within the module or `detail/` and are never included outside it. Brief Doxygen is appropriate for caller-visible ownership, units, thread safety, blocking, and errors; generated Doxygen is never hand-edited.

Python follows its configured Google-style guidance, with two-space indentation where the repository adopts this convention. Use a brief docstring for a non-obvious contract and type hints on public functions. Put at least standard type-checking configuration in `pyproject.toml` when Python is part of the project. Explain non-obvious numerical, concurrency, hardware, and failure assumptions in English comments, not obvious assignments.

When adding configuration, update its struct or schema, checked-in sample, defaults, valid range, and owning interface or usage page in the same change. Keep secrets out of samples and logs.

## Module verification and delivery

A module's focused documentation names its stable inputs and outputs, types, ownership, units, timing, caller responsibilities, compatibility, state transitions, ordering, degraded dependencies, known limits, and deliberately unsupported cases where relevant. Describe the algorithm choice and invariant rather than copying source signatures. Link to generated API details when useful. Keep simulations, replays, mocks, hardware, and live services behind the same public interface where practical. The nearest overview defines the shared boundary and end-to-end dataflow; focused pages carry condition-level detail.

A new or redesigned module is delivered in this order: define the problem, success criteria, constraints, and non-goals; research dependencies and failure modes; define the public interface; update the overview, focused design, and contract; build the smallest useful implementation; add unit and integration evidence where warranted; finish formatting, lint, tests, and supported documentation translations; commit the coherent change. For a small change, update affected contracts and design, implement and test the changed behavior, and update only the relevant documentation. Record reproducible commands and pass/fail results rather than pasting long logs.

Unit tests may live in a local `tests/` directory or an inline test module according to the language. A test file should target one unit, feed mock or stub input, and assert expected output. Cross-module smoke tests live near the composed process. Name the method used—smoke, unit with mock, stubbed integration, simulation, replay, benchmark, hardware-in-loop, or manual acceptance. Add tests for large modules, non-obvious algorithms, and expensive-to-debug behavior. Verify failure and stop behavior as well as success.

## Event and release records

For machine-readable events, use a structured format defined by the project, such as sanitized UTF-8 JSON Lines. The owning event contract defines exact field names, severity levels, timestamps, source and operation identities, messages and bounded diagnostic fields. Emit an informative startup or ready event, then state changes and actionable failures. Define aggregation, retention, rotation and bounded reads at the owning logging boundary; components produce events through that contract.

Version public data formats, type identities, API routes, packages and transport protocols independently. Release notes use the same short order: version and date, operator-visible changes, supported interfaces, installation or upgrade, known limits, and verification. A release version change does not automatically change another contract identity. Do not infer stability from a pre-1.0 product version.

## Review and publication

Before sharing a branch, confirm formatting, lint, focused and integration tests, contextual error propagation, useful logging, current interface and configuration documentation, translation parity, and no secrets or generated artifacts in the diff. Keep formatting-only changes separate from behavioral changes when they would obscure review. The repository's publication workflow governs whether a branch is pushed or reviewed through a PR; when a PR is used, describe behavior, verification, and documentation, update the branch against its target, and follow that repository's merge strategy. Do not force-push a shared branch without team agreement.

## Testing and observability

Add unit tests with mocks for substantial module logic and stubbed integration, simulation, replay, or hardware tests where a boundary requires them. Test success, rejection, dependency failure, stop, and recovery as relevant. Name the method and reproducible command in the module document. Benchmarks use fixed workloads and report environment, throughput, median, and p99 before claiming a performance target.

Emit sanitized structured events with stable codes and bounded fields. Include timestamp, level, source, owning component or service, run or correlation identity when applicable, and an actionable message. Emit startup and meaningful state transitions or failures; avoid repetitive success noise. Do not log secrets, sensitive user content or unbounded dependency payloads. The owning interface describes log retention and cursor recovery.

<a id="doc-conventions-change-and-release-workflow"></a>

## Change and release workflow

1. Confirm the integration target and dependency order before starting. Create a focused topic branch from the current target using the repository’s branch naming rules. Use a separate Git worktree for parallel slices; record which branch and worktree own each slice. Do not develop directly on the integration branch or edit another slice's worktree.
2. Keep commits focused with `feat:`, `fix:`, `docs:`, `refactor:`, `test:`, or `chore:` prefixes. Update code, contracts, tests, and supported documentation translations together when behavior changes. Review the diff, run the applicable checks, and save complete output in the repository’s designated ignored evidence directory before publishing.
3. Push the topic branch and open a PR against the confirmed integration target. Describe scope, behavior, verification, documentation, and dependencies. Use `<type>: <description>` for the PR title, for example `docs: clarify publication rules`. Do not append a PR number already displayed by the hosting service. Put related issue or task references in the PR description.
4. Before merging, fetch the target and rebase the topic branch onto its latest commit. Resolve conflicts in the topic worktree, rerun checks affected by the resolution, and verify the diff and PR target. When a published branch must be rewritten, use `--force-with-lease` only after confirming no one else has added commits; coordinate first on a shared branch. Re-request review when the rebased diff materially changes.
5. Obtain independent review and resolve findings. Merge reviewed PRs in dependency order using the repository’s merge strategy. Confirm the PR is merged, the remote target contains the resulting commit(s), and the local target is updated before starting dependent work from it. Do not merge an open PR merely because its branch was rebased.
6. Clean up only completed slices: confirm the branch and worktree are no longer needed and contain no unrelated or uncommitted work; then remove the topic worktree and delete its local and remote branch. Never delete the integration branch or an active PR branch. Preserve any separate worktree or branch still used by another slice.

Release notes state version and date, operator-visible changes, supported interfaces, install or upgrade steps, known limits, and reproducible verification. Label candidates and target designs explicitly. Published release tags remain immutable.

## Current implementation and documentation

Describe only supported runtime paths and current contracts in operator, developer, and agent guides. Keep unsupported formats and removed implementations out of current navigation. A rejected input may be documented by its present validation rule without teaching an obsolete format. Before deleting a component, identify its installed, build, test, and runtime callers; remove its caller-only fixtures and instructions in the same slice. Retain compatibility layers and adapters only where supported callers still require them.

<!-- doc-links:start -->
[doc:contributing]: <contributing.md>
[doc:conventions:zh]: <../docs_cn/conventions.v2.0.3_cn.md>
<!-- doc-links:end -->
