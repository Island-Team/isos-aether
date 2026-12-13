/** Canonical IsOS client contracts. Wire envelopes are defined separately in schemas/isos/.
 * NodeGraph is the client tree projection; FlatNodeGraph is the saved-graph wire projection.
 * Private rendering state and client behavior remain in ui/.
 */

/** A saved node type is its slash path. The versioned definition supplies its ports. */
export type PortType = 'sub' | 'pub' | 'action' | 'service';
export interface NodeEndpointDefinition {
  name: string;
  role: 'service' | 'action';
  input: string;
  output: string;
  feedback?: string;
}

/** The definition ID is stored in the legacy node_type field on saved instances. */
export interface NodeTypeDefinition {
  id: string;
  package?: { id: string; version: string };
  deprecated?: boolean;
  description?: string;
  core: string;
  layer: string;
  group: string;
  kind: string;
  endpoints?: NodeEndpointDefinition[];
  /** Legacy declarations only. New readers use port_type. */
  interaction_roles?: ('publisher' | 'subscriber' | 'service' | 'action')[];
  lifecycle: 'internal' | 'process' | 'adapter';
  capabilities: string[];
  settings: SettingDefinition[];
  extensions?: NodeExtension[];
  inputs: PortDefinition[];
  outputs: PortDefinition[];
  implementation?: { kind: 'built_in' | 'native_plugin' | 'managed_process' | 'in_process' | 'external' | 'host_pool'; abi?: string; library?: string; interface?: string; version?: string; lifecycle_adapter?: string };
  service_inputs?: Record<string, ServiceDefinition>;
  service_outputs?: Record<string, ServiceDefinition>;
  safety_adapter_type?: string | null;
}

export interface NodeExtension { id: string; version: string; kind: 'presentation' | 'validation'; required: boolean; config: Record<string, unknown> }

export interface ServiceDefinition { owner: string; service: string; version: string; protocol: 'grpc' | 'http' | 'websocket' | 'socket'; carrier: 'in_process' | 'tcp' | 'unix_socket'; socket_protocol?: string; required?: boolean }

export interface ServiceBinding { owner: string; service: string; version: string; node?: string }

export interface SettingDefinition { name: string; data_type: 'string' | 'integer' | 'number' | 'boolean' | 'array' | 'object' | 'positive_integer' | 'nonnegative_integer' | 'positive_number' | 'endpoint' | 'string_array' | 'string_table' | 'object_array'; required: boolean; description?: string; unit?: string; min?: number; max?: number; min_items?: number; max_items?: number; items_schema?: Record<string, unknown>; choices?: string[]; default?: unknown; selector?: { provider: 'package' | 'registry' | 'graph' | 'ui' | 'owner'; resource: string; package_from?: string; filter?: Record<string, string> } }

/** Older owners omit port_type. Only shared endpoints need port_types. */
export interface PortDefinition { name: string; port_type?: PortType; port_types?: PortType[]; data_type: string; contract?: { owner: string; id: string; version: string }; required: boolean; cardinality?: 'one' | 'many'; description?: string; frequency_hz?: number | null; transport?: 'in_process' | 'unix_socket' | 'websocket' | 'ros2' | 'http' | string; delivery_mode?: 'request' | 'event' | 'stream' | 'snapshot' | string; data_class?: string }

export interface DataSchema { title?: string; description?: string; type?: string; properties?: Record<string, { type?: string; description?: string; 'x-unit'?: string; minimum?: number; maximum?: number }>; required?: string[]; [key: string]: unknown }

export interface DataTypeDefinition { id: string; version: string; purpose: string; media_type: string; codec: string; schema: DataSchema; max_payload_bytes: number }

export interface NodeSource { node: string; output: string; priority?: number; [key: string]: unknown }

export interface DesiredRate { min?: number; max?: number }

export interface PortInput { sources: NodeSource | NodeSource[]; desired_rate_hz?: DesiredRate }

export type InputBinding = NodeSource | NodeSource[] | PortInput;

/** EOS resource declarations are compiled and admitted by the owning EOS core. */
export interface EosPoolDefinition {
  kind: 'status' | 'vision' | 'point_cloud' | 'custom';
  source_node: string;
  source_port: string;
  type_id: string;
  max_sample_bytes: number;
  capacity_bytes: number;
  history?: { max_samples?: number; max_bytes?: number; max_age_ms?: number };
  max_age_ms?: number;
  require_source_age?: boolean;
}

