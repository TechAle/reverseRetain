//! Port of `packages/runtime/src/simple_view_model.ts`.
//!
//! Option-block parser:
//! - `defineSimpleViewModel(schema, { booleanSwitch, recursive })`;
//! - attributes written inside a block become option fields (with
//!   `uniqueKey` = the schema property name and `required` from presence in
//!   the schema's `required` list);
//! - `booleanSwitch`: a bare attribute (`flag;` / `flag`) sets `true`;
//! - `recursive`: an object-typed property can be written either as a nested
//!   named block (`foo { bar "hello"; }`) or as one positional object value.
//!
//! The TS original derives the property schema from a Standard Schema with
//! `~standard.jsonSchema.input({ target: "draft-2020-12" })` and uses AJV to
//! decide whether a property is boolean-compatible. The Rust draft replaces
//! that with a typed [`JsonSchema`] struct (serde JSON-compatible) and a
//! structural `is_boolean_compatible` check over the same JSON-schema shapes
//! (`type`, `anyOf`, `enum`, `const`).

use crate::port::draft::gts_lang_runtime::value::{AttributeValue, IntoAttributeValue};
use crate::port::draft::gts_lang_runtime::view::View;
use crate::port::draft::gts_lang_runtime::view_model::{
    define_view_model, AttributeBlockDefinition, AttributeDefHelper, AttributeDefinition,
    IViewModel, RuntimeError, SimpleAttributeOptions,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// `SimpleViewModelOptions`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimpleViewModelOptions {
    /// Recursively parse nested objects as sub-view models.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub recursive: bool,
    /// Treat boolean-compatible properties as switches: presence without a
    /// value sets the property to `true`. Ignored if `recursive` is enabled
    /// and an object value is acceptable.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub boolean_switch: bool,
}

impl SimpleViewModelOptions {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn recursive(mut self) -> Self {
        self.recursive = true;
        self
    }

    pub fn boolean_switch(mut self) -> Self {
        self.boolean_switch = true;
        self
    }
}

/// Typed JSON schema subset representing the `~standard.jsonSchema` output
/// used by `defineSimpleViewModel`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct JsonSchema {
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub r#type: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub properties: BTreeMap<String, JsonSchema>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required: Vec<String>,
    #[serde(rename = "anyOf", default, skip_serializing_if = "Vec::is_empty")]
    pub any_of: Vec<JsonSchema>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<Box<JsonSchema>>,
    #[serde(rename = "enum", default, skip_serializing_if = "Vec::is_empty")]
    pub enum_values: Vec<serde_json::Value>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl JsonSchema {
    pub fn new(schema_type: impl Into<String>) -> Self {
        Self {
            r#type: Some(schema_type.into()),
            ..Self::default()
        }
    }

    pub fn object(properties: impl IntoIterator<Item = (String, JsonSchema)>) -> Self {
        let mut map = BTreeMap::new();
        for (key, schema) in properties {
            map.insert(key, schema);
        }
        Self {
            r#type: Some("object".to_string()),
            properties: map,
            ..Self::default()
        }
    }

    pub fn boolean() -> Self {
        Self::new("boolean")
    }

    pub fn string() -> Self {
        Self::new("string")
    }

    pub fn number() -> Self {
        Self::new("number")
    }

    pub fn integer() -> Self {
        Self::new("integer")
    }

    pub fn array(items: Option<JsonSchema>) -> Self {
        Self {
            r#type: Some("array".to_string()),
            items: items.map(Box::new),
            ..Self::default()
        }
    }

    pub fn any_of(branches: Vec<JsonSchema>) -> Self {
        Self {
            any_of: branches,
            ..Self::default()
        }
    }

    pub fn nullable(schema: JsonSchema) -> Self {
        Self::any_of(vec![JsonSchema::new("null"), schema])
    }

    pub fn with_required(mut self, keys: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.required = keys.into_iter().map(Into::into).collect();
        self
    }
}

