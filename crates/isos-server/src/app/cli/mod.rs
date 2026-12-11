pub(crate) mod node;
pub(crate) mod graph;
mod commands;
pub(crate) mod authoring;
pub(crate) mod bindings;
pub(crate) use commands::*;
mod product;
pub(crate) use product::*;

use clap::{Args, Parser, Subcommand};
use clap_complete::Shell;
use std::path::PathBuf;

#[derive(Parser)]
#[command(
  name = "isos",
  version,
  disable_version_flag = true,
  about = "Launch and manage IsOS with EI and EOS",
  after_help = "MODES\n  dev: local source and installed binaries; setup can render configuration.\n  product (default): exact verified release pins; no source build at Run.\n\nSTART\n  Run `isos` to start the manager and default UI, or `isos status` to inspect the deployment.\n  Run `isos <command> --help` for command details."
)]
pub(crate) struct Cli {
  /// Print the IsOS product version without initializing a home.
  #[arg(short = 'v', long = "version", visible_short_alias = 'V', action = clap::ArgAction::Version)]
  pub(crate) version: Option<bool>,
  /// Select an isolated launch profile.
  #[arg(long, global = true)]
  pub(crate) profile: Option<String>,
  #[arg(long = "generate-completion", hide = true)]
  pub(crate) generate_completion: Option<Shell>,
  #[arg(
    long,
    global = true,
    env = "ISOS_DEPLOYMENT",
    default_value = "default"
  )]
  pub(crate) deployment: String,
  #[command(subcommand)]
  pub(crate) command: Option<CommandLine>,
}

#[derive(Subcommand)]
pub(crate) enum CommandLine {
  /// Create, check and apply a named graph from the selected home.
  Graph {
    #[command(subcommand)]
    command: graph::GraphCommand,
  },
  /// Create and inspect isolated launch targets.
  Profile {
    #[command(subcommand)]
    command: ProfileCommand,
  },
  /// Inspect and debug applied graph nodes through their owners.
  Node {
    #[command(subcommand)]
    command: node::NodeCommand,
  },
  /// Generate reviewed package contracts from Protobuf sources.
  Proto {
    #[command(subcommand)]
    command: ProtoCommand,
  },
  /// List or inspect compiled canonical graph payload types.
  Type {
    #[command(subcommand)]
    command: TypeCommand,
  },
  /// Observe a node output (shortcut for node echo).
  Echo(node::EchoArgs),
  /// Publish one debug input (shortcut for node pub).
  Pub(node::PubArgs),
  /// Open the browser workbench without starting EI or EOS deployment workers.
  Web,
  /// Open the terminal workbench, starting the IsOS server if needed.
  Tui,
  /// Build and install all three cores from a source checkout.
  Install { source: PathBuf },
  #[command(hide = true)]
  BuildOfficialBindings {
    #[arg(long)]
    output: PathBuf,
  },
  /// Refresh and list available unified product releases.
  Update,
  /// Install a verified unified product release.
  Upgrade { version: Option<String> },
  /// Initialize the deployment without starting processes.
  Init {
    #[arg(long, value_parser = ["dev", "product"])]
    mode: Option<String>,
  },
  /// Open the local configuration page.
  Open,
  /// Run the deployment graph.
  Run {
    /// Run the API and deployment without starting or opening the UI.
    #[arg(long)]
    no_ui: bool,
  },
  /// Serve the configuration UI and API without starting deployment workers.
  Serve {
    #[arg(long)]
    ui_live: bool,
    /// Serve only the API and manager.
    #[arg(long, conflicts_with = "ui_live")]
    no_ui: bool,
  },
  /// Manage the local Island-port account session.
  Auth {
    #[command(subcommand)]
    command: AuthCommand,
  },
  /// Start every enabled deployment node in dependency order.
  Start,
  /// Emergency stop for this workspace, independent of the manager and run ID.
  Stop {
    /// Read the configured emergency stop code from standard input.
    #[arg(long)]
    code_stdin: bool,
  },
  /// Inspect possible local processes or request an owner-controlled stop.
  PhysicalStop {
    #[command(subcommand)]
    command: PhysicalStopCommand,
  },
  /// Control only the applied deployment.
  Deployment {
    #[command(subcommand)]
    command: DeploymentCommand,
  },
  /// Stop and start the active deployment using its saved graph.
  Restart,
  /// Show deployment and per-node process status; optionally emit JSON.
  Status {
    #[arg(long)]
    json: bool,
  },
  /// Exercise the saved demo button and monitor through the local API.
  Demo {
    #[command(subcommand)]
    command: DemoCommand,
  },
  /// Read recent unified logs for a source or all sources.
  Logs {
    #[arg(default_value = "all", env = "ISOS_LOG_DEFAULT_SOURCE")]
    source: String,
    #[arg(long, default_value_t = 100)]
    lines: u32,
    #[arg(long, default_value = "info", value_parser = ["trace", "debug", "info", "warn", "error"])]
    level: String,
    #[arg(long, default_value = "log", value_parser = ["log", "jsonl", "json"])]
    format: String,
    #[arg(long)]
    follow: bool,
    /// Read the pinned first event and current deployment-run page.
    #[arg(long)]
    current: bool,
  },
  /// Check the shared graph, package, binaries, and manager readiness.
  Doctor,
  /// Initialize, inspect, validate, or apply a deployment graph.
  Config {
    #[command(subcommand)]
    command: ConfigCommand,
  },
  /// Search, install, verify, link, or remove versioned packages.
  #[command(name = "pkg", alias = "packages")]
  Packages {
    #[command(subcommand)]
    command: PackageCommand,
  },
  /// Inspect skill nodes and manage installed skill packages.
  Skills {
    #[command(subcommand)]
    command: LibraryCommand,
  },
  /// Inspect service nodes and manage installed service packages.
  Services {
    #[command(subcommand)]
    command: ServiceCommand,
  },
  /// Inspect backend nodes and manage hardware or service packages.
  Backends {
    #[command(subcommand)]
    command: LibraryCommand,
  },
  /// Serve the owner-only manager API on a Unix socket.
  Daemon,
}