export interface EosResourceBinding {
  pool: string;
  access?: 'auto' | 'borrow' | 'copy';
  selection?: 'latest' | 'newer' | 'history';
  max_age_ms?: number;
  lease_ms?: number;
  timeout_ms?: number;
  max_borrowed_bytes?: number;
  max_handles?: number;
  max_copy_bytes?: number;
  max_copy_handles?: number;
  max_rate_hz?: number;
  max_tasks?: number;
  max_waiters?: number;
  release_grace_ms?: number;
}

export interface EosInstance { robot_id: string; pools?: Record<string, EosPoolDefinition>; pool_budget_bytes?: number }

export interface NodeInstance {
  id: string;
  node_type: string;
  label: string;
  description: string;
  package?: { id: string; version: string };
  capabilities?: string[];
  settings?: Record<string, unknown>;
  inputs?: Record<string, InputBinding>;
  service_bindings?: Record<string, ServiceBinding>;
  resources?: Record<string, EosResourceBinding>;
  references?: string[];
  frame_id?: string;
  joint_names?: string[];
  adapter?: { type: string; package?: { id: string; version: string }; settings?: Record<string, unknown> };
  health_timing?: { poll_interval_ms: number; stale_after_ms: number };
  observation?: { max_rate_hz: number; max_payload_bytes: number };
  movement?: { modes: string[]; limits: Record<string, number> };
  [key: string]: unknown;
}

export interface GraphPackageLineageBinding { version: string; uuid: string; release_sha256: string; local_payload_sha256?: string; center?: { source: string; key_id: string } }
export interface UuidGraphPackageLineageBinding {
  version: string;
  uuid: string;
  release_sha256: string;
  center: { source: string; key_id: string };
  asset_sha256: string;
  payload_sha256: string;
}
export type GraphPackageLineage =
  | { schema_version: '0.1.0' | '0.1.1'; packages: Record<string, GraphPackageLineageBinding> }
  | { schema_version: '0.1.2'; packages: Record<string, UuidGraphPackageLineageBinding> };
export interface GraphRequirements { isos_min_inclusive: string; isos_max_exclusive: string; packages: Record<string, string>; package_lineage?: GraphPackageLineage }

export interface NodeGraph {
  requirements?: GraphRequirements;
  version: string;
  robot: { id: string; name: string };
  robots?: Record<string, { name: string; id?: string }>;
  eos_instances?: Record<string, EosInstance>;
  cores: Record<string, { layers: Record<string, { groups: Record<string, { nodes: Record<string, NodeInstance> }> }> }>;
  [key: string]: unknown;
}

/** The editor uses a tree projection of the flat saved graph. */
export interface FlatNodeGraph { version: string; requirements?: GraphRequirements; robot?: NodeGraph['robot']; robots?: NodeGraph['robots']; eos_instances?: NodeGraph['eos_instances']; nodes: Record<string, Omit<NodeInstance, 'id'>>; [key: string]: unknown }

export interface NodeGraphDocument { revision: string; graph: NodeGraph; pool_name?: string; read_only?: boolean; diagnostics?: NodeGraphDiagnostic[]; warnings?: NodeGraphDiagnostic[] }

export interface NodeGraphDiagnostic { path: string; code?: string; message: string }

export interface GraphNodeReference { node_type: string; path: string }
export interface GraphPortReference { node: GraphNodeReference; direction: 'input' | 'output'; data_type: string; port: string }
export interface GraphEdgeReference { output: GraphPortReference; input: GraphPortReference }
export interface ValidatedEdge { reference?: GraphEdgeReference; path: string; source: string; output?: string; target: string; input: string; route_class: string; fixed: boolean; qos_eligible: boolean; routed: boolean; priority: number; frequency_hz?: number; data_type: string; transport: string }

export interface NodeGraphValidation { valid: boolean; diagnostics: NodeGraphDiagnostic[]; warnings?: NodeGraphDiagnostic[]; edges?: ValidatedEdge[] }

export interface ConnectionPreviewResult { allowed: boolean; edge?: ValidatedEdge; diagnostic?: NodeGraphDiagnostic }

export interface ProcessStatus {
  schema_version: '0.1.0' | '1.0.0';
  saved_revision?: string;
  active_revision?: string | null;
  state?: 'stopped' | 'starting' | 'stopping' | 'running' | 'degraded';
  startup_phase?: string | null;
  last_error?: string | null;
  run_id?: string | null;
  data_admission_open?: boolean;
  run_id_state?: 'none' | 'known' | 'unknown' | 'unavailable';
  terminal?: StopTerminal | null;
  processes: { id: string; pid?: number; restarts: number; state?: string; last_error?: string | null; error?: string | null; health?: { error?: string | null } }[];
}

