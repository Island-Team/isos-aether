# Node limits design and rollout

[中文](roadmap_cn.md)

The bilingual node group references describe the current runtime. Port-rate declaration removal is implemented. Payload-size and connection-count changes remain planned.

| Concern | Current behavior | Proposed behavior |
| --- | --- | --- |
| Payload size | Registered `max_payload_bytes` is part of exact datatype identity. Hardware observations can also carry a configured byte budget. | Remove routine per-port byte settings where they duplicate an existing check. Keep encoded datatype bounds, transport and queue ceilings, and specific media, observation or command checks where they protect memory or safe admission. Document the enforcing layer and rejection behavior for each retained check. |
| Connections | IsOS, EI and EOS enforce declared input cardinality. Some concrete endpoints, including Workbench text submission, require one route. | Remove routine connection-count choices for pub, sub, service and action ports. Allow ordinary publication fan-out and subscription fan-in on supported routes. Retain required connection semantics and exact routing or correlation constraints where the operation depends on them. Grant each new route through existing owner admission. |
| Rate | Legacy package declarations may contain `frequency_hz` or `max_rate_hz`. Active profiles omit both. Source cadence can come from node settings. | Record per-port frequency from runtime events for node timing and inspection. Ports need no nominal rate for Check, Apply or Launch, and wiring requires no rate agreement. Node execution determines publication cadence. Subscribers receive admitted events subject to backpressure. Node code owns rate warnings and errors. |

The byte limits that matter protect a resource or a safety invariant. For example, a frame can exceed a buffer budget before its handler executes, and an actuator command must pass its bounded, typed admission checks. One shared check at the enforcing boundary is sufficient where it covers every path. Keep queue and transport budgets even for ports with no additional limits.

## Runtime frequency

Implemented for port declarations. The manager and EOS ignore legacy port frequency and rate-cap metadata, and current catalog profiles omit it. Existing runtime telemetry provides the observed rate.

Record each port independently for the active run using elapsed monotonic time at the owning node boundary. Count published events on outputs and delivered events on inputs. A new run starts a new measurement. Display the rate when an observation interval is available. A source can still take a node setting such as camera capture frequency to schedule its own work.

## Implementation sequence

1. Trace each declared or configured field from the schemas and SDKs through catalog inspection, saved graphs, owner projections and handlers. For every check proposed for retention, identify the failure it prevents, the enforcing boundary and the rejection users can observe. Include debug inputs, hardware observations and service and action replies.
2. Preserve exact datatype descriptors, package archives and binding locks. Establish which legacy graph settings are enforced and which fields are descriptive before changing readers. Round-trip saved graphs and advanced settings. Any retirement of an enforced field needs explicit compatibility handling and an operator-visible migration before its effect is removed.
3. Coordinate the manager, owner SDKs, graph validators and Workbench. Remove redundant controls, surface actual scheduling settings with their provenance, and show observed rates in Monitor. Update the shared contracts and affected bilingual group references alongside the code.
4. Verify that a graph with no port frequency declarations passes Check, Apply and Launch. Confirm that the runtime measures an event-driven publisher and a multi-source subscriber independently, and that measurements reset for the next run. Verify fan-out and Stop. Include a burst with a slow consumer, a node-generated rate warning or error, an oversized value at a retained boundary, and invalid service or action routing. Verify a legacy saved graph and an exact installed package pin. Check bounded backpressure, failure diagnostics and rejection of stale delivery after confirmed Stop.

## Mission step execution limits under review

Mission is the general-purpose container and currently projects as an empty object. Each operator goal owns one plan. A plan orders steps. A step groups one or more actions, with one action per robot part and pairwise-disjoint part sets. The current action selects one named hardware part. The EOS Dispatcher owns release and the EI Execute node waits for the correlated step outcome before advancing.

| Boundary | Current limit |
| --- | --- |
| Model decision | 16,000 UTF-8 bytes, observation up to 2,048 characters, reply up to 1,024 characters and up to eight evidence predicates per action. |
| Plan and step | Up to 16 ordered steps and 16 total actions per plan. A step contains 1–16 actions and targets one Dispatcher in one EOS instance. A plan with effect verification disabled is limited to one step. |
| Run and graph | Exact run and applied revision, registered route, selected Dispatcher and exact hardware binding. Each actuator command input is below its owning Dispatcher. The same hardware node cannot appear twice in a step. |
| Request and broker | The step and receipt each have a 32,768-byte encoded bound. The selected Dispatcher's `max_command_bytes` can bound the entire request more tightly. One step runs at a time. Step and action IDs are correlated and each action consumes one durable command slot, up to 4,096 per Dispatcher run. Conflicting reuse and mixed old/new reservations reject. |
| Hardware and time | Keep the selected datatype, target, frames, units, motion bounds, freshness, deadlines, admission fence and Stop proof. An active movement lease reserves its part. Where an omitted hold lease uses a device default, the Dispatcher reserves the declared maximum. |
| Feedback | Execute defaults to effect verification using one fresh snapshot for the completed step. Defaults are 5 s for observation and effect waits, 90 s for feedback, 50 ms polling, 5,000 ms snapshot age and a 1,000 ms explicit lease limit. Partial or uncertain release inhibits further motion. |
| Speech | EOS Speak retains 16 messages by default, configurable from 1 to 32, with a 128 KiB encoded transcript budget. Reads require the exact node, run and revision. |
| Context | Expose current plan and step status and the latest 16 accepted goals, with goal and optional reply previews capped at 512 characters each. Keep the model-facing view free of raw action payloads and the detailed receipt ledger. |

The Dispatcher reserves all actions durably before submitting the disjoint parts together. Adapter callbacks can still serialize within a shared worker. The step is neither an atomic physical transaction nor a synchronized controller start. A rejection before reservation releases zero actions. If release succeeds for only part of a step, retain the individual outcomes and require Stop recovery. Port frequency remains runtime telemetry.

## Applied robot hardware profile

The [hardware and pool profile](docs/specs/core/isos/robot-profile.md) defines the implemented Apply artifact and fixed outputs. Remaining qualification covers an installed product with an exact verified actuator package and multi-owner publication after the deployment supports multiple EOS instances. Qualify graph routes separately when a consumer is added.
