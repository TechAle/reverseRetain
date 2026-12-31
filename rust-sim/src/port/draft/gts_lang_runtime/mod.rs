//! Draft Rust port of `gts/packages/runtime/src/` (`@gi-tcg/gts-runtime`,
//! version 0.8.1), the runtime layer used by GTS-transpiled `.gts` files.
//!
//! File-by-file mapping:
//!
//! | GTS runtime source | Rust draft module |
//! | --- | --- |
//! | `index.ts` | this module (re-exports) |
//! | `view.ts` | [`view`] |
//! | `view_model.ts` | [`view_model`] |
//! | `simple_view_model.ts` | [`simple_view_model`] |
//! | `action_view_model.ts` | [`action_view_model`] |
//! | `execution_context.ts` | [`execution_context`] |
//! | `attribute_return.ts` | [`attribute_return`] |
//! | `typing.ts` | [`typing`] |
//! | `utilts.ts` | [`utilts`] |
//!
//! Additional bridge/provider files:
//!
//! | File | Purpose |
//! | --- | --- |
//! | [`value`] | dynamic [`AttributeValue`] carrier (JSON-compatible + opaque) |
//! | [`json_view`] | typed serde JSON view structures, bridges to/from `gts_vm::View` / `AttrCall` |
//! | [`provider`] | VM provider contract (classes / attributes / snippets / variables / usage) and `genius-invokation` contract table |
//!
//! Integration notes with the existing draft:
//! - `view_model.rs` is a faithful dynamic port of `defineViewModel` /
//!   `attribute` / `simpleAttribute` / `createDefine` / `createBinding` with
//!   lazy positionals, action/binder passes, narrow/bind/extend and a
//!   `BindingContext`.
//! - The static draft models (`gts_vm.rs`, `gts_impl_*.rs`) keep their
//!   `View`/`AttrCall` tree and static `parse_*` dispatchers. `json_view`
//!   converts between the two view representations, and `provider` re-uses
//!   `gts_vm::{GtsVariableOptions, GtsUsageOptions, create_variable_config,
//!   SkillContextOptions, SkillContextHost}` for the provider contract.
//! - The GTS transpiler emits JavaScript, not Rust; eventual execution still
//!   needs the GTS/TS front end (or embedded-JS oracle) described in
//!   `GTS_PORT_PLAN.md` §4 to build `View` trees and lazy closure payloads.
//!
//! This directory is a draft and is intentionally NOT wired into
//! `src/port/draft/mod.rs`.
#![allow(dead_code)]
#![allow(non_snake_case)]
#![allow(unused_imports)]

pub mod action_view_model;
pub mod attribute_return;
pub mod execution_context;
pub mod json_view;
pub mod provider;
pub mod simple_view_model;
pub mod typing;
pub mod utilts;
pub mod value;
pub mod view;
pub mod view_model;

// --- index.ts re-exports (snake_case Rust names) ---------------------------

pub use action_view_model::{define_action_view_model, ActionModel};
pub use attribute_return::{attribute_return as AR, AttributePositionalReturnBase};
pub use execution_context::{
    get_current_context, get_current_model_context, get_current_view, ModelConstructionContext,
    RuntimePhase,
};
pub use simple_view_model::{
    create_simple_view_model_from_json_schema, define_simple_view_model,
    define_simple_view_model_default, is_boolean_compatible, extract_object_schema,
    ISimpleViewModel, JsonSchema, SimpleModel, SimpleViewModelOptions,
};
pub use view::{
    clear_view_registry, create_binding, create_define, create_define_with, get_view_for_node,
    BindingAccess, BindingContext, LazyPositionals, NamedAttributesNode, NamedAttributesNodeBuilder,
    SingleAttributeNode, View, ViewKind, ViewVisitor,
};
pub use json_view::{
    attribute_node_from_gts_attr, gts_view_from_named, gts_view_from_view, json_view_from_gts_view,
    named_node_from_gts_view, view_from_gts_view, JsonAttributeNode, JsonNamedAttributesNode,
    JsonNamedAttributesNodeBuilder, JsonView,
};
pub use value::{AttributeValue, IntoAttributeValue};
pub use view_model::{
    create_view_model, define_view_model, extend_view_model, AttributeAction, AttributeBinder,
    AttributeBinderFn, AttributeBlockBuilder, AttributeBlockDefinition, AttributeContext,
    AttributeDefHelper, AttributeDefinition, IViewModel, ModelCtor, RuntimeError,
    SimpleAttributeBinder, SimpleAttributeOptions, ViewModelRuntime,
};

// --- TS-faithful aliases for generated-code style call sites ---------------

pub use execution_context::{
    get_current_context as getCurrentContext, get_current_model_context as getCurrentModelContext,
    get_current_view as getCurrentView,
};
pub use simple_view_model::{
    define_simple_view_model as defineSimpleViewModel,
    create_simple_view_model_from_json_schema as createSimpleViewModelFromJsonSchema,
};
pub use action_view_model::define_action_view_model as defineActionViewModel;
pub use view::{
    create_binding as createBinding, create_define as createDefine,
    get_view_for_node as getViewForNode,
};
pub use view_model::{
    define_view_model as defineViewModel, extend_view_model as extendViewModel,
};

// --- Provider contract r#exports -------------------------------------------

pub use provider::{
    call_snippet, call_snippet_default, define_snippet, get_snippet, has_snippet,
    official_provider_contract, AttributeContract, ProviderClassContract, ProviderClassKind,
    ProviderContract, SnippetContract, UsageContract, VariablesContract,
};

// --- Typing utils namespace ------------------------------------------------

pub use typing as TypingUtils;

/// Convenience namespace matching `export * as TypingUtils` from `index.ts`.
pub mod typing_utils {
    pub use super::typing::*;
    pub use super::utilts::*;
}