#[derive(Subcommand)]
pub(crate) enum DeploymentCommand {
  /// Start the applied deployment and return after its owners report readiness.
  Start,
  Stop,
  Status,
}

#[derive(Subcommand)]
pub(crate) enum DemoCommand {
  /// Submit one demo button activation. Use a fresh event ID for each click.
  Activate { event_id: String },
  /// Read the outcome of a previously submitted demo activation.
  Result { event_id: String },
  /// Read the current demo arm observation.
  Monitor,
}

#[derive(Subcommand)]
pub(crate) enum PhysicalStopCommand {
  /// Inspect manager status and possible local process candidates.
  Check,
  /// Ask the IsOS manager to stop, then inspect remaining candidates.
  Stop,
  /// Record operator-reviewed safety for an interrupted historical stop.
  Recover {
    #[arg(long)]
    run_id: String,
    #[arg(long)]
    attest_safe: bool,
  },
}

#[derive(Subcommand)]
pub(crate) enum ServiceCommand {
  List,
  Validate,
  Start {
    id: String,
  },
  Stop {
    id: String,
  },
  Restart {
    id: String,
  },
  Status {
    id: Option<String>,
  },
  Logs {
    id: String,
    #[arg(long, default_value_t = 100)]
    lines: usize,
  },
  Adapter {
    #[arg(value_parser = ["models"])]
    provider: String,
    repo: PathBuf,
    alias: String,
  },
  /// Install a release or build a source checkout; source builds prepare verified files for Apply and Run.
  Install(InstallArgs),
  Remove {
    id: String,
    version: String,
  },
}

#[derive(Subcommand)]
pub(crate) enum PackageConfigCommand {
  Show {
    pin: String,
  },
  Validate {
    pin: String,
    file: PathBuf,
  },
  /// Check saved values or a draft using the package's optional checker.
  Check {
    pin: String,
    file: Option<PathBuf>,
    /// Use this saved graph pool entry for selection-scoped checking.
    #[arg(long, requires = "graph_revision")]
    graph: Option<String>,
    /// Exact saved revision of the named or bound graph.
    #[arg(long)]
    graph_revision: Option<String>,
  },
  /// Read recent explicit Check outcomes for an exact package slot.
  History {
    pin: String,
  },
  Import {
    pin: String,
    file: PathBuf,
    #[arg(long)]
    revision: String,
  },
}

#[derive(Subcommand)]
pub(crate) enum AuthCommand {
  /// Sign in with the IslandOS GitHub OAuth app.
  Login,
  /// Revoke and remove the locally saved Island-port session.
  Logout,
  /// Show the signed-in Island-port account and role.
  Whoami,
}

fn demo_templates() -> clap::builder::PossibleValuesParser {
  use clap::builder::{PossibleValue, PossibleValuesParser};
  PossibleValuesParser::new([
    PossibleValue::new("demo"),
    PossibleValue::new("demo-mujoco"),
    // Installed-product qualification still uses the built-in Mock owner.
    PossibleValue::new("mock").hide(true),
  ])
}

