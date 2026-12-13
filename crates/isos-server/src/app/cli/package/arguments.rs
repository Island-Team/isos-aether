use super::authoring;
use clap::{Args, Subcommand};
use std::path::PathBuf;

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
  /// Create an external service package layout in a fresh directory.
  New {
    id: String,
    /// Generate a node SDK sample for the selected interface instead of the external service layout.
    #[arg(long)]
    interface: Option<authoring::TargetInterface>,
    #[arg(long)]
    sdk_source: Option<PathBuf>,
    /// Add a configuration form and checker to an explicit node SDK sample.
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
  /// Rebuild the installed @source slots from registered local checkouts.
  RebuildSources,
  /// Build a private checkout and register its development source slot.
  AddPath {
    path: PathBuf,
    /// Require this exact package ID from the build.
    #[arg(long)]
    id: Option<String>,
    #[arg(long, hide = true)]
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
  /// Select installed named pins and their dependencies in a profile without changing a graph.
  Select {
    #[arg(required_unless_present = "clear", value_name = "ID@VERSION")]
    pins: Vec<String>,
    /// Clear the profile package selection while stopped.
    #[arg(long, conflicts_with = "pins")]
    clear: bool,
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
  /// Inspect and prepare local prerequisites for an installed package.
  Init {
    pin: String,
    /// Check one service instance; defaults to all declared services.
    #[arg(long)]
    service: Option<String>,
    /// Validate and save a complete local TOML draft without opening an editor.
    #[arg(long)]
    values: Option<PathBuf>,
  },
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
  pub(super) id: Option<String>,
  /// Install all exact requirements from this graph; does not edit or Apply it.
  #[arg(long, conflicts_with_all = ["id", "version", "manifest", "asset", "source", "allow_source_build", "allow_unapproved", "reinstall"])]
  pub(super) graph: Option<PathBuf>,
  /// Resolve an exact pin and its dependencies using one configured, signed Center cache.
  #[arg(long, conflicts_with_all = ["graph", "manifest", "source", "allow_source_build", "allow_unapproved", "approve_download", "reinstall"])]
  pub(super) center: Option<String>,
  /// Install signed releases into the UUID-keyed store.
  #[arg(long, requires = "center")]
  pub(super) uuid_store: bool,
  /// Repair an existing exact release using its original verified metadata.
  #[arg(long, conflicts_with = "source")]
  pub(super) reinstall: bool,
  #[arg(long, default_value = "latest")]
  pub(super) version: String,
  #[arg(long)]
  pub(super) manifest: Option<PathBuf>,
  #[arg(long)]
  pub(super) asset: Option<PathBuf>,
  /// Build and install the explicitly selected local checkout.
  #[arg(long)]
  pub(super) source: Option<PathBuf>,
  /// Build from local inputs without network access or dependency downloads.
  #[arg(long, requires = "source", conflicts_with = "approve_plan")]
  pub(super) offline: bool,
  /// Require this previously bound absolute checkout path when moving a lineaged package.
  #[arg(long, requires = "source", conflicts_with = "approve_plan")]
  pub(super) rebind_from: Option<PathBuf>,
  #[arg(long, hide = true)]
  pub(super) allow_source_build: bool,
  #[arg(long)]
  pub(super) allow_unapproved: bool,
  /// Approval digest printed with the exact catalog asset preview (for scripts).
  #[arg(long)]
  pub(super) approve_download: Vec<String>,
  /// Approve the complete resolved dependency and disk-space plan.
  #[arg(long)]
  pub(super) approve_plan: Option<String>,
}
