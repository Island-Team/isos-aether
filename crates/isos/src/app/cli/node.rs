//! Node diagnostics always cross the selected IsOS HTTP server.
use super::*;
use anyhow::{Context, Result, ensure};
use crate::app::{config::Paths, foreground, server};
use crate::runtime::manager::manager_call;
use serde_json::{Value, json};
use std::{
  io::{Read, Write},
  sync::atomic::Ordering,
  time::{Duration, Instant},
};

#[derive(Subcommand)]
pub(crate) enum NodeCommand {
  /// List nodes in the selected graph and owner availability.
  List {
    #[arg(long, value_parser = ["isos", "ei", "eos"])]
    owner: Option<String>,
    #[arg(long)]
    json: bool,
  },
  /// Inspect a node's ports, settings, connections and owner state.
  Info {
    node: String,
    #[arg(long)]
    json: bool,
  },
  /// Read passive latest-output snapshots as JSON Lines.
  Echo(EchoArgs),
  /// Deliver one typed payload to an explicitly admitted debug input.
  Pub(PubArgs),
}

#[derive(Args)]
pub(crate) struct EchoArgs {
  pub(crate) node: String,
  pub(crate) port: String,
  #[arg(long, conflicts_with = "count")]
  once: bool,
  #[arg(long, value_parser = clap::value_parser!(u64).range(1..))]
  count: Option<u64>,
  /// Overall deadline in seconds, including waiting for the first sample.
  #[arg(long, default_value_t = 30, value_parser = clap::value_parser!(u64).range(1..=3600))]
  timeout: u64,
  /// Maximum polling rate (1–20 Hz).
  #[arg(long, default_value_t = 5, value_parser = clap::value_parser!(u64).range(1..=20))]
  rate: u64,
}

#[derive(Args)]
pub(crate) struct PubArgs {
  pub(crate) node: String,
  pub(crate) port: String,
  /// JSON file, or '-' for standard input. Exactly one message is sent.
  #[arg(long)]
  file: PathBuf,
}

