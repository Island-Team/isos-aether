//! Small typed schemas for single-source flat control objects. Complex schemas
//! can implement Settings/Payload directly; unsupported catalog settings reject.
use serde_json::{json, Value};
pub trait JsonType {
  fn schema() -> Value;
}
macro_rules! integer {
 ($($type:ty),*)=>{$(impl JsonType for $type {fn schema()->Value {json!({"type":"integer","minimum":<$type>::MIN,"maximum":<$type>::MAX})}})*};
}
integer!(u8, u16, u32, u64, i8, i16, i32, i64);
impl JsonType for String {
  fn schema() -> Value {
    json!({"type":"string"})
  }
}
impl JsonType for bool {
  fn schema() -> Value {
    json!({"type":"boolean"})
  }
}
impl JsonType for f64 {
  fn schema() -> Value {
    json!({"type":"number"})
  }
}
impl JsonType for f32 {
  fn schema() -> Value {
    json!({"type":"number"})
  }
}
impl<T: JsonType> JsonType for Vec<T> {
  fn schema() -> Value {
    json!({"type":"array","items":T::schema()})
  }
}

/// Define a closed settings object and derive its schema from its typed fields.
/// Catalog-representable fields include strings and unsigned integers. All
/// fields are required; richer defaults/constraints use an explicit Settings impl.
#[macro_export]
macro_rules! settings {
 ($($tokens:tt)*) => { $crate::settings_model!(@serde "island_node_sdk::__serde"; $($tokens)*); };
}
#[doc(hidden)]
#[macro_export]
macro_rules! settings_model {
 (@serde $serde_path:literal; $(#[$attribute:meta])* $visibility:vis struct $name:ident { $($field_visibility:vis $field:ident : $field_type:ty),* $(,)? })=>{
   $(#[$attribute])*
   #[derive($crate::__serde::Deserialize)]
   #[serde(crate=$serde_path,deny_unknown_fields)]
   $visibility struct $name { $($field_visibility $field:$field_type),* }
   impl $crate::Settings for $name {
     fn schema()->$crate::__serde_json::Value {
       $crate::__serde_json::json!({"type":"object","properties":{$(stringify!($field):<$field_type as $crate::JsonType>::schema()),*},"required":[$(stringify!($field)),*],"additionalProperties":false})
     }
   }
 };
}
/// Define a bounded local JSON payload and derive its schema from typed fields.
#[macro_export]
macro_rules! payload {
 ($($tokens:tt)*) => { $crate::payload_model!(@serde "island_node_sdk::__serde"; $($tokens)*); };
}
#[doc(hidden)]
#[macro_export]
macro_rules! payload_model {
 (@serde $serde_path:literal; $(#[$attribute:meta])* $visibility:vis struct $name:ident ($identity:expr,$max_bytes:expr) { $($field_visibility:vis $field:ident : $field_type:ty),* $(,)? })=>{
   $(#[$attribute])*
   #[derive($crate::__serde::Serialize,$crate::__serde::Deserialize)]
   #[serde(crate=$serde_path,deny_unknown_fields)]
   $visibility struct $name { $($field_visibility $field:$field_type),* }
   impl $crate::Payload for $name {
     fn datatype()->$crate::Datatype {
       $crate::Datatype::local($identity,$crate::__serde_json::json!({"type":"object","properties":{$(stringify!($field):<$field_type as $crate::JsonType>::schema()),*},"required":[$(stringify!($field)),*],"additionalProperties":false}),$max_bytes)
     }
   }
 };
}