/// `isBooleanCompatible(propSchema)` using AJV `validate(true)` semantics for
/// the schema shapes produced by Standard Schema:
/// - `type: "boolean"` accepts `true`;
/// - an `anyOf` accepts `true` when any branch accepts it;
/// - `const: true` and an `enum` containing `true` accept `true`;
/// - no `type` constraint (empty schema/object constraint) accepts `true`;
/// - other primitive/array/object types reject `true`.
pub fn is_boolean_compatible(prop_schema: &JsonSchema) -> bool {
    if !prop_schema.any_of.is_empty() {
        return prop_schema.any_of.iter().any(is_boolean_compatible);
    }
    if let Some(schema_type) = &prop_schema.r#type {
        return match schema_type.as_str() {
            "boolean" => true,
            "object" | "array" | "string" | "number" | "integer" | "null" => false,
            _ => false,
        };
    }
    if let Some(const_value) = prop_schema.extra.get("const") {
        return matches!(const_value, serde_json::Value::Bool(true));
    }
    if !prop_schema.enum_values.is_empty() {
        return prop_schema
            .enum_values
            .iter()
            .any(|value| matches!(value, serde_json::Value::Bool(true)));
    }
    true
}

/// `extractObjectSchema(propSchema)`:
/// - `type === "object"` returns the schema itself;
/// - `anyOf` with exactly one `type: "object"` branch returns that branch;
/// - otherwise `None`.
pub fn extract_object_schema(prop_schema: &JsonSchema) -> Option<&JsonSchema> {
    if prop_schema.r#type.as_deref() == Some("object") {
        return Some(prop_schema);
    }
    if !prop_schema.any_of.is_empty() {
        let mut object_branches = prop_schema
            .any_of
            .iter()
            .filter(|branch| branch.r#type.as_deref() == Some("object"));
        if let Some(first) = object_branches.next() {
            if object_branches.next().is_none() {
                return Some(first);
            }
        }
    }
    None
}

/// Dynamic options object produced by a simple view model (TS plain object `T`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SimpleModel {
    fields: Vec<(String, AttributeValue)>,
}

impl SimpleModel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&mut self, key: impl Into<String>, value: AttributeValue) {
        let key = key.into();
        if let Some(existing) = self.fields.iter_mut().find(|(k, _)| *k == key) {
            existing.1 = value;
        } else {
            self.fields.push((key, value));
        }
    }

    pub fn get(&self, key: &str) -> Option<&AttributeValue> {
        self.fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, value)| value)
    }

    pub fn get_bool(&self, key: &str) -> Option<bool> {
        self.get(key).and_then(AttributeValue::as_bool)
    }

    pub fn get_number(&self, key: &str) -> Option<f64> {
        self.get(key).and_then(AttributeValue::as_f64)
    }

    pub fn get_string(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(AttributeValue::as_str)
    }

    pub fn get_array(&self, key: &str) -> Option<&[AttributeValue]> {
        self.get(key).and_then(AttributeValue::as_array)
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.fields.iter().any(|(k, _)| k == key)
    }

    pub fn remove(&mut self, key: &str) -> Option<AttributeValue> {
        let index = self.fields.iter().position(|(k, _)| k == key)?;
        Some(self.fields.remove(index).1)
    }

    pub fn entries(&self) -> &[(String, AttributeValue)] {
        &self.fields
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.fields.iter().map(|(key, _)| key.as_str())
    }

    pub fn len(&self) -> usize {
        self.fields.len()
    }

    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }

    pub fn to_json(&self) -> serde_json::Value {
        AttributeValue::from(self.clone()).to_json()
    }
}

impl IntoAttributeValue for SimpleModel {
    fn into_attribute_value(self) -> AttributeValue {
        AttributeValue::Object(self.fields)
    }
}

impl From<SimpleModel> for AttributeValue {
    fn from(model: SimpleModel) -> Self {
        model.into_attribute_value()
    }
}

impl From<&SimpleModel> for AttributeValue {
    fn from(model: &SimpleModel) -> Self {
        AttributeValue::Object(model.fields.clone())
    }
}

/// `ISimpleViewModel<T, Options>`: descriptor with the `.Model` constructor
/// and the extra `Model`-property of the TS class.
#[derive(Clone)]
pub struct ISimpleViewModel {
    pub inner: IViewModel<SimpleModel>,
    pub schema: JsonSchema,
    pub options: SimpleViewModelOptions,
}

impl ISimpleViewModel {
    /// TS `VM.Model` (constructor `new () => T`).
    pub fn new_model() -> SimpleModel {
        SimpleModel::new()
    }

    /// TS `VM.parse(view)`.
    pub fn parse(&self, view: &View) -> Result<SimpleModel, RuntimeError> {
        self.inner.parse(view, &[])
    }