/** Run/Restart returns a launch receipt; read process status separately. */
export interface RunControlReply { started: string[]; active_revision: string; run_id: string }

/** Stop is a terminal owner reply, not a process-status snapshot. */
export interface StopTerminal { run_id: string; outcome: 'confirmed' | 'unknown'; reason_code: string | null; processes: { id: string; outcome: 'confirmed' | 'unknown'; reason_code: string | null }[] }

export interface StopControlReply { stopped: string[]; terminal: StopTerminal | null }

export interface InstalledPackage { schema_version: 1 | 2; id: string; version: string; source_commit: string | null; asset_sha256: string | null; local_link: string | null; configurable?: boolean }

export interface NodeSetDefinition {
  package: { id: string; version: string };
  id: string;
  label?: { en: string; cn: string };
  description?: { en: string; cn: string };
  parameters: Record<string, { type: 'string'; default?: string }>;
  nodes: { ref: string; core: string; layer: string; group?: string; profile: NodeInstance }[];
}

export interface NodeSetPreview { graph: NodeGraph; added_paths: string[] }

export interface SetupStatus { ready?: boolean; issues?: string[]; [key: string]: unknown }

export interface LogLine { timestamp: string; level: string; source: string; message: string; core?: string; node_path?: string | null; event_code?: string; run_id?: string; correlation_id?: string | null; pid?: number | null; fields?: Record<string, string | number | boolean | null> }

export interface LogPage { lines: LogLine[]; next_cursor: string | null; rotated: boolean }

export type LogLevel = 'trace' | 'debug' | 'info' | 'warn' | 'error';

export interface LogScope { kind: 'manager_session' | 'deployment_run'; run_id: string; active_revision: string | null }

export interface LogAnchor { kind: 'first_prelaunch_failure' | 'first_ready_or_failure'; state: 'pending' | 'found' | 'unavailable'; event: LogLine | null }

export type LogDiagnosticCode = 'log_run_changed' | 'log_cursor_expired' | 'log_collector_gap' | 'log_anchor_unavailable';

export interface LogDiagnostic { code: LogDiagnosticCode; count: number | null }

export interface CurrentLogPage extends LogPage { scope: LogScope; anchor: LogAnchor; diagnostics: LogDiagnostic[]; next_cursor: string }

export interface CurrentLogQuery { source: string; level: LogLevel; node_path?: string; correlation_id?: string; cursor?: string; limit?: number }

export interface CoreReadinessEntry { core: string; path: string | null; version: string | null; compatible: boolean; configured: boolean; enabled?: boolean; graph_configured: boolean; running: boolean; ready: boolean; reason?: string | null; action?: string | null }

export interface CoreReadiness { cores: CoreReadinessEntry[] }

export interface LinkPreview { id: string; version: string; ready: boolean; issues: string[] }

export interface AdapterFamilyOption { id: string; device_kinds: string[]; package?: { id: string; version: string }; compiled: boolean; transport: string; description: string; available: boolean; reason?: string }

export interface PrimitiveBindingOption { node_type: string; device_kind: string; movement_types: string[]; available: boolean; reason?: string }

export interface HardwareTargetOption { path: string; node_type: string; device_kind: string; adapter_type: string; movement_types: string[]; available: boolean; reason?: string }

export interface SettingOption { value: string; label: string; description: string; available: boolean; reason_code: string | null; reason: string | null; profile?: NodeInstance }

export interface SettingOptionGroup { node_path: string; setting: string; selected: string | null; options: SettingOption[] }

export interface NodeOptions { adapter_families: AdapterFamilyOption[]; primitive_bindings: PrimitiveBindingOption[]; targets: HardwareTargetOption[]; setting_options?: SettingOptionGroup[]; graph_revision?: string | null; read_only?: boolean }

export interface PrimitiveSpec { name: string; version: string; device_class: string; movement_type: string; description: string }

export interface GraphPoolEntry { name: string; revision: string; version: string }

export interface NodeTypeCatalog { types: NodeTypeDefinition[]; data_types?: DataTypeDefinition[]; primitive_specs?: PrimitiveSpec[]; adapter_families?: (AdapterFamilyOption & { loadable?: boolean })[] }

export interface GraphCatalogSnapshot { graph: NodeGraphDocument; selected: NodeTypeCatalog | null; global: NodeTypeCatalog | null; reason: string | null }