#[derive(Subcommand)]
pub(crate) enum ConfigCommand {
  Init {
    /// Select the software or MuJoCo demo.
    #[arg(long, value_parser = demo_templates(), default_value = "demo")]
    template: String,
    #[arg(long)]
    output: Option<PathBuf>,
  },
  Validate {
    file: PathBuf,
  },
  Apply {
    file: PathBuf,
    #[arg(long)]
    revision: Option<String>,
  },
  Show,
}

#[derive(Subcommand)]
pub(crate) enum ProfileCommand {
  /// Create an isolated home without downloading packages or starting workers.
  Create {
    name: String,
    /// Absolute profile home (defaults beneath the XDG IsOS data directory).
    #[arg(long)]
    path: Option<PathBuf>,
    /// Absolute shared package store directory.
    #[arg(long)]
    store: Option<PathBuf>,
    /// Bind an existing graph as the profile's initial launch target.
    #[arg(long)]
    graph: Option<PathBuf>,
  },
  List,
  Show {
    name: String,
  },
}

#[derive(clap::Subcommand)]
pub(crate) enum PackageSourceCommand {
  /// List locally configured Centers, including disabled entries.
  List,
  /// Add a Center with an explicitly trusted key and namespace policy.
  Add {
    id: String,
    url: String,
    #[arg(long)]
    public_key: String,
    #[arg(long = "namespace", required = true)]
    namespaces: Vec<String>,
    #[arg(long)]
    mirror: Option<String>,
    #[arg(long)]
    rotation_proof_file: Option<PathBuf>,
    /// The signed index schema must be version 2.
    #[arg(long, default_value_t = 2)]
    index_schema: u32,
    #[arg(long, default_value_t = 86400)]
    refresh_interval_seconds: u64,
    #[arg(long)]
    disabled: bool,
  },
  /// Remove a source entry while retaining its verified index and installed receipts.
  Remove { id: String },
}

#[derive(clap::Subcommand)]
pub(crate) enum PackageIndexCommand {
  /// Refresh an enabled Center or all enabled Centers when no source is given.
  Update {
    source: Option<String>,
    /// Retrieve the origin-signed snapshot through another configured Center.
    #[arg(long, requires = "source")]
    via: Option<String>,
  },
  /// Verify and cache an origin-signed index carried on disk.
  Import {
    source: String,
    file: PathBuf,
  },
  List {
    source: String,
  },
  /// Search one trusted Center's cached releases without network access.
  Search {
    source: String,
    #[arg(default_value = "")]
    query: String,
    #[arg(long, default_value_t = 0)]
    offset: u32,
    #[arg(long, default_value_t = 20)]
    limit: u32,
    /// Filter contributions by owner: isos, ei, or eos.
    #[arg(long)]
    owner: Option<String>,
    /// Filter contribution kind: node, type, service, adapter, or graph.
    #[arg(long)]
    contribution: Option<String>,
    /// Include only releases with a selectable asset for this product host.
    #[arg(long)]
    compatible_only: bool,
  },
  /// Verify a signed lineage statement for the exact cached release.
  Lineage {
    source: String,
    id: String,
    version: String,
  },
  /// Fetch and verify reviewed UUID evidence for an earlier exact release.
  HistoricalProof {
    source: String,
    id: String,
    version: String,
    /// Verify a previously fetched proof instead of contacting the Center.
    #[arg(long)]
    statement: Option<PathBuf>,
    /// Export the two handoff digests and full public review binding.
    #[arg(long)]
    handoff: bool,
  },
  /// Inspect one exact reviewed transfer under the selected Center signing key.
  Transfer {
    source: String,
    uuid: String,
    revision: u64,
    /// Verify a previously fetched signed envelope from disk.
    #[arg(long)]
    statement: Option<PathBuf>,
  },
  /// Fetch and verify one exact Center origin proof for offline use.
  OriginProof {
    source: String,
    uuid: String,
    sequence: u64,
  },
  /// Inspect a cached exact release for one trusted Center.
  Info {
    source: String,
    id: String,
    version: String,
  },
}

