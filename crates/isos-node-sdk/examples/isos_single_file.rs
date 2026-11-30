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
    json!({"id":"isos.ui.example.scale@v0.2","core":"isos","layer":"ui","group":"example","implementation":{"kind":"external","interface":"isos.ui.external.v1","version":"1","lifecycle_adapter":"unix-socket-v1"},"description":"Scale a bounded numeric control sample"})
  }
  fn declare(setup: &mut Setup) -> Result<()> {
    setup.input::<Sample>("sample")?;
    setup.output::<Sample>("scaled")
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