pub(crate) fn run(paths: &Paths, deployment: &str, command: NodeCommand) -> Result<()> {
  let origin = server::local_origin()?;
  let identity = manager_call(paths, deployment, "manager_identity")?;
  ensure!(
    identity["api_origin"] == origin,
    "local API differs from selected manager"
  );
  let client = reqwest::blocking::Client::builder()
    .timeout(Duration::from_secs(12))
    .build()?;
  let call = |body: &Value| -> Result<Value> {
    let response = client
      .post(format!("{origin}/api/isos/v1/nodes/debug"))
      .json(body)
      .send()?;
    let status = response.status();
    let mut bytes = Vec::new();
    let bound = if matches!(body["op"].as_str(), Some("list" | "info")) {
      4 * 1024 * 1024
    } else {
      262144
    };
    response.take(bound + 1).read_to_end(&mut bytes)?;
    ensure!(
      bytes.len() as u64 <= bound,
      "node debug reply exceeds its byte bound"
    );
    let reply: Value = serde_json::from_slice(&bytes)?;
    ensure!(
      status.is_success(),
      "node debug API returned HTTP {status}: {reply}"
    );
    ensure!(
      reply["ok"] == true && reply["data"].is_object(),
      "invalid node debug API envelope"
    );
    Ok(reply["data"].clone())
  };
  match command {
    NodeCommand::List {
      owner,
      json: as_json,
    } => {
      let reply = call(&json!({"schema_version":1,"op":"list","owner":owner}))?;
      if as_json {
        println!("{}", serde_json::to_string_pretty(&reply)?);
      } else {
        for node in reply["nodes"].as_array().context("invalid node list")? {
          println!(
            "{}\t{}\t{}",
            node["node"].as_str().unwrap_or_default(),
            node["node_type"].as_str().unwrap_or_default(),
            node["owner_state"].as_str().unwrap_or("unavailable")
          );
        }
      }
    }
    NodeCommand::Info { node, json: _ } => {
      println!(
        "{}",
        serde_json::to_string_pretty(&call(&json!({"schema_version":1,"op":"info","node":node}))?)?
      );
    }
    NodeCommand::Pub(args) => {
      let mut bytes = Vec::new();
      if args.file.as_os_str() == "-" {
        std::io::stdin().take(65537).read_to_end(&mut bytes)?;
      } else {
        std::fs::File::open(args.file)?
          .take(65537)
          .read_to_end(&mut bytes)?;
      }
      ensure!(bytes.len() <= 65536, "debug payload exceeds 64 KiB");
      let payload: Value = serde_json::from_slice(&bytes)?;
      let status = manager_call(paths, deployment, "deployment_status")?;
      let run = status["run_id"].as_str().context("no active run")?;
      let revision = status["active_revision"]
        .as_str()
        .context("no active revision")?;
      let reply = call(
        &json!({"schema_version":1,"op":"pub","node":args.node,"port":args.port,"run_id":run,"active_revision":revision,"payload":payload}),
      )?;
      println!("{}", serde_json::to_string_pretty(&reply)?);
    }
    NodeCommand::Echo(args) => {
      foreground::catch_interrupts()?;
      let status = manager_call(paths, deployment, "deployment_status")?;
      let run = status["run_id"].as_str().context("no active run")?;
      let revision = status["active_revision"]
        .as_str()
        .context("no active revision")?;
      let deadline = Instant::now() + Duration::from_secs(args.timeout);
      let limit = if args.once { Some(1) } else { args.count };
      let mut emitted = 0;
      let mut previous = Value::Null;
      let mut cursor = 0;
      while Instant::now() < deadline && !foreground::INTERRUPTED.load(Ordering::SeqCst) {
        let reply = call(
          &json!({"schema_version":1,"op":"echo","node":args.node,"port":args.port,"run_id":run,"active_revision":revision,"after_sequence":cursor}),
        )?;
        let sample = &reply["sample"];
        if !sample.is_null() && *sample != previous {
          cursor = sample["sequence"].as_u64().unwrap_or(0);
          previous = sample.clone();
          let stdout = std::io::stdout();
          let mut out = stdout.lock();
          if let Err(error) = writeln!(out, "{}", serde_json::to_string(&reply)?) {
            if error.kind() == std::io::ErrorKind::BrokenPipe {
              return Ok(());
            }
            return Err(error.into());
          }
          out.flush()?;
          emitted += 1;
          if limit.is_some_and(|limit| emitted >= limit) {
            return Ok(());
          }
        }
        std::thread::sleep(Duration::from_millis(1000 / args.rate));
      }
      if limit.is_some_and(|limit| emitted < limit)
        && !foreground::INTERRUPTED.load(Ordering::SeqCst)
      {
        anyhow::bail!(
          "echo timed out after {} seconds ({emitted} samples)",
          args.timeout
        );
      }
    }
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn echo_aliases_and_finite_read_options_are_checked() {
    assert!(matches!(
      Cli::try_parse_from([
        "isos",
        "echo",
        "ei/bridge/input/debug",
        "activation",
        "--once"
      ])
      .unwrap()
      .command,
      Some(CommandLine::Echo(_))
    ));
    assert!(
      Cli::try_parse_from([
        "isos",
        "node",
        "echo",
        "ei/bridge/input/debug",
        "activation",
        "--count",
        "2"
      ])
      .is_ok()
    );
    for args in [
      vec![
        "isos",
        "echo",
        "ei/bridge/input/debug",
        "activation",
        "--once",
        "--count",
        "2",
      ],
      vec![
        "isos",
        "echo",
        "ei/bridge/input/debug",
        "activation",
        "--rate",
        "0",
      ],
      vec![
        "isos",
        "echo",
        "ei/bridge/input/debug",
        "activation",
        "--timeout",
        "0",
      ],
      vec!["isos", "pub", "ei/bridge/input/debug", "activation"],
    ] {
      assert!(Cli::try_parse_from(args).is_err());
    }
  }
}
