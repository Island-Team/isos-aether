# Build a typed hardware capability

[Protobuf package datatypes][doc:sdk.node.protobuf] · [中文][doc:examples.eos-capability:zh]

This Build-only example declares `robot.posture.set` with `stand` and `prone` arguments in [posture.proto](proto/posture.proto). It contains no physical driver, deployment endpoint or credentials. Follow the [generator procedure][doc:sdk.node.protobuf] to produce the descriptors under `data/build/posture-contracts`; the generated JSON is not maintained in Git.

An adapter package includes the generated descriptor array in its sidecar and implements an exact typed command input. Follow [EOS command registration][doc:sdk.eos.hardware.protobuf-commands] to select the command carrier, safety adapter, Dispatcher part and snapshot binding. Its measured posture output must expose the same posture strings through the resource alias declared by its completion check. A new enum value requires a new datatype identity; editing an existing registered schema in place rejects.

The repository tests compile this source, register the result through EOS profile admission, derive the model view from the selected command port and exercise both posture values through the EI Context/Bridge with simulated observations. Adapter-owned predicates override a deliberately incorrect model predicate. These are mock integration checks, not hardware qualification. Reproducible verification belongs to [Contributing][doc:contributing.verify-the-changed-boundary].

[gait.proto](proto/gait.proto) adds the independent `robot.gait.set` example with illustrative walk/trot choices through the same generator and runtime interfaces. It does not claim a particular robot supports those choices. The real EOS owner/worker integration test builds a temporary native v2 adapter, exercises both postures through Dispatcher, rejects conflicting IDs and invalid arguments, inspects the generated snapshot and requires a base Stop proof.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Protobuf package datatypes][doc:sdk.node.protobuf]
<!-- doc-reading:end -->

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../docs/contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:examples.eos-capability:zh]: <README_cn.md>
[doc:project]: <../../README.md>
[doc:sdk.eos.hardware.protobuf-commands]: <../../docs/specs/core/eos/adapters.md#doc-sdk-eos-hardware-protobuf-commands>
[doc:sdk.node.protobuf]: <../../docs/api/node/protobuf.md>
<!-- doc-links:end -->
