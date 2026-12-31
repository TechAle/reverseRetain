//! Dynamic attribute values used by the GTS runtime view models.
//!
//! In the TypeScript runtime, attribute positionals and binding results are
//! arbitrary JS values (`unknown`): numbers, strings, booleans, arrays,
//! objects, functions, model instances, etc. Rust needs a concrete carrier
//! that can represent the JSON-shaped values (used by `.gts` data clauses and
//! typed JSON views) while still allowing opaque values (callbacks, child
//! `Model` instances, query objects).
//!
//! [`AttributeValue`] is that carrier. `serde_json::Value` converts losslessly
//! in both directions for JSON-shaped variants; opaque values are represented
//! as `null` when converted to JSON (use [`AttributeValue::try_to_json`] when
//! that loss matters).

use std::any::Any;
use std::fmt;
use std::rc::Rc;

/// Dynamic value passed through attribute positionals, binders and simple
/// view model fields (TS `unknown`).
#[derive(Clone)]
pub enum AttributeValue {
    /// JS `undefined` / `null` equivalent (the draft uses one nullish value).
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<AttributeValue>),
    /// Ordered key/value pairs mirroring a plain JS object's insertion order.
    Object(Vec<(String, AttributeValue)>),
    /// Opaque JS-like value: callbacks, model instances, query builders, etc.
    Opaque(Rc<dyn Any>),
}

impl Default for AttributeValue {
    fn default() -> Self {
        AttributeValue::Null
    }
}

impl fmt::Debug for AttributeValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AttributeValue::Null => f.write_str("Null"),
            AttributeValue::Bool(v) => f.debug_tuple("Bool").field(v).finish(),
            AttributeValue::Number(v) => f.debug_tuple("Number").field(v).finish(),
            AttributeValue::String(v) => f.debug_tuple("String").field(v).finish(),
            AttributeValue::Array(v) => f.debug_tuple("Array").field(v).finish(),
            AttributeValue::Object(v) => f.debug_tuple("Object").field(v).finish(),
            AttributeValue::Opaque(_) => f.write_str("Opaque(..)"),
        }
    }
}

