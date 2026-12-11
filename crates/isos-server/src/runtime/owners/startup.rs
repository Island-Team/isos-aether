//! Record the setup process before it can report its own health.
use std::{
  collections::BTreeMap,
  path::{Path, PathBuf},
  sync::{Arc, Mutex, OnceLock},
};

pub(super) type Setup = Arc<Mutex<&'static str>>;
type Registry = BTreeMap<PathBuf, BTreeMap<String, Setup>>;

fn launches() -> &'static Mutex<Registry> {
  static LAUNCHES: OnceLock<Mutex<Registry>> = OnceLock::new();
  LAUNCHES.get_or_init(Mutex::default)
}

pub(super) fn begin(runtime: &Path, key: &str) -> Setup {
  let mut launches = launches().lock().unwrap();
  if !launches.contains_key(runtime) && launches.len() >= 32 {
    launches.pop_first();
  }
  let owners = launches.entry(runtime.to_owned()).or_default();
  if !owners.contains_key(key) && owners.len() >= 64 {
    owners.pop_first();
  }
  let setup = Arc::new(Mutex::new("starting"));
  owners.insert(key.to_owned(), setup.clone());
  setup
}

pub(super) fn snapshot(runtime: &Path) -> BTreeMap<String, &'static str> {
  launches()
    .lock()
    .unwrap()
    .get(runtime)
    .into_iter()
    .flat_map(|owners| {
      owners
        .iter()
        .map(|(key, state)| (key.clone(), *state.lock().unwrap()))
    })
    .collect()
}
