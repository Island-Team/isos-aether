//! Bounded hierarchical operation identities, independent of domain authorization.
use serde::{Deserialize, Serialize};
use std::{
  fmt, io,
  sync::atomic::{AtomicU64, Ordering},
};

pub const MAX_BYTES: usize = 64;
pub const MAX_DEPTH: usize = 4;
const ROOT_BYTES: usize = 36;

/// A canonical `id1_<128-bit lowercase hex root>[_<positive u32 index>...]`.
/// Children are deterministic: each parent has exactly one allocating owner.
#[derive(Clone, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Id {
  value: String,
  indices: Vec<u32>,
}

impl Id {
  pub fn parse(value: &str) -> Result<Self, String> {
    if value.len() > MAX_BYTES || !value.is_ascii() {
      return Err("identity exceeds ASCII byte bound".into());
    }
    let mut parts = value.split('_');
    if parts.next() != Some("id1") {
      return Err("identity has an unsupported format".into());
    }
    let root = parts.next().ok_or("identity root is missing")?;
    if root.len() != 32
      || !root
        .bytes()
        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
      return Err("identity root must be 32 lowercase hexadecimal characters".into());
    }
    let mut indices = Vec::new();
    for part in parts {
      if indices.len() == MAX_DEPTH {
        return Err("identity exceeds depth bound".into());
      }
      if part.is_empty() || part.starts_with('0') || !part.bytes().all(|b| b.is_ascii_digit()) {
        return Err("identity index must be canonical positive decimal".into());
      }
      let index = part
        .parse::<u32>()
        .map_err(|_| "identity index exceeds u32 bound")?;
      indices.push(index);
    }
    Ok(Self {
      value: value.into(),
      indices,
    })
  }

  /// Use OS entropy; failure never falls back to clocks, PIDs or a constant.
  pub fn random() -> Result<Self, String> {
    Self::random_with(|bytes| {
      #[cfg(target_os = "linux")]
      {
        let mut offset = 0;
        while offset < bytes.len() {
          // Nonblocking entropy is deliberate: diagnostics never wait for RNG
          // readiness, and unsupported/unready OS entropy fails without fallback.
          let count = unsafe {
            libc::getrandom(
              bytes[offset..].as_mut_ptr().cast(),
              bytes.len() - offset,
              libc::GRND_NONBLOCK,
            )
          };
          if count < 0 {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::Interrupted {
              continue;
            }
            return Err(error);
          }
          if count == 0 {
            return Err(io::Error::new(
              io::ErrorKind::UnexpectedEof,
              "OS entropy empty",
            ));
          }
          offset += count as usize;
        }
        Ok(())
      }
      #[cfg(not(target_os = "linux"))]
      {
        let _ = bytes;
        Err(io::Error::new(
          io::ErrorKind::Unsupported,
          "OS entropy unavailable on this target",
        ))
      }
    })
  }

  fn random_with(read: impl FnOnce(&mut [u8]) -> io::Result<()>) -> Result<Self, String> {
    let mut bytes = [0_u8; 16];
    read(&mut bytes).map_err(|_| "OS identity entropy unavailable".to_string())?;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    Self::parse(&format!("id1_{hex}"))
  }

  pub fn as_str(&self) -> &str {
    &self.value
  }
  pub fn indices(&self) -> &[u32] {
    &self.indices
  }

  pub fn child(&self, index: u32) -> Result<Self, String> {
    if index == 0 {
      return Err("identity index must be positive".into());
    }
    Self::parse(&format!("{}_{index}", self.value))
  }

  pub fn parent(&self) -> Option<Self> {
    if self.indices.is_empty() {
      return None;
    }
    let mut parent = self.clone();
    parent.value.truncate(parent.value.rfind('_')?);
    parent.indices.pop();
    Some(parent)
  }

  pub fn root(&self) -> Self {
    Self {
      value: self.value[..ROOT_BYTES].into(),
      indices: Vec::new(),
    }
  }

  /// Strict ancestry compares complete components; an identity is not its own ancestor.
  pub fn is_ancestor_of(&self, other: &Self) -> bool {
    self.root() == other.root()
      && self.indices.len() < other.indices.len()
      && other.indices.starts_with(&self.indices)
  }
}

impl TryFrom<String> for Id {
  type Error = String;
  fn try_from(value: String) -> Result<Self, Self::Error> {
    Self::parse(&value)
  }
}
impl From<Id> for String {
  fn from(value: Id) -> Self {
    value.value
  }
}
impl fmt::Display for Id {
  fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    formatter.write_str(&self.value)
  }
}