impl PartialEq for AttributeValue {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (AttributeValue::Null, AttributeValue::Null) => true,
            (AttributeValue::Bool(a), AttributeValue::Bool(b)) => a == b,
            (AttributeValue::Number(a), AttributeValue::Number(b)) => a == b,
            (AttributeValue::String(a), AttributeValue::String(b)) => a == b,
            (AttributeValue::Array(a), AttributeValue::Array(b)) => a == b,
            (AttributeValue::Object(a), AttributeValue::Object(b)) => a == b,
            (AttributeValue::Opaque(a), AttributeValue::Opaque(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl AttributeValue {
    pub fn opaque<T: Any + 'static>(value: T) -> Self {
        AttributeValue::Opaque(Rc::new(value))
    }

    pub fn shared_opaque(value: Rc<dyn Any>) -> Self {
        AttributeValue::Opaque(value)
    }

    pub fn is_null(&self) -> bool {
        matches!(self, AttributeValue::Null)
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            AttributeValue::Bool(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            AttributeValue::Number(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            AttributeValue::Number(v) => Some(*v as i64),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            AttributeValue::String(v) => Some(v.as_str()),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[AttributeValue]> {
        match self {
            AttributeValue::Array(v) => Some(v.as_slice()),
            _ => None,
        }
    }

    pub fn as_object(&self) -> Option<&[(String, AttributeValue)]> {
        match self {
            AttributeValue::Object(v) => Some(v.as_slice()),
            _ => None,
        }
    }

    /// TS `model[key]` on a plain object value.
    pub fn get(&self, key: &str) -> Option<&AttributeValue> {
        self.as_object()?
            .iter()
            .rev()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
    }

    /// Downcast an opaque value.
    pub fn downcast_ref<T: Any + 'static>(&self) -> Option<&T> {
        match self {
            AttributeValue::Opaque(v) => v.downcast_ref::<T>(),
            _ => None,
        }
    }

    /// Convert to a JSON value; opaque values become `null`.
    pub fn to_json(&self) -> serde_json::Value {
        match self {
            AttributeValue::Null => serde_json::Value::Null,
            AttributeValue::Bool(v) => serde_json::Value::Bool(*v),
            AttributeValue::Number(v) => number_to_json(*v),
            AttributeValue::String(v) => serde_json::Value::String(v.clone()),
            AttributeValue::Array(v) => {
                serde_json::Value::Array(v.iter().map(AttributeValue::to_json).collect())
            }
            AttributeValue::Object(v) => {
                let mut map = serde_json::Map::new();
                for (key, value) in v {
                    map.insert(key.clone(), value.to_json());
                }
                serde_json::Value::Object(map)
            }
            AttributeValue::Opaque(_) => serde_json::Value::Null,
        }
    }

    /// Strict JSON conversion that fails on opaque values.
    pub fn try_to_json(&self) -> Result<serde_json::Value, String> {
        match self {
            AttributeValue::Null => Ok(serde_json::Value::Null),
            AttributeValue::Bool(v) => Ok(serde_json::Value::Bool(*v)),
            AttributeValue::Number(v) => Ok(number_to_json(*v)),
            AttributeValue::String(v) => Ok(serde_json::Value::String(v.clone())),
            AttributeValue::Array(v) => {
                let mut out = Vec::with_capacity(v.len());
                for value in v {
                    out.push(value.try_to_json()?);
                }
                Ok(serde_json::Value::Array(out))
            }
            AttributeValue::Object(v) => {
                let mut map = serde_json::Map::new();
                for (key, value) in v {
                    map.insert(key.clone(), value.try_to_json()?);
                }
                Ok(serde_json::Value::Object(map))
            }
            AttributeValue::Opaque(_) => {
                Err("cannot convert opaque AttributeValue to JSON".to_string())
            }
        }
    }

    pub fn from_json(value: serde_json::Value) -> Self {
        match value {
            serde_json::Value::Null => AttributeValue::Null,
            serde_json::Value::Bool(v) => AttributeValue::Bool(v),
            serde_json::Value::Number(v) => {
                AttributeValue::Number(v.as_f64().unwrap_or(0.0))
            }
            serde_json::Value::String(v) => AttributeValue::String(v),
            serde_json::Value::Array(v) => {
                AttributeValue::Array(v.into_iter().map(AttributeValue::from_json).collect())
            }
            serde_json::Value::Object(v) => AttributeValue::Object(
                v.into_iter()
                    .map(|(k, v)| (k, AttributeValue::from_json(v)))
                    .collect(),
            ),
        }
    }
}

/// JS numbers are all IEEE-754 doubles, but JSON values emitted by GTS data
/// and draft `gts_vm::AttrCall` preserve integer shape. Integral numbers in
/// the exact `i64` range serialize back as JSON integers so round-tripping is
/// lossless (e.g. id `1201` stays `1201`, not `1201.0`).
fn number_to_json(value: f64) -> serde_json::Value {
    if value.is_finite()
        && value.fract() == 0.0
        && value >= (i64::MIN as f64)
        && value <= (i64::MAX as f64)
    {
        serde_json::Value::Number(serde_json::Number::from(value as i64))
    } else {
        serde_json::Number::from_f64(value)
            .map(serde_json::Value::Number)
            .unwrap_or(serde_json::Value::Null)
    }
}

impl From<serde_json::Value> for AttributeValue {
    fn from(value: serde_json::Value) -> Self {
        AttributeValue::from_json(value)
    }
}

impl TryFrom<AttributeValue> for serde_json::Value {
    type Error = String;

    fn try_from(value: AttributeValue) -> Result<Self, Self::Error> {
        value.try_to_json()
    }
}

impl From<()> for AttributeValue {
    fn from(_: ()) -> Self {
        AttributeValue::Null
    }
}

impl From<bool> for AttributeValue {
    fn from(value: bool) -> Self {
        AttributeValue::Bool(value)
    }
}

impl From<i32> for AttributeValue {
    fn from(value: i32) -> Self {
        AttributeValue::Number(value as f64)
    }
}

impl From<i64> for AttributeValue {
    fn from(value: i64) -> Self {
        AttributeValue::Number(value as f64)
    }
}

impl From<u32> for AttributeValue {
    fn from(value: u32) -> Self {
        AttributeValue::Number(value as f64)
    }
}

impl From<usize> for AttributeValue {
    fn from(value: usize) -> Self {
        AttributeValue::Number(value as f64)
    }
}

impl From<f64> for AttributeValue {
    fn from(value: f64) -> Self {
        AttributeValue::Number(value)
    }
}

impl From<f32> for AttributeValue {
    fn from(value: f32) -> Self {
        AttributeValue::Number(value as f64)
    }
}

impl From<String> for AttributeValue {
    fn from(value: String) -> Self {
        AttributeValue::String(value)
    }
}

impl From<&str> for AttributeValue {
    fn from(value: &str) -> Self {
        AttributeValue::String(value.to_string())
    }
}

impl From<Vec<AttributeValue>> for AttributeValue {
    fn from(value: Vec<AttributeValue>) -> Self {
        AttributeValue::Array(value)
    }
}

/// Conversion into a binding/result value for `AttributeBinder` helpers and
/// simple attributes.
pub trait IntoAttributeValue {
    fn into_attribute_value(self) -> AttributeValue;
}

impl IntoAttributeValue for AttributeValue {
    fn into_attribute_value(self) -> Self {
        self
    }
}

impl<T> IntoAttributeValue for Vec<T>
where
    T: IntoAttributeValue,
{
    fn into_attribute_value(self) -> AttributeValue {
        AttributeValue::Array(self.into_iter().map(T::into_attribute_value).collect())
    }
}

impl IntoAttributeValue for () {
    fn into_attribute_value(self) -> AttributeValue {
        AttributeValue::Null
    }
}

impl IntoAttributeValue for bool {
    fn into_attribute_value(self) -> AttributeValue {
        AttributeValue::Bool(self)
    }
}

impl IntoAttributeValue for i32 {
    fn into_attribute_value(self) -> AttributeValue {
        AttributeValue::Number(self as f64)
    }
}

impl IntoAttributeValue for i64 {
    fn into_attribute_value(self) -> AttributeValue {
        AttributeValue::Number(self as f64)
    }
}

impl IntoAttributeValue for u32 {
    fn into_attribute_value(self) -> AttributeValue {
        AttributeValue::Number(self as f64)
    }
}

impl IntoAttributeValue for f64 {
    fn into_attribute_value(self) -> AttributeValue {
        AttributeValue::Number(self)
    }
}

impl IntoAttributeValue for String {
    fn into_attribute_value(self) -> AttributeValue {
        AttributeValue::String(self)
    }
}

impl IntoAttributeValue for &str {
    fn into_attribute_value(self) -> AttributeValue {
        AttributeValue::String(self.to_string())
    }
}

impl IntoAttributeValue for serde_json::Value {
    fn into_attribute_value(self) -> AttributeValue {
        AttributeValue::from_json(self)
    }
}
