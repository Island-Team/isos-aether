//! cargo run -p isos-node-sdk --example isos_single_file -- [inspect|export DIR|worker]
use std::{path::Path, time::Duration};
use isos_node_sdk::{CompiledNode, Node, Payload, Registry, Result, Router, Runtime, Setup, export};
use serde_json::{json, Value};

isos_node_sdk::settings! {struct Config { scale:u32 }}
isos_node_sdk::payload! {struct Sample("example.sample@v0.2",128) { value:f64 }}
struct Scale {
  config: Config,
  runtime: Runtime,
}
impl Node for Scale {
  type Settings = Config;
  fn metadata() -> Value {
    json!({"id":"isos.ui.example.scale@v0.2","core":"isos","layer":"ui","group":"example","implementation":{"kind":"external","interface":"isos.ui.external.v1","version":"1","lifecycle_adapter":"unix-socket-v1"},"interaction_roles":["publisher","subscriber","service","action"],"description":"Scale a bounded numeric control sample"})
  }
  fn declare(setup: &mut Setup) -> Result<()> {
    setup.input::<Sample>("sample")?;
    setup.output::<Sample>("scaled")?;
    setup.endpoint(
      "scale",
      isos_node_sdk::EndpointRole::Service,
      "sample",
      "scaled",
    )?;
    setup.endpoint(
      "scale_later",
      isos_node_sdk::EndpointRole::Action,
      "sample",
      "scaled",
    )
  }
  fn endpoint(&mut self, name: &str, value: Value) -> Result<isos_node_sdk::EndpointTask> {
    let sample: Sample = serde_json::from_value(value)?;
    let scaled = Sample {
      value: sample.value * f64::from(self.config.scale),
    };
    let delayed = name == "scale_later";
    Ok(Box::new(move |ctx| {
      if delayed {
        let until = std::time::Instant::now() + Duration::from_secs(1);
        while std::time::Instant::now() < until {
          if ctx.cancelled() {
            return Err(ctx.confirm_cancelled());
          }
          std::thread::sleep(Duration::from_millis(10));
        }
      }
      Ok(serde_json::to_value(scaled)?)
    }))
  }
  fn create(config: Config, runtime: Runtime) -> Result<Self> {
    Ok(Self { config, runtime })
  }
  fn input(&mut self, _port: &str, value: Value) -> Result<()> {
    let sample: Sample = serde_json::from_value(value)?;
    self.runtime.output("scaled")?.publish(
      &Sample {
        value: sample.value * self.config.scale as f64,
      },
      Duration::from_secs(1),
    )
  }
}
pub fn compiled() -> Result<CompiledNode> {
  isos_node_sdk::compile::<Scale>()
}
fn main() -> Result<()> {
  let definition = compiled()?;
  let mut registry = Registry::new();
  registry.insert(definition.clone())?;
  let args: Vec<_> = std::env::args().collect();
  const USAGE: &str = "usage: isos_single_file [inspect | export DIR | worker | local]";
  match args.get(1).map(String::as_str) {
    Some("inspect") if args.len() == 2 => {
      println!("{}", serde_json::to_string_pretty(&registry.inventory())?);
      return Ok(());
    }
    Some("export") if args.len() == 3 => {
      return export(&registry, Path::new(&args[2]));
    }
    Some("worker") if args.len() == 2 => {
      return isos_node_sdk::Worker::new(&definition, isos_node_sdk::WorkerConfig::from_env()?)?
        .serve();
    }
    Some("--help" | "-h") if args.len() == 2 => {
      println!("{USAGE}");
      return Ok(());
    }
    Some("local") if args.len() == 2 => {}
    Some(_) => return Err(isos_node_sdk::SdkError(USAGE.into())),
    None => {
      return isos_node_sdk::Worker::new(&definition, isos_node_sdk::WorkerConfig::from_env()?)?
        .serve()
    }
  }
  let router = Router::new(1);
  let runtime = Runtime::new(&definition, router.clone(), "scale")?;
  let received = router.inbox("consumer", Sample::datatype(), 4, 512)?;
  router.connect(&runtime.output("scaled")?, &received)?;
  let mut host = definition.instantiate(json!({"scale":2}), runtime)?;
  host.start()?;
  host.input("sample", json!({"value":3.0}))?;
  println!(
    "{}",
    received
      .receive(Duration::from_secs(1))?
      .expect("scaled output")
  );
  host.stop()?;
  router.stop();
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;
  use isos_node_sdk::EndpointRole::{Service, Action};
  fn host() -> isos_node_sdk::Host {
    let definition = compiled().unwrap();
    let runtime = Runtime::new(&definition, Router::new(1), "test").unwrap();
    let mut host = definition.instantiate(json!({"scale":3}), runtime).unwrap();
    host.start().unwrap();
    host
  }
  #[test]
  fn endpoint_identity_results_and_stop() {
    let mut host = host();
    let fixture: Value =
      serde_json::from_str(include_str!("../../../tests/fixtures/node-endpoints.json")).unwrap();
    for case in fixture["service_cases"].as_array().unwrap() {
      let receipt = host.begin_endpoint(
        "scale",
        Service,
        case["id"].as_str().unwrap(),
        case["value"].clone(),
        2000,
      );
      if case["reject"] == true {
        assert!(receipt.is_err());
      } else {
        let result = receipt.unwrap().wait();
        assert_eq!(result["status"], case["expected"]["status"]);
        assert_eq!(result["id"], case["expected"]["id"]);
        assert_eq!(
          result["result"]["value"].as_f64(),
          case["expected"]["result"]["value"].as_f64()
        );
      }
    }
    let input = json!({"value":2.0});
    let goal = host
      .begin_endpoint("scale_later", Action, "slow", input.clone(), 5000)
      .unwrap();
    let call = host
      .begin_endpoint("scale", Service, "fast", input.clone(), 2000)
      .unwrap();
    assert_eq!(
      call.wait(),
      json!({"id":"fast","status":"succeeded","result":{"value":6.0}})
    );
    assert_eq!(goal.status()["status"], "running");
    assert_eq!(
      host
        .begin_endpoint("scale", Service, "fast", input.clone(), 2000)
        .unwrap()
        .wait(),
      call.wait()
    );
    assert!(host
      .begin_endpoint("scale", Service, "fast", json!({"value":4.0}), 2000)
      .is_err());
    assert!(host
      .begin_endpoint("scale", Action, "wrong", input.clone(), 2000)
      .is_err());
    assert!(host
      .begin_endpoint("scale", Service, "malformed", json!({"value":"2"}), 2000)
      .is_err());
    assert!(host.action_state("scale", "slow", true).is_err());
    assert_eq!(
      host.action_state("scale_later", "slow", true).unwrap()["status"],
      "cancel_requested"
    );
    assert_eq!(goal.wait()["status"], "cancelled");
    let second = host
      .begin_endpoint("scale_later", Action, "stop", input, 5000)
      .unwrap();
    host.stop().unwrap();
    assert_eq!(second.wait()["status"], "cancelled");
    assert!(host.action_state("scale_later", "stop", false).is_err());
  }
}