export interface PackageConfigField {
  name: string;
  type: 'string' | 'integer' | 'boolean' | 'directory' | 'file' | 'enum';
  required: boolean;
  label: { en: string; cn: string };
  description: { en: string; cn: string };
  note?: { en: string; cn: string };
  default?: string | number | boolean;
  min?: number;
  max?: number;
  options?: { value: string; label: { en: string; cn: string } }[];
}

export interface PackageConfigSection {
  id: string;
  label: { en: string; cn: string };
  description: { en: string; cn: string };
  fields: PackageConfigField[];
}

export interface PackageConfigDescriptor {
  contract: 'isos.package-config@v1';
  schema_version: '0.1.0';
  sections: PackageConfigSection[];
}

export interface PackageConfigDocument {
  id: string;
  version: string;
  deployment: string;
  revision: string;
  toml: string;
  descriptor: PackageConfigDescriptor;
  values: Record<string, unknown>;
}

export interface PackageConfigValidation { valid: boolean; diagnostics: { path?: string; code?: string; message: string }[] }

export interface OwnerProcessStatus {
  id: string;
  kind?: 'process' | 'node';
  state: 'queued' | 'starting' | 'ready' | 'failed' | 'exited' | 'stopped';
  pid?: number | null;
}

export interface OwnerServiceHealth {
  core: 'eos' | 'ei';
  id?: string;
  state: 'starting' | 'idle' | 'ready' | 'running' | 'exited' | 'degraded' | 'failed' | 'unavailable';
  run_id?: string | null;
  revision?: string | null;
  reason?: string;
  current_process?: string | null;
  processes?: OwnerProcessStatus[];
}

export interface SystemHealth { service: 'isos'; state: 'ready'; owners: OwnerServiceHealth[] }

export interface PackageDownloadPreview {
  id: string; version: string; publisher: string; source_url: string | null;
  url: string; size_bytes: number; sha256: string; trust: string; approval: string;
}

export interface ButtonActivation {
  schema_version: '0.2.0';
  source_node: string;
  output: 'activation';
  data_type: 'button_activation@v0.2';
  run_id: string;
  active_revision: string;
  payload: { event_id: string; kind: 'activate' };
}

export interface ButtonActivationResult {
  event_id: string;
  command_id: string;
  status: 'accepted' | 'running' | 'succeeded' | 'failed' | 'cancelled' | 'outcome_unknown';
  joint_positions_rad?: number[];
}

export interface ButtonResultQuery {
  schema_version: '0.2.0';
  source_node: string;
  run_id: string;
  active_revision: string;
  event_id: string;
}

export interface ExternalNodeRequest {
  schema_version: 1;
  node_path: string;
  run_id: string;
  active_revision: string;
  op: 'input' | 'read';
  port: string;
  payload: unknown;
}

export interface ExternalNodeReply {
  node_path: string;
  port: string;
  run_id: string;
  active_revision: string;
  payload: unknown;
}

export interface ArmMonitorObservation {
  run_id: string;
  revision: string;
  source_node: 'eos/hardware/mock/arm' | 'eos/hardware/mock/arm_observer';
  sequence: number;
  sampled_at_monotonic_ns: number;
  joint_names: string[];
  joint_positions_rad: number[] | null;
  state: 'ready' | 'degraded' | 'stale' | 'stopped';
  reason_code: string | null;
}

export interface ArmMonitorSnapshot {
  state: 'running' | 'stopped';
  data_type: 'arm_monitor_state@v0.2';
  run_id: string | null;
  active_revision: string | null;
  observation: ArmMonitorObservation | null;
}

export interface VisionBinding { monitor_path: string; transfer_path: string; source_path: string; label: string; interval_ms: number | null }

export interface VisionBindings { run_id: string; revision: string; bindings: VisionBinding[] }

export interface ImageFrame { sample: { source_time_ns: number; clock: string; sequence: number; frame_id: string }; width_px: number; height_px: number; encoding: 'jpeg' | 'rgb8'; data: string }

export interface GraphVisionFrame { op: 'frame'; run_id: string; revision: string; monitor_path: string; transfer_path: string; source_path: string; output_sequence: number; frame: ImageFrame }

export interface BinaryVisionFrame extends Omit<GraphVisionFrame, 'frame'> { sample: ImageFrame['sample']; width_px: number; height_px: number; encoding: 'jpeg' }

export interface RuntimeStatusSnapshot { process_status: ProcessStatus; system_health: SystemHealth }

export interface UiConfig { default_interface: 'web' | 'tui'; locale: 'en' | 'cn'; api_origin: string; poll_interval_ms?: number }