#[derive(Subcommand)]
pub(crate) enum PackageCommand {
  /// Scaffold a node SDK package in a fresh directory.
  New {
    id: String,
    /// Select the SDK interface. Defaults to ei.owner.stage.v1.
    #[arg(long)]
    interface: Option<authoring::TargetInterface>,
    #[arg(long)]
    sdk_source: Option<PathBuf>,
    /// Add a configuration form and an optional one-shot checker.
    #[arg(long)]
    with_check: bool,
    /// Add one plain Protobuf file and bind its message to the sample graph ports.
    #[arg(long)]
    with_proto: bool,
    #[arg(long)]
    output: Option<PathBuf>,
  },
  /// Build the selected SDK targets and assemble a local package archive.
  Build {
    #[arg(long, default_value = ".")]
    source: PathBuf,
    #[arg(long)]
    output: PathBuf,
    #[arg(long)]
    version: Option<String>,
  },
  /// Prepare a Python checker runtime from local CPython 3.12 or a verified Linux kit.
  PrepareCheckerRuntime {
    /// Explicit interpreter path. By default, use python3.12 on PATH.
    #[arg(long, conflicts_with = "kit")]
    python: Option<PathBuf>,
    /// Local checker runtime kit archive.
    #[arg(long, requires = "sha256")]
    kit: Option<PathBuf>,
    /// Expected SHA-256 from the trusted kit publisher.
    #[arg(long, requires = "kit")]
    sha256: Option<String>,
    /// Fresh runtime directory.
    #[arg(long, default_value = "checker-runtime")]
    output: PathBuf,
  },
  /// List the installed official datatypes or inspect one exact type ID.
  Sdk {
    type_id: Option<String>,
    #[arg(long)]
    json: bool,
  },
  /// Generate package-owned Rust, Python and C++ bindings from an exact JSON descriptor.
  Bindings {
    descriptor: PathBuf,
    #[arg(long)]
    output: PathBuf,
    /// Verify existing generated artifacts match this descriptor.
    #[arg(long)]
    check: bool,
  },
  /// Edit the checkout's declared package dependencies using a signed Center index.
  Dep {
    #[command(subcommand)]
    command: PackageDependencyCommand,
  },
  /// Manage local signed Package Center sources.
  Sources {
    #[command(subcommand)]
    command: PackageSourceCommand,
  },
  /// Refresh or inspect a configured Center's signed local index.
  Index {
    #[command(subcommand)]
    command: PackageIndexCommand,
  },
  /// Inspect verified UUID-keyed package slots offline.
  Identity {
    #[command(subcommand)]
    command: PackageIdentityCommand,
  },
  /// Build a private checkout and register its development source slot.
  AddPath {
    path: PathBuf,
    /// Require this exact package ID from the build.
    #[arg(long)]
    id: Option<String>,
    /// Authorize building the selected source checkout.
    #[arg(long, required = true)]
    allow_source_build: bool,
    /// Require this previously bound absolute checkout path when moving a lineaged package.
    #[arg(long, conflicts_with = "approve_plan")]
    rebind_from: Option<PathBuf>,
    /// Approve the resolved dependency plan for an already-prepared checkout.
    #[arg(long)]
    approve_plan: Option<String>,
  },
  /// Preview or bind the exact verified package lineage of a saved graph.
  BindLineage {
    #[arg(long)]
    graph: PathBuf,
    /// Write the bindings only if the saved graph still has this revision.
    #[arg(long)]
    revision: Option<String>,
    /// Bind to UUID-keyed archives from the selected signed Center.
    #[arg(long, requires = "center")]
    uuid_store: bool,
    #[arg(long, requires = "uuid_store")]
    center: Option<String>,
    /// Preview a draft upgrade while retaining the saved graph's UUID authority.
    #[arg(long, requires = "uuid_store")]
    from_draft: Option<PathBuf>,
    /// Exact draft revision returned by the upgrade preview.
    #[arg(long, requires_all = ["from_draft", "revision"])]
    draft_revision: Option<String>,
  },
  /// Refresh and save requirements for an explicitly edited graph.
  Requirements {
    #[arg(long)]
    graph: PathBuf,
  },
  /// Build and verify a source candidate in an isolated store; runtime replay is required to qualify it.
  Check {
    #[arg(long)]
    source: PathBuf,
    #[arg(long)]
    version: String,
    #[arg(long)]
    output: PathBuf,
    /// Candidate graph for owner catalog and interface admission.
    #[arg(long)]
    graph: Vec<PathBuf>,
    /// Deployment-local package configuration used by the isolated replay.
    #[arg(long)]
    package_config: Option<PathBuf>,
    /// Qualify using exact archives already installed from this signed Center.
    #[arg(long)]
    center: Option<String>,
  },
  /// Publish exactly the assets from a qualified check directory.
  Release {
    #[arg(long)]
    checked: PathBuf,
  },
  Search {
    #[arg(default_value = "")]
    query: String,
    #[arg(long, default_value_t = 0)]
    offset: u32,
    #[arg(long, default_value_t = 20)]
    limit: u32,
  },
  Info {
    id: String,
    #[arg(long, default_value = "latest")]
    version: String,
  },
  /// Refresh available upgrades for locally installed packages only.
  Update {
    /// Review installed signed packages against verified local Center indices.
    #[arg(long)]
    signed: bool,
  },
  /// Synchronize exact package pins from a graph before validation and Apply.
  Sync {
    /// Graph file; defaults to the selected deployment's bound graph.
    #[arg(long)]
    graph: Option<PathBuf>,
    /// Asset-bound download approvals printed by a previous sync (repeatable).
    #[arg(long)]
    approve_download: Vec<String>,
    /// Approval digest covering the complete dependency and disk-space plan.
    #[arg(long)]
    approve_plan: Option<String>,
  },
  /// Install catalog upgrades found by the last package update.
  Upgrade {
    id: Option<String>,
    /// Approval digest for one exact package asset (requires ID).
    #[arg(long)]
    approve_download: Option<String>,
  },
  Install(InstallArgs),
  /// Edit deployment-local TOML for one exact installed package pin.
  Configure {
    pin: String,
    /// Offer the selected service's verified setup helper before editing.
    #[arg(long)]
    service: Option<String>,
  },
  /// Inspect, validate, or import package configuration.
  Config {
    #[command(subcommand)]
    command: PackageConfigCommand,
  },
  Link {
    id: String,
    version: String,
    path: PathBuf,
    #[arg(long)]
    manifest: Option<PathBuf>,
  },
  List {
    #[arg(long)]
    json: bool,
  },
  /// List node sets contributed by installed package releases.
  NodeSets,
  /// List verified complete graphs contributed by an installed package.
  Graphs {
    id: String,
    version: String,
  },
  /// Import a package graph after preparing its dependencies; does not Apply or Run it.
  InstallGraph {
    id: String,
    version: String,
    graph_id: String,
    #[arg(long)]
    name: String,
    #[arg(long)]
    approve_plan: Option<String>,
  },
  /// Compose one installed node set into a graph and print the preview JSON.
  PreviewSet {
    id: String,
    version: String,
    set_id: String,
    graph: PathBuf,
    #[arg(long)]
    values: Option<PathBuf>,
  },
  Verify {
    manifest: PathBuf,
    asset: PathBuf,
  },
  /// Uninstall an exact release after checking all profile and deployment references.
  #[command(name = "uninstall", visible_alias = "remove")]
  Remove {
    id: String,
    version: String,
  },
}

