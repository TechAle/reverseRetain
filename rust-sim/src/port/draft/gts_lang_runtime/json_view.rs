//! Typed JSON view structures and bridges.
//!
//! The GTS transpiler emits plain JS objects of the shape
//! `{ name, positionals: () => [...], named, binding }`. This module provides
//! serde-serializable equivalents ([`JsonAttributeNode`] /
//! [`JsonNamedAttributesNode`] / [`JsonView`]) and conversions between:
//! - those JSON structures,
//! - the runtime attribute tree in [`crate::port::draft::gts_lang_runtime::view`],
//! - the draft static `View`/`AttrCall` tree in
//!   [`crate::port::draft::gts_vm`].
//!
//! Compiled closures on `gts_vm::AttrCall` (`operation`, `description_getter`,
//! `target_getter`, `filter`) are not representable in JSON and are dropped
//! when converting out of `gts_vm::View`; converting back leaves them `None`.

use crate::port::draft::gts_lang_runtime::value::AttributeValue;
use crate::port::draft::gts_lang_runtime::view::{
    BindingAccess, NamedAttributesNode, SingleAttributeNode, View,
};
use crate::port::draft::gts_vm;
use serde::{Deserialize, Serialize};

/// JSON representation of one [`SingleAttributeNode`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct JsonAttributeNode {
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub positionals: Vec<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub named: Option<JsonNamedAttributesNode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binding: Option<BindingAccess>,
}

impl JsonAttributeNode {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            positionals: Vec::new(),
            named: None,
            binding: None,
        }
    }

    pub fn positionals(mut self, positionals: Vec<serde_json::Value>) -> Self {
        self.positionals = positionals;
        self
    }

    pub fn positional(mut self, positional: serde_json::Value) -> Self {
        self.positionals.push(positional);
        self
    }

    pub fn named(mut self, named: JsonNamedAttributesNode) -> Self {
        self.named = Some(named);
        self
    }

    pub fn binding(mut self, binding: BindingAccess) -> Self {
        self.binding = Some(binding);
        self
    }
}

/// JSON representation of [`NamedAttributesNode`], matching the transpiler's
/// `{ attributes: SingleAttributeNode[] }` output.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct JsonNamedAttributesNode {
    #[serde(default)]
    pub attributes: Vec<JsonAttributeNode>,
}

impl JsonNamedAttributesNode {
    pub fn new(attributes: Vec<JsonAttributeNode>) -> Self {
        Self { attributes }
    }

    pub fn builder() -> JsonNamedAttributesNodeBuilder {
        JsonNamedAttributesNodeBuilder {
            attributes: Vec::new(),
        }
    }

    pub fn find(&self, name: &str) -> Option<&JsonAttributeNode> {
        self.attributes.iter().find(|attr| attr.name == name)
    }
}

/// Builder for typed JSON attribute blocks.
#[derive(Clone, Debug, Default)]
pub struct JsonNamedAttributesNodeBuilder {
    attributes: Vec<JsonAttributeNode>,
}

impl JsonNamedAttributesNodeBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn attr(mut self, node: JsonAttributeNode) -> Self {
        self.attributes.push(node);
        self
    }

    pub fn attr_named(
        mut self,
        name: impl Into<String>,
        named: JsonNamedAttributesNode,
    ) -> Self {
        self.attributes
            .push(JsonAttributeNode::new(name).named(named));
        self
    }

    pub fn build(self) -> JsonNamedAttributesNode {
        JsonNamedAttributesNode::new(self.attributes)
    }
}

/// JSON representation of a [`View`] (`{ "~node": ... }`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct JsonView {
    #[serde(rename = "~node")]
    pub node: JsonNamedAttributesNode,
}

impl JsonView {
    pub fn new(node: JsonNamedAttributesNode) -> Self {
        Self { node }
    }

    pub fn to_view(&self) -> View {
        View::new(NamedAttributesNode::from(self.node.clone()))
    }

    pub fn from_view(view: &View) -> Self {
        Self {
            node: JsonNamedAttributesNode::from(view),
        }
    }
}

