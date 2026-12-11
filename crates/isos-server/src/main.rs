mod app;
mod domain;
mod interfaces;
mod runtime;

use clap::Parser;

fn main() {
  let cli = app::cli::Cli::parse();
  if let Some(name) = &cli.profile
    && let Err(error) = domain::profiles::select(name)
  {
    eprintln!("isos: {error:#}");
    std::process::exit(1);
  }
  // Clap exits while rendering help/version/completions. Keep those read-only
  // commands from creating a portable home just to record an invocation.
  let informational = matches!(
    cli.command,
    Some(app::cli::CommandLine::Profile { .. } | app::cli::CommandLine::Status { .. })
  ) || std::env::args_os().skip(1).any(|arg| {
    let arg = arg.to_string_lossy();
    matches!(
      arg.as_ref(),
      "--help" | "-h" | "--version" | "-V" | "-v" | "--generate-completion"
    ) || arg.starts_with("--generate-completion=")
  });
  let early = matches!(
    cli.command,
    Some(
      app::cli::CommandLine::Stop { .. }
        | app::cli::CommandLine::Config {
          command: app::cli::ConfigCommand::Migrate
        }
        | app::cli::CommandLine::Install { .. }
        | app::cli::CommandLine::Update
        | app::cli::CommandLine::Upgrade { .. }
        | app::cli::CommandLine::Profile { .. }
        | app::cli::CommandLine::Packages {
          command: app::cli::PackageCommand::New { .. }
            | app::cli::PackageCommand::Build { .. }
            | app::cli::PackageCommand::PrepareCheckerRuntime { .. }
            | app::cli::PackageCommand::Bindings { .. },
        }
    )
  );
  let deployment = cli.deployment.clone();
  let configured = informational || early || app::config::load_runtime_config().is_ok();
  let mut command_logs = (!informational && configured && !early)
    .then(|| app::config::Paths::discover().ok())
    .flatten()
    .and_then(
      |paths| match runtime::logs::LogStore::new(&paths, &deployment) {
        Ok(logs) => Some(logs),
        Err(error) => {
          eprintln!("isos log sink unavailable: {error:#}");
          None
        }
      },
    );
  if let Some(logs) = &command_logs
    && let Err(error) =
      logs.append_event("isos", "debug", "command_starting", "IsOS command starting")
  {
    eprintln!("isos event sink failed: {error:#}");
  }
  let result = app::entry::run(cli);
  // A foreground manager may have selected a new archived directory.
  if command_logs.is_some() {
    command_logs = app::config::Paths::discover()
      .ok()
      .and_then(|paths| runtime::logs::LogStore::new(&paths, &deployment).ok());
  }
  if let Err(error) = result {
    if let Some(logs) = &command_logs {
      if let Err(log_error) =
        logs.append_diagnostic("error", "command_failed", &format!("{error:#}"))
      {
        eprintln!("isos log sink failed: {log_error:#}");
      }
      // Only copy known, bounded validation reasons into persistent logs. Other
      // errors may contain private paths, URLs, or credentials in their chain.
      let detail = error.to_string();
      let reason = detail
        .contains("invalid_graph: graph requires the isos core")
        .then_some("graph requires the isos core");
      let command = std::env::args().nth(1).unwrap_or_else(|| "unknown".into());
      if let Err(log_error) = logs.append_event_context(
        "isos",
        "error",
        "command_failed",
        "IsOS command failed",
        runtime::logs::LogContext {
          run_id: None,
          correlation_id: None,
          node_path: None,
          fields: serde_json::json!({
            "command": if command.len() <= 48 && command.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') { command.as_str() } else { "unknown" },
            "error_code": if reason.is_some() { "invalid_graph" } else { "command_error" },
            "reason": reason.unwrap_or("see command stderr for details"),
          }),
        },
      ) { eprintln!("isos event sink failed: {log_error:#}"); }
    }
    eprintln!("isos: {error:#}");
    std::process::exit(1);
  }
  if let Some(logs) = &command_logs
    && let Err(error) = logs.append_event(
      "isos",
      "debug",
      "command_completed",
      "IsOS command completed",
    )
  {
    eprintln!("isos event sink failed: {error:#}");
  }
}
