use crate::{
  app::auth,
  domain::packages,
  app::cli::{
    AuthCommand, Cli, CommandLine, ProfileCommand, DemoCommand, DeploymentCommand, config_command,
    library, package, print_init_summary, services_command,
  },
  app::config,
  runtime::owners::core_setup,
  app::foreground::{
    catch_interrupts, ensure_server, ensure_setup, open_browser, open_tui, print_run_startup,
    serve_foreground, wait_for_interrupt,
  },
  app::server as http,
  runtime::logs as log_store,
  runtime::manager::{bind_daemon, daemon, manager_call},
  runtime::logs::manager_log,
  app::physical_stop,
  domain::graph::starter,
};
use anyhow::{Context, Result};
use clap::CommandFactory;
use clap_complete::generate;
use serde_json::{Value, json};
use std::{io::IsTerminal, os::unix::net::UnixStream, time::Instant};

pub(crate) fn run(cli: Cli) -> Result<()> {
  if let Some(shell) = cli.generate_completion {
    generate(shell, &mut Cli::command(), "isos", &mut std::io::stdout());
    return Ok(());
  }
  match cli.command.as_ref() {
    Some(CommandLine::Profile { command }) => {
      let result = match command {
        ProfileCommand::Create {
          name,
          path,
          store,
          graph,
        } => serde_json::to_value(crate::domain::profiles::create(
          name,
          path.as_deref(),
          store.as_deref(),
          graph.as_deref(),
        )?)?,
        ProfileCommand::List => serde_json::to_value(crate::domain::profiles::list()?)?,
        ProfileCommand::Show { name } => {
          serde_json::to_value(crate::domain::profiles::show(name)?)?
        }
      };
      println!("{}", serde_json::to_string_pretty(&result)?);
      return Ok(());
    }
    Some(CommandLine::Packages { command }) if package::run_early(command)? => return Ok(()),
    Some(CommandLine::Proto {
      command:
        crate::app::cli::ProtoCommand::Generate {
          source,
          output,
          exports,
          write_lock,
          check,
        },
    }) => {
      return package::generate_proto(source, output.as_deref(), exports, *write_lock, *check);
    }
    Some(CommandLine::Type { command }) => return command.run(),
    Some(CommandLine::Install { source }) => return crate::app::cli::install(source),
    Some(CommandLine::BuildOfficialBindings { output }) => {
      return package::generate_official(output);
    }
    Some(CommandLine::Update) => return crate::app::cli::update(),
    Some(CommandLine::Upgrade { version }) => return crate::app::cli::upgrade(version.as_deref()),
    Some(CommandLine::Stop { code_stdin }) => {
      return crate::app::emergency_stop::run(&cli.deployment, *code_stdin);
    }
    _ => {}
  }
  config::load_runtime_config()?;
  let paths = config::Paths::discover()?;
  // Existing deployments must migrate before any CLI reads or writes their graph pool.
  paths.prepare_legacy_graph_pool()?;
  let name = cli.deployment;
  let command = match cli.command {
    Some(command) => command,
    None if crate::app::isosui::ui_settings()?.default_interface == "tui" => CommandLine::Tui,
    None => CommandLine::Web,
  };
  match command {
    CommandLine::Build => crate::app::cli::build::run(&paths)?,
    CommandLine::Graph { command } => crate::app::cli::graph::run(&paths, &name, command)?,
    CommandLine::Apply {
      name: graph,
      file,
      revision,
    } => crate::app::cli::graph::apply(
      &paths,
      &name,
      &graph,
      file.as_deref().zip(revision.as_deref()),
    )?,
    CommandLine::Launch => crate::app::foreground::start_detached(&paths, &name)?,
    CommandLine::Node { command } => crate::app::cli::node::run(&paths, &name, command)?,
    CommandLine::Echo(args) => crate::app::cli::node::run(
      &paths,
      &name,
      crate::app::cli::node::NodeCommand::Echo(args),
    )?,
    CommandLine::Pub(args) => {
      crate::app::cli::node::run(&paths, &name, crate::app::cli::node::NodeCommand::Pub(args))?
    }
    CommandLine::Web => {
      ensure_setup(&paths, &name)?;
      ensure_server(&paths, &name)?;
      println!("{}", open_browser()?);
    }
    CommandLine::Tui => {
      ensure_setup(&paths, &name)?;
      ensure_server(&paths, &name)?;
      open_tui()?;
    }
    CommandLine::Profile { .. }
    | CommandLine::Install { .. }
    | CommandLine::BuildOfficialBindings { .. }
    | CommandLine::Type { .. }
    | CommandLine::Proto { .. }
    | CommandLine::Update
    | CommandLine::Upgrade { .. } => {
      unreachable!()
    }
    CommandLine::Init { mode } => {
      paths.prepare()?;
      if let Some(mode) = mode {
        paths.set_mode(&mode)?;
      } else if !paths.config.join("isos.toml").exists() {
        paths.set_mode("product")?;
      }
      let graph_path = starter::init(&paths, &name)?;
      let refreshed = core_setup::refresh_after_init(&paths, &name)?;
      println!("editable graph: {}", graph_path.display());
      if let Some(revision) = refreshed {
        println!(
          "refreshed core launch inputs for graph {revision}; Run or Restart to use the configured build"
        );
        if let Err(error) = crate::app::cli::clear_saved_setup_error(&paths, &name) {
          eprintln!("core inputs refreshed, but could not clear prior setup error: {error}");
        }
        println!("Run `isos doctor` to confirm readiness.");
      } else {
        if packages::list(&paths)?.is_empty() {
          println!(
            "No package release is installed; install or link an exact release before selecting package-contributed nodes."
          );
        }
        print_init_summary(paths.mode()?);
      }
    }
    CommandLine::Open => {
      crate::app::foreground::ensure_server(&paths, &name)?;
      crate::app::foreground::open_browser()?;
    }
    CommandLine::Run { no_ui } => {
      let setup_started = Instant::now();
      ensure_setup(&paths, &name)?;
      crate::runtime::manager::emit_phase_timing(
        "start",
        "cli_setup_complete",
        setup_started.elapsed().as_millis() as u64,
        setup_started.elapsed().as_millis() as u64,
      );
      if UnixStream::connect(paths.socket()).is_err() {
        return serve_foreground(paths, name, false, !no_ui, true, no_ui);
      }
      anyhow::ensure!(
        !no_ui,
        "IsOS manager is already running; stop it before `isos run --no-ui`"
      );
      catch_interrupts()?;
      let started = manager_call(&paths, &name, "deployment_start")?;
      print_run_startup(&paths, &name, &started, !no_ui)?;
      wait_for_interrupt(
        &paths,
        &name,
        started["run_id"]
          .as_str()
          .context("start result lacks run ID")?,
      )?;
    }
    CommandLine::Serve { ui_live, no_ui } => {
      serve_foreground(paths, name, ui_live, false, false, no_ui)?;
    }
    CommandLine::Auth { command } => match command {
      AuthCommand::Login => auth::login(&paths)?,
      AuthCommand::Logout => auth::logout(&paths)?,
      AuthCommand::Whoami => auth::status(&paths)?,
    },
    CommandLine::Start => {
      catch_interrupts()?;
      let started = manager_call(&paths, &name, "deployment_start")?;
      print_run_startup(&paths, &name, &started, true)?;
      wait_for_interrupt(
        &paths,
        &name,
        started["run_id"]
          .as_str()
          .context("start result lacks run ID")?,
      )?;
    }
    CommandLine::Stop { .. } => unreachable!(),
    CommandLine::PhysicalStop { command } => {
      physical_stop::run(&paths, &name, command)?;
    }
    CommandLine::Deployment { command } => match command {
      DeploymentCommand::Start => crate::app::foreground::start_detached(&paths, &name)?,
      DeploymentCommand::Stop => {
        let result = manager_call(&paths, &name, "deployment_stop")?;
        println!("{}", serde_json::to_string_pretty(&result)?);
        if result["terminal"]["outcome"] == "unknown" {
          anyhow::bail!("dependent stop unconfirmed");
        }
      }
      DeploymentCommand::Status => println!(
        "{}",
        serde_json::to_string_pretty(&manager_call(&paths, &name, "deployment_status")?)?
      ),
    },
    CommandLine::Restart => {
      catch_interrupts()?;
      let started = manager_call(&paths, &name, "deployment_restart")?;
      print_run_startup(&paths, &name, &started, true)?;
      wait_for_interrupt(
        &paths,
        &name,
        started["run_id"]
          .as_str()
          .context("start result lacks run ID")?,
      )?;
    }
    CommandLine::Status { json } => crate::app::status::show(&paths, &name, json)?,
    CommandLine::Demo { command } => {
      let origin = http::local_origin()?;
      let identity = manager_call(&paths, &name, "manager_identity")?;
      anyhow::ensure!(
        identity["api_origin"] == origin,
        "selected local API does not match this IsOS manager"
      );
      let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()?;
      let activate = matches!(&command, DemoCommand::Activate { .. });
      let (route, body) = match command {
        DemoCommand::Monitor => ("nodes/monitor", None),
        DemoCommand::Activate { event_id } | DemoCommand::Result { event_id } => {
          let status = manager_call(&paths, &name, "deployment_status")?;
          let run_id = status["run_id"].as_str().context("no active demo run")?;
          let revision = status["active_revision"]
            .as_str()
            .context("active demo revision unavailable")?;
          if activate {
            (
              "nodes/events",
              Some(
                json!({"schema_version":"0.2.0","source_node":"isos/ui/button/trigger","output":"activation","data_type":"button_activation@v0.2","run_id":run_id,"active_revision":revision,"payload":{"event_id":event_id,"kind":"activate"}}),
              ),
            )
          } else {
            (
              "nodes/events/result",
              Some(
                json!({"schema_version":"0.2.0","source_node":"isos/ui/button/trigger","run_id":run_id,"active_revision":revision,"event_id":event_id}),
              ),
            )
          }
        }
      };
      let url = format!("{origin}/api/isos/v1/{route}");
      let request = if let Some(body) = body {
        client.post(url).json(&body)
      } else {
        client.get(url)
      };
      let response = request.send()?;
      let status = response.status();
      let body: serde_json::Value = response.json()?;
      println!("{}", serde_json::to_string_pretty(&body)?);
      anyhow::ensure!(status.is_success(), "demo API returned HTTP {status}");
    }
    CommandLine::Logs {
      source,
      lines,
      level,
      current,
      format,
      follow,
    } => {
      let store = log_store::LogStore::new(&paths, &name)?;
      if current {
        anyhow::ensure!(!follow, "--follow cannot be combined with --current");
        let status = manager_call(&paths, &name, "deployment_status").ok();
        let active_revision = status
          .as_ref()
          .and_then(|status| status["active_revision"].as_str().map(str::to_owned));
        let run_id = status.as_ref().and_then(|status| status["run_id"].as_str());
        let page = store
          .read_local_current(
            &paths,
            run_id,
            log_store::CurrentQuery {
              source: &source,
              level: &level,
              node_path: None,
              correlation_id: None,
              cursor: None,
              limit: lines as usize,
              active_revision: active_revision.as_deref(),
            },
          )
          .map_err(|error| anyhow::anyhow!("{}: {}", error.code, error.message))?;
        let events = page["anchor"]["event"]
          .as_object()
          .map(|event| Value::Object(event.clone()))
          .into_iter()
          .chain(page["lines"].as_array().into_iter().flatten().cloned())
          .collect::<Vec<_>>();
        if format == "json" {
          println!("{}", serde_json::to_string_pretty(&events)?);
        } else {
          let color = std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none();
          for event in events {
            if format == "log"
              && matches!(
                event["fields"]["log_kind"].as_str(),
                Some("flow" | "detail")
              )
            {
              continue;
            }
            if format == "log" {
              println!("{}", log_store::terminal_line(&event, color)?);
            } else {
              println!("{}", serde_json::to_string(&event)?);
            }
          }
        }
        for diagnostic in page["diagnostics"].as_array().into_iter().flatten() {
          eprintln!("{}", serde_json::to_string(diagnostic)?);
        }
        if format == "log"
          && status
            .as_ref()
            .is_some_and(|reply| reply["state"] == "running")
        {
          eprintln!(
            "To stop this deployment: {}",
            crate::app::cli::invocation(&name, &["deployment", "stop"])?
          );
        }
        return Ok(());
      }
      if format == "log" {
        let mut previous = Vec::new();
        loop {
          let color = std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none();
          let current = store
            .tail_filtered(&source, lines as usize, Some(&level))?
            .iter()
            .filter(|event| {
              !matches!(
                event["fields"]["log_kind"].as_str(),
                Some("flow" | "detail")
              )
            })
            .map(|event| log_store::terminal_line(event, color))
            .collect::<anyhow::Result<Vec<_>>>()?;
          let overlap = (0..=previous.len().min(current.len()))
            .rev()
            .find(|count| previous[previous.len() - *count..] == current[..*count])
            .unwrap_or(0);
          for line in current
            .iter()
            .skip(if previous.is_empty() { 0 } else { overlap })
          {
            println!("{line}");
          }
          if !follow {
            break;
          }
          previous = current;
          std::thread::sleep(std::time::Duration::from_millis(250));
        }
      } else {
        anyhow::ensure!(
          !(follow && format == "json"),
          "--follow cannot be combined with --format json"
        );
        let mut previous = Vec::new();
        loop {
          let events = store.tail_filtered(&source, lines as usize, Some(&level))?;
          if format == "json" {
            println!("{}", serde_json::to_string_pretty(&events)?);
          } else {
            let current = events
              .iter()
              .map(log_store::jsonl_line)
              .collect::<Result<Vec<_>>>()?;
            let overlap = (0..=previous.len().min(current.len()))
              .rev()
              .find(|count| previous[previous.len() - *count..] == current[..*count])
              .unwrap_or(0);
            for line in current.iter().skip(overlap) {
              println!("{line}");
            }
            previous = current;
          }
          if !follow {
            break;
          }
          std::thread::sleep(std::time::Duration::from_millis(250));
        }
      }
    }
    CommandLine::Doctor => crate::app::cli::doctor(&paths, &name)?,
    CommandLine::Config { command } => config_command(&paths, &name, command)?,
    CommandLine::Packages { command } => package::run(&paths, &name, command)?,
    CommandLine::Skills { command } => library(&paths, &name, "skills", command)?,
    CommandLine::Services { command } => services_command(&paths, &name, command)?,
    CommandLine::Backends { command } => library(&paths, &name, "backends", command)?,
    CommandLine::Daemon => {
      catch_interrupts()?;
      let _log_launch = log_store::launch_guard(&paths)?;
      let listener = bind_daemon(&paths)?;
      manager_log::install(log_store::LogStore::begin_launch(&paths, &name)?)?;
      daemon(
        &paths,
        &name,
        listener,
        crate::runtime::owners::owner_services::supervisor(&paths),
      )?;
    }
  }
  Ok(())
}