impl From<JsonAttributeNode> for SingleAttributeNode {
    fn from(json: JsonAttributeNode) -> Self {
        let positionals: Vec<AttributeValue> = json
            .positionals
            .into_iter()
            .map(AttributeValue::from_json)
            .collect();
        let mut node = SingleAttributeNode::with_positionals(json.name, positionals);
        if let Some(named) = json.named {
            node = node.named(NamedAttributesNode::from(named));
        }
        if let Some(binding) = json.binding {
            node = node.binding(binding);
        }
        node
    }
}

impl From<&SingleAttributeNode> for JsonAttributeNode {
    fn from(node: &SingleAttributeNode) -> Self {
        Self {
            name: node.name.clone(),
            positionals: node
                .eval_positionals()
                .into_iter()
                .map(|value| value.to_json())
                .collect(),
            named: node
                .named
                .as_ref()
                .map(|named| JsonNamedAttributesNode::from(named)),
            binding: node.binding,
        }
    }
}

impl From<JsonNamedAttributesNode> for NamedAttributesNode {
    fn from(json: JsonNamedAttributesNode) -> Self {
        NamedAttributesNode::new(
            json.attributes
                .into_iter()
                .map(SingleAttributeNode::from)
                .collect(),
        )
    }
}

impl From<&NamedAttributesNode> for JsonNamedAttributesNode {
    fn from(node: &NamedAttributesNode) -> Self {
        Self {
            attributes: node.attributes.iter().map(JsonAttributeNode::from).collect(),
        }
    }
}

impl From<&View> for JsonNamedAttributesNode {
    fn from(view: &View) -> Self {
        JsonNamedAttributesNode::from(view.node.as_ref())
    }
}

impl From<JsonNamedAttributesNode> for View {
    fn from(json: JsonNamedAttributesNode) -> Self {
        View::new(NamedAttributesNode::from(json))
    }
}

// ---------------------------------------------------------------------------
// Bridge to draft gts_vm::View / AttrCall
// ---------------------------------------------------------------------------

/// Converts one `gts_vm::AttrCall` (and recursively its block) into the runtime
/// attribute tree. Compiled closures are ignored by design.
pub fn attribute_node_from_gts_attr(attr: &gts_vm::AttrCall) -> SingleAttributeNode {
    let positionals: Vec<AttributeValue> = attr
        .positionals
        .iter()
        .cloned()
        .map(AttributeValue::from_json)
        .collect();
    let mut node = SingleAttributeNode::with_positionals(attr.name.clone(), positionals);
    if !attr.block.attrs.is_empty() {
        node = node.named(named_node_from_gts_view(&attr.block));
    }
    node
}

/// Converts a draft `gts_vm::View` into a [`NamedAttributesNode`].
pub fn named_node_from_gts_view(view: &gts_vm::View) -> NamedAttributesNode {
    NamedAttributesNode::new(
        view.attrs
            .iter()
            .map(attribute_node_from_gts_attr)
            .collect(),
    )
}

/// Converts a draft `gts_vm::View` into a runtime [`View`].
pub fn view_from_gts_view(view: &gts_vm::View) -> View {
    View::new(named_node_from_gts_view(view))
}

/// Converts a runtime [`NamedAttributesNode`] back into a draft
/// `gts_vm::View` (compiled closure slots left `None`).
pub fn gts_view_from_named(named: &NamedAttributesNode) -> gts_vm::View {
    let attrs = named
        .attributes
        .iter()
        .map(|attr| {
            let positionals = attr
                .eval_positionals()
                .into_iter()
                .map(|value| value.to_json())
                .collect();
            let block = attr
                .named
                .as_ref()
                .map(gts_view_from_named)
                .unwrap_or_default();
            gts_vm::AttrCall {
                name: attr.name.clone(),
                positionals,
                block,
                operation: None,
                description_getter: None,
                target_getter: None,
                filter: None,
            }
        })
        .collect();
    gts_vm::View::new(attrs)
}

/// Converts a runtime [`View`] into a draft `gts_vm::View`.
pub fn gts_view_from_view(view: &View) -> gts_vm::View {
    gts_view_from_named(view.node())
}

/// Typed JSON view directly from a draft `gts_vm::View`.
pub fn json_view_from_gts_view(view: &gts_vm::View) -> JsonView {
    JsonView {
        node: JsonNamedAttributesNode::from(&named_node_from_gts_view(view)),
    }
}
