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
  /// Call a typed service once and wait for its correlated reply.
  Call(CallArgs),
  /// Submit, inspect or cancel a scoped action goal.
  Action {
    #[command(subcommand)]
    command: ActionCommand,
  },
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

#[derive(Args)]
pub(crate) struct EndpointArgs {
  node: String,
  endpoint: String,
  /// Caller-supplied request or goal identity.
  #[arg(long)]
  id: String,
  /// Pin this request to the run returned by an earlier submission.
  #[arg(long, requires = "revision")]
  run_id: Option<String>,
  /// Pin the exact active graph revision together with --run-id.
  #[arg(long, requires = "run_id")]
  revision: Option<String>,
}

#[derive(Args)]
pub(crate) struct SubmitArgs {
  #[command(flatten)]
  endpoint: EndpointArgs,
  /// JSON file or '-' for standard input.
  #[arg(long)]
  file: PathBuf,
}

#[derive(Args)]
pub(crate) struct CallArgs {
  #[command(flatten)]
  submit: SubmitArgs,
  /// Maximum owner execution time in milliseconds.
  #[arg(long, default_value_t = 1000, value_parser = clap::value_parser!(u64).range(1..=60000))]
  deadline_ms: u64,
}

#[derive(Subcommand)]
pub(crate) enum ActionCommand {
  Send(SubmitArgs),
  Status(EndpointArgs),
  Cancel(EndpointArgs),
}

fn read_payload(file: PathBuf) -> Result<Value> {
  let mut bytes = Vec::new();
  if file.as_os_str() == "-" {
    std::io::stdin().take(65537).read_to_end(&mut bytes)?;
  } else {
    std::fs::File::open(file)?
      .take(65537)
      .read_to_end(&mut bytes)?;
  }
  ensure!(bytes.len() <= 65536, "debug payload exceeds 64 KiB");
  Ok(serde_json::from_slice(&bytes)?)
}

fn node_info(reply: &Value) -> Result<String> {
  use std::fmt::Write;
  let definition = &reply["definition"];
  let mut output = String::new();
  writeln!(
    output,
    "Node type   {}",
    reply["node"].as_str().context("missing node identity")?
  )?;
  writeln!(
    output,
    "Definition  {}",
    definition["id"]
      .as_str()
      .context("missing node definition")?
  )?;
  writeln!(
    output,
    "Owner       {} ({})",
    reply["owner"].as_str().unwrap_or("-"),
    reply["owner_state"].as_str().unwrap_or("unavailable")
  )?;
  writeln!(
    output,
    "Revision    {}",
    reply["revision"].as_str().unwrap_or("-")
  )?;
  writeln!(
    output,
    "Run         {}",
    reply["run_id"].as_str().unwrap_or("-")
  )?;
  for (direction, label) in [("inputs", "in"), ("outputs", "out")] {
    for port in definition[direction].as_array().into_iter().flatten() {
      let role = port["port_types"].as_array().map_or_else(
        || port["port_type"].as_str().unwrap_or("-").to_owned(),
        |types| {
          types
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join("/")
        },
      );
      writeln!(
        output,
        "{label: <4} {role: <14} {: <22} {}",
        port["name"].as_str().unwrap_or("-"),
        port["data_type"].as_str().unwrap_or("-")
      )?;
    }
  }
  if let Some(settings) = reply["instance"].get("settings") {
    writeln!(output, "Settings    {settings}")?;
  }
  for edge in reply["connections"].as_array().into_iter().flatten() {
    writeln!(
      output,
      "{}.{} -> {}.{}",
      edge["source"].as_str().unwrap_or("-"),
      edge["output"].as_str().unwrap_or("-"),
      edge["target"].as_str().unwrap_or("-"),
      edge["input"].as_str().unwrap_or("-")
    )?;
  }
  Ok(output)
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
      .timeout(Duration::from_millis(
        body["deadline_ms"].as_u64().unwrap_or(0) + 12000,
      ))
      .send()
      .context("debug exchange failed; a submitted operation may have executed")?;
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
  let fenced = |mut body: Value| -> Result<Value> {
    body["schema_version"] = json!(1);
    if body["run_id"].is_string() && body["active_revision"].is_string() {
      return Ok(body);
    }
    let status = manager_call(paths, deployment, "deployment_status")?;
    body["run_id"] = json!(status["run_id"].as_str().context("no active run")?);
    body["active_revision"] = json!(
      status["active_revision"]
        .as_str()
        .context("no active revision")?
    );
    Ok(body)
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
        println!("Node type\tDefinition\tOwner state");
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
    NodeCommand::Info {
      node,
      json: as_json,
    } => {
      let reply = call(&json!({"schema_version":1,"op":"info","node":node}))?;
      if as_json {
        println!("{}", serde_json::to_string_pretty(&reply)?);
      } else {
        print!("{}", node_info(&reply)?);
      }
    }
    NodeCommand::Pub(args) => {
      let body = fenced(
        json!({"op":"pub","node":args.node,"port":args.port,"payload":read_payload(args.file)?}),
      )?;
      println!("{}", serde_json::to_string_pretty(&call(&body)?)?);
    }
    NodeCommand::Call(_) | NodeCommand::Action { .. } => {
      let (op, args, file, deadline) = match command {
        NodeCommand::Call(call) => (
          "call",
          call.submit.endpoint,
          Some(call.submit.file),
          Some(call.deadline_ms),
        ),
        NodeCommand::Action {
          command: ActionCommand::Send(args),
        } => ("action_send", args.endpoint, Some(args.file), None),
        NodeCommand::Action {
          command: ActionCommand::Status(args),
        } => ("action_status", args, None, None),
        NodeCommand::Action {
          command: ActionCommand::Cancel(args),
        } => ("action_cancel", args, None, None),
        _ => unreachable!(),
      };
      let body = fenced(
        json!({"op":op,"node":args.node,"port":args.endpoint,"id":args.id,"run_id":args.run_id,"active_revision":args.revision,
        "payload":file.map(read_payload).transpose()?,"deadline_ms":deadline}),
      )?;
      println!("{}", serde_json::to_string_pretty(&call(&body)?)?);
    }
    NodeCommand::Echo(args) => {
      foreground::catch_interrupts()?;
      let mut request = fenced(json!({"op":"echo","node":args.node,"port":args.port}))?;
      let deadline = Instant::now() + Duration::from_secs(args.timeout);
      let limit = if args.once { Some(1) } else { args.count };
      let mut emitted = 0;
      let mut previous = Value::Null;
      let mut cursor = 0;
      while Instant::now() < deadline && !foreground::INTERRUPTED.load(Ordering::SeqCst) {
        request["after_sequence"] = json!(cursor);
        let reply = call(&request)?;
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
  fn human_info_separates_the_node_definition_and_port_types() {
    let reply = json!({"node":"ei/bridge/input/probe","definition":{
      "id":"ei.bridge.input.endpoint_probe@v0.2",
      "inputs":[{"name":"query","port_type":"sub","data_type":"sample@v1"}],
      "outputs":[{"name":"reply","port_type":"action","port_types":["action","service"],"data_type":"result@v1"}]
    }});
    let info = node_info(&reply).unwrap();
    assert!(info.contains("Node type   ei/bridge/input/probe"));
    assert!(info.contains("Definition  ei.bridge.input.endpoint_probe@v0.2"));
    assert!(info.contains("sub") && info.contains("action/service"));
    assert!(info.contains("sample@v1") && info.contains("result@v1"));
  }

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
