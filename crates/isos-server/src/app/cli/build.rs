//! Review saved graph dependencies before publishing the node library.

use crate::{
  app::config::Paths,
  domain::{
    graph::{graph_apply, graph_contract, requirements},
    packages::{
      self,
      plan::{
        self,
        batch::{self, GraphPlan},
      },
    },
    registry::{node_library, release::Release},
  },
  runtime::process::validate_deployment_name,
};
use anyhow::{Context, Result, ensure};
use std::{
  collections::BTreeMap,
  fs,
  io::{self, IsTerminal, Write},
};

pub(in crate::app) fn run(paths: &Paths) -> Result<()> {
  let interactive = io::stdin().is_terminal();
  let mut releases = BTreeMap::new();
  let mut resolve = |id: &str, version: &str| -> Result<Release> {
    ensure!(
      interactive,
      "run Build in a terminal to review catalog downloads"
    );
    let key = (id.to_owned(), version.to_owned());
    if let Some(release) = releases.get(&key) {
      return Ok(Release::clone(release));
    }
    let release = packages::catalog_release(id, version)?;
    releases.insert(key, release.clone());
    Ok(release)
  };

  let mut plans = Vec::new();
  for name in saved_graph_names(paths)? {
    match graph_plan(paths, &name, &mut resolve) {
      Ok(graph) => {
        println!("Graph {name}:");
        if let Some(center) = &graph.plan.center {
          println!(
            "  Package Center: {} (key {})",
            center.source, center.key_id
          );
        }
        if graph.plan.packages.is_empty() {
          println!("  No external packages");
        }
        for package in &graph.plan.packages {
          let status = if package.installed {
            "installed"
          } else if package.source.is_some() {
            "registered source build"
          } else {
            "download"
          };
          println!("  {}@{} ({status})", package.id, package.version);
          if !package.installed {
            if let Some(source) = &package.source {
              println!("    Checkout: {}", source.display());
            } else if let Some(release) = &package.release {
              let asset = packages::download_preview(release)?;
              println!("    {} · SHA-256 {}", asset.url, asset.sha256);
            }
          }
        }
        plans.push(graph);
      }
      Err(error) => eprintln!("Graph {name}: {error:#}"),
    }
  }

  if plans
    .iter()
    .any(|graph| graph.plan.packages.iter().any(|package| !package.installed))
  {
    let space = batch::space(&plans)?;
    let qualifier = if space.incomplete { "at least " } else { "" };
    println!(
      "Download: {qualifier}{} bytes; additional payload: {qualifier}{} bytes; estimated peak extra: {qualifier}{} bytes; available: {} bytes",
      space.download,
      space.payload,
      space.peak,
      plan::available_bytes(paths)?
    );
    if space.incomplete {
      println!("Some archive sizes or source build sizes are unavailable.");
    }
    if interactive {
      print!("Install the reviewed graph packages? [y/N] ");
      io::stdout().flush()?;
      let mut answer = String::new();
      io::stdin().read_line(&mut answer)?;
      if matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
        batch::execute_batch(paths, &plans, &mut resolve)?;
      }
    } else {
      eprintln!("Run Build in a terminal to approve package installation.");
    }
  }

  let generation = node_library::build(paths)?;
  println!("Built node library {generation}");
  Ok(())
}

fn saved_graph_names(paths: &Paths) -> Result<Vec<String>> {
  let pool = paths.config.join("graph-pool");
  match fs::symlink_metadata(&pool) {
    Ok(metadata) => ensure!(metadata.file_type().is_dir(), "unsafe graph pool directory"),
    Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
    Err(error) => return Err(error).context("inspect graph pool"),
  }
  let mut names = Vec::new();
  for entry in fs::read_dir(pool)? {
    let file = entry?.file_name();
    if let Some(name) = file
      .to_str()
      .and_then(|name| name.strip_suffix(".nodes.json"))
      && validate_deployment_name(name).is_ok()
    {
      names.push(name.to_owned());
    }
  }
  names.sort();
  Ok(names)
}

fn graph_plan(
  paths: &Paths,
  name: &str,
  resolve: impl FnMut(&str, &str) -> Result<Release>,
) -> Result<GraphPlan> {
  let saved = graph_contract::parse(&graph_apply::read_pool(paths, name)?)?;
  if let Some(diagnostic) = graph_contract::version_diagnostic(&saved.value) {
    return Err(diagnostic.into());
  }
  let pins = packages::collect_pins(&saved.value)?;
  let plan = requirements::check_isos(&saved.value, env!("CARGO_PKG_VERSION"))
    .and_then(|()| plan::plan_graph(paths, &saved.value, resolve));
  let plan = plan.with_context(|| {
    let pins: Vec<_> = pins
      .iter()
      .map(|pin| {
        let status =
          if requirements::verify_graph_pin(paths, &saved.value, &pin.id, &pin.version).is_ok() {
            "installed"
          } else {
            "unavailable"
          };
        format!("{}@{} ({status})", pin.id, pin.version)
      })
      .collect();
    format!("cannot prepare package plan for [{}]", pins.join(", "))
  })?;
  Ok(GraphPlan {
    name: name.to_owned(),
    saved,
    plan,
  })
}
