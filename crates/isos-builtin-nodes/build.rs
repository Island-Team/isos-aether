#[path = "discovery.rs"]
mod discovery;

fn main() {
  let root = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("crate root"));
  let output = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("build output"));
  discovery::generate(&root, &output).expect("valid built-in node source tree");
  println!("cargo:rerun-if-changed={}", root.join("ui").display());
  println!("cargo:rerun-if-changed={}", root.display());
}