#[derive(Subcommand)]
pub(crate) enum PackageDependencyCommand {
  /// Record an exact dependency and its verified UUID in the package source manifest.
  Add {
    id: String,
    #[arg(long)]
    version: String,
    #[arg(long)]
    center: String,
    #[arg(long, default_value = ".")]
    source: PathBuf,
  },
}

#[derive(Subcommand)]
pub(crate) enum PackageIdentityCommand {
  /// List verified receipts from the UUID store.
  List,
  /// Verify and print the receipt for an exact UUID and release version.
  Verify { uuid: String, version: String },
  /// Verify and show the original and current Package Center authority for a UUID.
  Authority { uuid: String },
  /// Preview or accept a jointly signed Package Center authority handoff.
  Transfer {
    uuid: String,
    #[arg(required_unless_present = "from_center")]
    proof: Option<PathBuf>,
    /// Fetch the exact proof from this configured Center.
    #[arg(long, conflicts_with = "proof", requires = "sequence")]
    from_center: Option<String>,
    #[arg(long, requires = "from_center")]
    sequence: Option<u64>,
    #[arg(long)]
    approve_plan: Option<String>,
  },
  /// Preview or adopt an exact historical release with a Center's reviewed UUID proof.
  Adopt {
    id: String,
    version: String,
    #[arg(long)]
    center: String,
    /// Use a previously fetched signed historical proof.
    #[arg(long)]
    statement: Option<PathBuf>,
    /// Use the original release archive from disk.
    #[arg(long)]
    asset: Option<PathBuf>,
    #[arg(long)]
    approve_plan: Option<String>,
  },
  /// Export handoff evidence from a verified installed historical archive.
  HistoricalEvidence { uuid: String, version: String },
  /// Remove an unreferenced archive by exact UUID and release version.
  Remove { uuid: String, version: String },
}