/// Convenience prelude for draft VM files that want the core runtime names.
pub mod prelude {
    pub use super::execution_context::{
        get_current_context, get_current_model_context, get_current_view, RuntimePhase,
    };
    pub use super::json_view::{
        gts_view_from_named, gts_view_from_view, named_node_from_gts_view, view_from_gts_view,
        JsonAttributeNode, JsonNamedAttributesNode, JsonView,
    };
    pub use super::provider::{
        call_snippet, define_snippet, official_provider_contract, ProviderContract, UsageContract,
        VariablesContract,
    };
    pub use super::simple_view_model::{
        define_simple_view_model, JsonSchema, SimpleModel, SimpleViewModelOptions,
    };
    pub use super::value::AttributeValue;
    pub use super::view::{
        BindingAccess, BindingContext, NamedAttributesNode, SingleAttributeNode, View,
    };
    pub use super::view_model::{
        define_view_model, AttributeBlockBuilder, AttributeBlockDefinition, AttributeBinder,
        AttributeDefHelper, AttributeDefinition, IViewModel, RuntimeError, SimpleAttributeOptions,
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::port::draft::gts_vm;

    #[derive(Default)]
    struct TestModel {
        values: Vec<String>,
        prefix: String,
    }

    #[test]
    fn parse_and_bind() {
        let vm = define_view_model(
            |args: &[AttributeValue]| {
                let prefix = args
                    .first()
                    .and_then(|value| value.as_str())
                    .unwrap_or("root")
                    .to_string();
                Ok(TestModel {
                    values: Vec::new(),
                    prefix,
                })
            },
            |helper| {
                vec![
                    (
                        "value".to_string(),
                        helper.simple_attribute(
                            SimpleAttributeOptions::default(),
                            |model: &mut TestModel, args: &[AttributeValue]| {
                                let value = args
                                    .first()
                                    .and_then(|value| value.as_str())
                                    .unwrap_or("")
                                    .to_string();
                                model.values.push(format!("{}:{}", model.prefix, value));
                                Ok(())
                            },
                        ),
                    ),
                    (
                        "id".to_string(),
                        helper.attribute(
                            |_model: &mut TestModel, _positionals: &[AttributeValue], _named: &View| {
                                Ok(())
                            },
                            AttributeBinder::function(|_model, positionals, _named| {
                                Ok(positionals
                                    .first()
                                    .cloned()
                                    .unwrap_or(AttributeValue::Null))
                            }),
                        ),
                    ),
                ]
            },
            AttributeValue::Null,
        );

        let view = View::new(NamedAttributesNode::new(vec![
            SingleAttributeNode::with_positionals("value", vec![AttributeValue::from("direct")]),
        ]));
        let model = vm.parse(&view, &[AttributeValue::from("root")]).unwrap();
        assert_eq!(model.values, vec!["root:direct".to_string()]);

        let root = SingleAttributeNode::with_positionals("id", vec![AttributeValue::from(42)])
            .binding(BindingAccess::Public);
        let bindings = createBinding(
            |view: &View| {
                let _ = vm.parse(view, &[])?;
                Ok(())
            },
            root,
        )
        .unwrap();
        assert_eq!(bindings, vec![AttributeValue::from(42)]);
    }

    #[test]
    fn simple_view_recursive_boolean_switch() {
        let schema = JsonSchema::object([
            ("name".to_string(), JsonSchema::string()),
            ("flag".to_string(), JsonSchema::boolean()),
            (
                "foo".to_string(),
                JsonSchema::object([("bar".to_string(), JsonSchema::string())]),
            ),
        ]);
        let vm = defineSimpleViewModel(
            schema,
            SimpleViewModelOptions::new().recursive().boolean_switch(),
        );
        let view = View::new(NamedAttributesNode::new(vec![
            SingleAttributeNode::with_positionals("name", vec![AttributeValue::from("hello")]),
            SingleAttributeNode::with_positionals("flag", vec![]),
            SingleAttributeNode::with_positionals("foo", vec![]).named(
                NamedAttributesNode::new(vec![SingleAttributeNode::with_positionals(
                    "bar",
                    vec![AttributeValue::from("x")],
                )]),
            ),
        ]));
        let model = vm.parse(&view).unwrap();
        assert_eq!(model.get_string("name"), Some("hello"));
        assert_eq!(model.get_bool("flag"), Some(true));
        assert_eq!(
            model.get("foo").unwrap().get("bar").unwrap().as_str(),
            Some("x")
        );
    }

    #[test]
    fn json_bridge_and_provider_contract() {
        let gts_view = gts_vm::View::new(vec![gts_vm::AttrCall {
            name: "character".to_string(),
            positionals: vec![],
            block: gts_vm::View::new(vec![gts_vm::AttrCall {
                name: "id".to_string(),
                positionals: vec![serde_json::json!(1201)],
                block: Default::default(),
                operation: None,
                description_getter: None,
                target_getter: None,
                filter: None,
            }]),
            operation: None,
            description_getter: None,
            target_getter: None,
            filter: None,
        }]);
        let view = view_from_gts_view(&gts_view);
        let contract = official_provider_contract();
        let class = contract.validate_define_view(&view).unwrap();
        assert_eq!(class.name, "character");
        let back = gts_view_from_view(&view);
        assert_eq!(back.attrs[0].name, "character");
        assert_eq!(
            back.attrs[0].block.attrs[0].positionals[0],
            serde_json::json!(1201)
        );
        let json = JsonView::from_view(&view);
        let json2: JsonView =
            serde_json::from_value(serde_json::to_value(&json).unwrap()).unwrap();
        assert_eq!(json, json2);
        assert_eq!(json.to_view().attributes()[0].name, "character");
    }
}
