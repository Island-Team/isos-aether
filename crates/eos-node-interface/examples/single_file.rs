//! cargo run -p eos-node-interface --example single_file -- [inspect|export DIR|export-native LIBRARY DIR]
use std::{path::Path, time::Duration};
use eos_node_interface::{
  CompiledNode, Node, NodeLogLevel, Payload, Registry, Result, Router, Runtime, Setup, export,
};
use serde_json::{json, Value};

eos_node_interface::settings! {struct Config { scale:u32 }}
eos_node_interface::payload! {struct Sample("example.sample@v0.2",128) { value:f64 }}
struct Scale {
  config: Config,
  runtime: Runtime,
}
impl Node for Scale {
  type Settings = Config;
  fn metadata() -> Value {
    json!({"id":"eos.software.example.scale@v0.2","core":"eos","layer":"software","group":"example","implementation":{"kind":"native_plugin","abi":"isos_node_v1","library":"lib/libsingle_file_native.so"},"description":"Scale a bounded numeric control sample"})
  }
  fn declare(setup: &mut Setup) -> Result<()> {
    setup.bridge_input::<Sample>("sample")?;
    setup.input::<Sample>("reading")?;
    setup.output::<Sample>("scaled")
  }
  fn create(config: Config, runtime: Runtime) -> Result<Self> {
    Ok(Self { config, runtime })
  }
  fn start(&mut self) -> Result<()> {
    self.runtime.log(
      NodeLogLevel::Info,
      "Scale is ready to accept numeric samples",
    );
    Ok(())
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
  CompiledNode::compile::<Scale>()
}
fn main() -> Result<()> {
  let definition = compiled()?;
  let mut registry = Registry::new();
  registry.insert(definition.clone())?;
  let args: Vec<_> = std::env::args().collect();
  const USAGE: &str = "usage: single_file [inspect | export DIR | export-native LIBRARY DIR]";
  match args.get(1).map(String::as_str) {
    Some("inspect") if args.len() == 2 => {
      println!("{}", serde_json::to_string_pretty(&registry.inventory())?);
      return Ok(());
    }
    Some("export") if args.len() == 3 => {
      return export(&registry, Path::new(&args[2]));
    }
    Some("export-native") if args.len() == 4 => {
      return eos_node_interface::export_native(
        &definition,
        &json!({"id":"example/sdk","version":"0.2.3"}),
        Path::new(&args[2]),
        Path::new(&args[3]),
      );
    }
    Some("--help" | "-h") if args.len() == 2 => {
      println!("{USAGE}");
      return Ok(());
    }
    Some(_) => return Err(eos_node_interface::SdkError(USAGE.into())),
    None => {}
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

eos_node_interface::export_native_v1!(Scale);