#[derive(Args, Default)]
pub(crate) struct InstallArgs {
  #[arg(conflicts_with = "graph")]
  id: Option<String>,
  /// Install all exact requirements from this graph; does not edit or Apply it.
  #[arg(long, conflicts_with_all = ["id", "version", "manifest", "asset", "source", "allow_source_build", "allow_unapproved", "reinstall"])]
  graph: Option<PathBuf>,
  /// Resolve an exact pin and its dependencies using one configured, signed Center cache.
  #[arg(long, conflicts_with_all = ["graph", "manifest", "source", "allow_source_build", "allow_unapproved", "approve_download", "reinstall"])]
  center: Option<String>,
  /// Install signed releases into the UUID-keyed store.
  #[arg(long, requires = "center")]
  uuid_store: bool,
  /// Repair an existing exact release using its original verified metadata.
  #[arg(long, conflicts_with = "source")]
  reinstall: bool,
  #[arg(long, default_value = "latest")]
  version: String,
  #[arg(long)]
  manifest: Option<PathBuf>,
  #[arg(long)]
  asset: Option<PathBuf>,
  #[arg(long)]
  source: Option<PathBuf>,
  /// Require this previously bound absolute checkout path when moving a lineaged package.
  #[arg(long, requires = "source", conflicts_with = "approve_plan")]
  rebind_from: Option<PathBuf>,
  #[arg(long)]
  allow_source_build: bool,
  #[arg(long)]
  allow_unapproved: bool,
  /// Approval digest printed with the exact catalog asset preview (for scripts).
  #[arg(long)]
  approve_download: Vec<String>,
  /// Approve the complete resolved dependency and disk-space plan.
  #[arg(long)]
  approve_plan: Option<String>,
}

#[derive(Subcommand)]
pub(crate) enum LibraryCommand {
  List {
    #[arg(long)]
    json: bool,
  },
  Info {
    node: String,
  },
  Status {
    node: String,
    #[arg(long)]
    json: bool,
  },
  Install(InstallArgs),
  Remove {
    id: String,
    version: String,
  },
}

/// Quote a command in the same selected profile and deployment.
pub(crate) fn invocation(deployment: &str, args: &[&str]) -> anyhow::Result<String> {
  let profile = std::env::var("ISOS_PROFILE").ok();
  let launcher = std::env::var("ISOS_CLI_LAUNCHER").unwrap_or_else(|_| "isos".into());
  let mut words = vec![launcher.as_str()];
  if let Some(profile) = profile.as_deref() {
    words.extend(["--profile", profile]);
  }
  words.extend(["--deployment", deployment]);
  words.extend_from_slice(args);
  Ok(shlex::try_join(words)?)
}

#[derive(Subcommand)]
pub(crate) enum ProtoCommand {
  /// Project explicitly selected graph messages and inspect or update the package lock.
  Generate {
    #[arg(long, default_value = ".")]
    source: std::path::PathBuf,
    #[arg(long)]
    output: Option<std::path::PathBuf>,
    /// A top-level Protobuf symbol, optionally followed by @v<major>.<minor>.
    #[arg(long = "export")]
    exports: Vec<String>,
    #[arg(long, conflicts_with = "check")]
    write_lock: bool,
    #[arg(long, conflicts_with = "exports")]
    check: bool,
  },
}

#[derive(Subcommand)]
pub(crate) enum TypeCommand {
  /// List exact canonical datatype IDs.
  List {
    #[arg(long)]
    json: bool,
  },
  /// Show the complete canonical descriptor for one exact ID.
  Info { id: String },
}

impl TypeCommand {
  pub(crate) fn run(&self) -> anyhow::Result<()> {
    use island_node_sdk::contracts::{all_data_types, data_type};

    match self {
      Self::List { json } => {
        let descriptors = all_data_types();
        let mut ids: Vec<_> = descriptors
          .iter()
          .map(|descriptor| descriptor["id"].as_str().expect("validated datatype ID"))
          .collect();
        ids.sort_unstable();
        if *json {
          println!("{}", serde_json::to_string_pretty(&ids)?);
        } else {
          for id in ids {
            println!("{id}");
          }
        }
      }
      Self::Info { id } => {
        let descriptor = data_type(id)
          .ok_or_else(|| anyhow::anyhow!("unknown canonical datatype {id}; see isos type list"))?;
        println!("{}", serde_json::to_string_pretty(&descriptor)?);
      }
    }
    Ok(())
  }
}