    pub fn parse_with_args(
        &self,
        view: &View,
        args: &[AttributeValue],
    ) -> Result<SimpleModel, RuntimeError> {
        self.inner.parse(view, args)
    }

    /// TS `VM.narrow(newMeta)`.
    pub fn narrow(&self, new_meta: AttributeValue) -> Self {
        Self {
            inner: self.inner.narrow(new_meta),
            schema: self.schema.clone(),
            options: self.options,
        }
    }

    /// TS `VM.extend(Ctor, modelDefFn)`.
    pub fn extend<C, F>(&self, child_ctor: C, model_def_fn: F) -> IViewModel<SimpleModel>
    where
        C: Fn(&[AttributeValue]) -> Result<SimpleModel, RuntimeError> + 'static,
        F: FnOnce(&AttributeDefHelper<SimpleModel>) -> AttributeBlockDefinition<SimpleModel>,
    {
        self.inner.extend(child_ctor, model_def_fn)
    }

    pub fn into_view_model(self) -> IViewModel<SimpleModel> {
        self.inner
    }
}

/// `createSimpleViewModelFromJsonSchema(jsonSchema, options)`.
pub fn create_simple_view_model_from_json_schema(
    json_schema: &JsonSchema,
    options: SimpleViewModelOptions,
) -> ISimpleViewModel {
    let schema = json_schema.clone();
    let inner = define_view_model(
        |_args: &[AttributeValue]| Ok(SimpleModel::new()),
        |helper| {
            let mut defs: AttributeBlockDefinition<SimpleModel> = Vec::new();
            for key in json_schema.properties.keys() {
                let Some(prop_schema) = json_schema.properties.get(key) else {
                    continue;
                };
                let definition =
                    register_attribute(helper, key, prop_schema, json_schema, options);
                defs.push((key.clone(), definition));
            }
            defs
        },
        AttributeValue::Null,
    );
    ISimpleViewModel {
        inner,
        schema,
        options,
    }
}

fn is_required(json_schema: &JsonSchema, key: &str) -> bool {
    json_schema.required.iter().any(|required| required == key)
}

fn register_attribute(
    helper: &AttributeDefHelper<SimpleModel>,
    key: &str,
    prop_schema: &JsonSchema,
    parent_schema: &JsonSchema,
    options: SimpleViewModelOptions,
) -> AttributeDefinition<SimpleModel> {
    let required = is_required(parent_schema, key);
    let options_for_attr = SimpleAttributeOptions {
        required,
        unique_key: Some(key.to_string()),
    };

    if options.recursive {
        if let Some(object_schema) = extract_object_schema(prop_schema) {
            let sub_vm = create_simple_view_model_from_json_schema(object_schema, options);
            let key = key.to_string();
            return helper.attribute(
                move |model: &mut SimpleModel,
                      positionals: &[AttributeValue],
                      named: &View| {
                    if let Some(first) = positionals.first() {
                        model.set(key.clone(), first.clone());
                    } else {
                        let sub = sub_vm.parse(named)?;
                        model.set(key.clone(), AttributeValue::from(sub));
                    }
                    Ok(())
                },
                (),
            );
        }
    }

    if options.boolean_switch && is_boolean_compatible(prop_schema) {
        let key = key.to_string();
        return helper.simple_attribute(options_for_attr, move |model, args| {
            let value = args
                .first()
                .cloned()
                .unwrap_or(AttributeValue::Bool(true));
            model.set(key.clone(), value);
            Ok(())
        });
    }

    let key = key.to_string();
    helper.simple_attribute(options_for_attr, move |model, args| {
        let value = args.first().cloned().unwrap_or(AttributeValue::Null);
        model.set(key.clone(), value);
        Ok(())
    })
}

/// `defineSimpleViewModel(schema, options?)` with explicit options.
pub fn define_simple_view_model(
    schema: JsonSchema,
    options: SimpleViewModelOptions,
) -> ISimpleViewModel {
    create_simple_view_model_from_json_schema(&schema, options)
}

/// `defineSimpleViewModel(schema)` with default options (`false, false`).
pub fn define_simple_view_model_default(schema: JsonSchema) -> ISimpleViewModel {
    define_simple_view_model(schema, SimpleViewModelOptions::default())
}
