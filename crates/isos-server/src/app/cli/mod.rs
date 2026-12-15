pub(super) mod build;
pub(crate) mod node;
pub(crate) mod graph;
mod commands;
pub(crate) mod package;
use package::{InstallArgs, PackageCommand};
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
  /// Create a named graph in the selected home.
  Graph {
    #[command(subcommand)]
    command: graph::GraphCommand,
  },
  /// Validate and apply a saved graph.
  Apply {
    name: String,
    /// Read this draft and publish it to the named graph on success.
    #[arg(long, requires = "revision")]
    file: Option<PathBuf>,
    /// Exact saved revision, or an empty string when creating a graph.
    #[arg(long, requires = "file")]
    revision: Option<String>,
  },
  /// Launch the applied deployment and return after owner readiness.
  Launch,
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
  /// Review saved graph packages, then build the node library.
  Build,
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
  /// Initialize or inspect a deployment graph.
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
    /// Use an explicit absolute package store, which may be shared. Defaults inside the profile home.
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
