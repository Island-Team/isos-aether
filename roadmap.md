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

## Mission qualification

The [Mission graph](docs/specs/node/ei/mission.mdx) owns current task and step behavior. The remaining qualification covers repeatable model turns against the exact installed simulator and model combination, including multi-part step outcomes, correction after a Python error, retained Memory after restart, and confirmed Stop. Record observed outcomes at the Dispatcher boundary and keep local model and device evidence with the run.

## Applied robot hardware profile

The [hardware and pool profile](docs/specs/core/isos/robot-profile.mdx) defines the implemented Apply artifact and fixed outputs. Remaining qualification covers an installed product with an exact verified actuator package and multi-owner publication after the deployment supports multiple EOS instances. Qualify graph routes separately when a consumer is added.