/// Thread-safe child allocation for one exclusively owned parent namespace.
/// Independent allocators for the same parent are invalid ownership, not coordination.
#[derive(Debug)]
pub struct IdAllocator {
  parent: Id,
  allocated: AtomicU64,
}
impl IdAllocator {
  pub fn random() -> Result<Self, String> {
    Self::new(Id::random()?)
  }
  pub fn new(parent: Id) -> Result<Self, String> {
    parent.child(1)?;
    Ok(Self {
      parent,
      allocated: AtomicU64::new(0),
    })
  }
  pub fn next(&self) -> Result<Id, String> {
    let previous = self
      .allocated
      .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
        if n < u64::from(u32::MAX) {
          Some(n + 1)
        } else {
          None
        }
      })
      .map_err(|_| "identity allocator exhausted")?;
    self.parent.child((previous + 1) as u32)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::Value;
  use std::{collections::HashSet, sync::Arc};
  const ROOT: &str = "id1_0123456789abcdef0123456789abcdef";

  #[test]
  fn test_shared_conformance_cases() {
    let fixture: Value = serde_json::from_str(include_str!(
      "../../../tests/rust/isos-foundation/fixtures/identity.json"
    ))
    .unwrap();
    for case in fixture["valid"].as_array().unwrap() {
      let id = Id::parse(case["id"].as_str().unwrap()).unwrap();
      assert_eq!(id.root().as_str(), ROOT);
      assert_eq!(serde_json::to_value(id.indices()).unwrap(), case["indices"]);
      assert_eq!(
        serde_json::to_value(id.parent().map(String::from)).unwrap(),
        case["parent"]
      );
      assert_eq!(
        serde_json::from_value::<Id>(serde_json::to_value(&id).unwrap()).unwrap(),
        id
      );
    }
    for value in fixture["invalid"].as_array().unwrap() {
      assert!(Id::parse(value.as_str().unwrap()).is_err(), "{value}");
      assert!(serde_json::from_value::<Id>(value.clone()).is_err());
    }
  }

  #[test]
  fn test_children_and_ancestry_use_whole_components() {
    let root = Id::parse(ROOT).unwrap();
    let first = root.child(1).unwrap();
    let tenth = root.child(10).unwrap();
    assert_eq!(first.parent(), Some(root.clone()));
    assert!(root.is_ancestor_of(&first));
    assert!(first.is_ancestor_of(&first.child(2).unwrap()));
    assert!(!first.is_ancestor_of(&first));
    assert!(!first.is_ancestor_of(&tenth));
    assert!(root.child(0).is_err());
    let deep = root
      .child(1)
      .unwrap()
      .child(2)
      .unwrap()
      .child(3)
      .unwrap()
      .child(4)
      .unwrap();
    assert!(deep.child(5).is_err());
    assert!(IdAllocator::new(deep).is_err());
    let long = root.child(u32::MAX).unwrap().child(u32::MAX).unwrap();
    assert!(long.child(u32::MAX).is_err());
  }

  #[test]
  fn test_entropy_failure_has_no_fallback() {
    assert!(Id::random_with(|_| Err(io::Error::other("unavailable"))).is_err());
    let generated = Id::random().unwrap();
    assert!(generated.indices().is_empty());
    assert!(Id::parse(generated.as_str()).is_ok());
  }

  #[test]
  fn test_allocator_is_unique_across_threads_and_fails_at_exhaustion() {
    let allocator = Arc::new(IdAllocator::new(Id::parse(ROOT).unwrap()).unwrap());
    let threads: Vec<_> = (0..8)
      .map(|_| {
        let allocator = allocator.clone();
        std::thread::spawn(move || {
          (0..64)
            .map(|_| allocator.next().unwrap())
            .collect::<Vec<_>>()
        })
      })
      .collect();
    let values: HashSet<_> = threads
      .into_iter()
      .flat_map(|t| t.join().unwrap())
      .collect();
    assert_eq!(values.len(), 512);
    allocator
      .allocated
      .store(u64::from(u32::MAX) - 1, Ordering::Relaxed);
    assert_eq!(allocator.next().unwrap().indices(), &[u32::MAX]);
    assert!(allocator.next().is_err());
    assert!(allocator.next().is_err());
  }
}
