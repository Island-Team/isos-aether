# IsOS build and deployment preparation

Initialization prepares build artifacts, node catalogs, and configuration for the selected graph. Build and Apply publish different outputs. Run consumes the applied deployment and starts processes through the [runtime lifecycle][doc:design.isos.runtime].

## Build and catalog preparation

Source builds produce executables and generated artifacts. The IsOS and EOS build scripts generate Rust module wiring and compiled built-in inventories from trusted declarations. EI currently compiles its built-in catalog from the trusted node package when the selected Python host initializes. External packages export their declarations during their own builds. The manager includes them in the selected catalog after installation and verification. See [IsOS discovery][doc:design.isos.sdk], [EOS discovery][doc:design.eos.sdk], and [EI discovery][doc:design.ei.runtime.sdk].

Build produces reusable artifacts and registration inputs. Prebuilt releases already ship the product artifacts. Apply binds the deployment’s exact package pins, graph settings, and host inputs to a generated revision.

## Check and Apply

The graph pool is the only editable graph store. A deployment binding selects a named pool entry. Under a graph lock, Apply checks the exact saved-byte revision, verifies packages and registered types, validates both owners' routes, emits owner configuration, then changes the binding. Changing saved bytes leaves generated state pending Apply. A missing or malformed binding fails rather than selecting another graph. The graph is read-only to EI and EOS.

**Graph check preparation:** Each Check, Apply or Run request resolves and verifies its selected package dependency closure once. Catalog, owner validation and rendering reuse those verified stores within the request; the EOS projection receives its selected catalog closure. Profile selections and conflicts with active or applied deployments are still checked, including their separately resolved package closures. Preparation retains owner capability checks and render-time rejection. The verified results are discarded when the request completes, so a later request checks changed package bytes again.

## Current setup services

The GUI, CLI, and TUI submit Check and Apply through IsOS. The manager uses separate private EI and EOS setup interfaces to obtain catalogs and capabilities from the exact selected readers and request owner validation. Run currently rechecks applied inputs and verifies owners at startup. The [architecture target][doc:system.overview.isos] describes the proposed next step for setup.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Graph deployment and process supervision][doc:design.isos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/core/isos</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Graph admission and deployment lifecycle](deployment.md)
  - [Log aggregation design](logs.md)
  - [Built-in discovery and external worker hosting](node-host.md)
  - [IsOS node SDK and external workers](node-sdk.md)
  - [Package manager design](packages.md)
  - [Model control of simulated robots](robot.md)
  - [Workbench design](workbench.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.ei.runtime.sdk]: <../ei/node-host.md>
[doc:design.eos.sdk]: <../eos/node-host.md>
[doc:design.isos]: <../isos.md>
[doc:design.isos.runtime]: <deployment.md>
[doc:design.isos.sdk]: <node-host.md>
[doc:project]: <../../../../README.md>
[doc:system.overview.isos]: <../../../architecture.md#doc-system-overview-isos>
<!-- doc-links:end -->
