//! Port of `packages/runtime/src/action_view_model.ts`.
//!
//! `ActionModel<Fn>` carries a single `action` payload and
//! `defineActionViewModel()` defines a view model whose only attribute is the
//! direct `~action` attribute assigning `model.action`.

use crate::port::draft::gts_lang_runtime::value::AttributeValue;
use crate::port::draft::gts_lang_runtime::view_model::{
    define_view_model, AttributeBlockDefinition, AttributeDefinition, IViewModel, RuntimeError,
};

/// In TS `action!: Fn` where `Fn extends (fnArg: any) => void` is any callable.
/// In Rust callbacks are carried as [`AttributeValue`] (typically
/// `AttributeValue::Opaque(Rc<dyn Any>)` holding an `Rc<dyn Fn(...)>`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ActionModel {
    pub action: AttributeValue,
}

impl ActionModel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn action(&self) -> &AttributeValue {
        &self.action
    }

    pub fn set_action(&mut self, action: AttributeValue) {
        self.action = action;
    }
}

/// `defineActionViewModel()`: view model whose only attribute is `~action`.
///
/// The `~action` positional is assigned directly to `ActionModel.action`; the
/// binder is the default noop and the initial meta is `null` (TS
/// `null as InitMeta`).
pub fn define_action_view_model() -> IViewModel<ActionModel> {
    define_view_model(
        |_args: &[AttributeValue]| Ok(ActionModel::new()),
        |helper| {
            let action: AttributeDefinition<ActionModel> = helper.attribute(
                |model: &mut ActionModel,
                 positionals: &[AttributeValue],
                 _named: &crate::port::draft::gts_lang_runtime::view::View| {
                    let action_arg = positionals
                        .first()
                        .cloned()
                        .unwrap_or(AttributeValue::Null);
                    model.action = action_arg;
                    Ok(())
                },
                (),
            );
            let defs: AttributeBlockDefinition<ActionModel> =
                vec![("~action".to_string(), action)];
            defs
        },
        AttributeValue::Null,
    )
}

/// Helper mirroring the internal TS `VM = defineActionViewModel<...>()` and
/// `Operation<Meta> = (arg: { meta: Meta }) => void` call-shape.
pub type ActionOperation = std::rc::Rc<dyn Fn(&AttributeValue)>;

/// Wraps a callback as an opaque value assignable to `~action`.
pub fn action_value<F>(f: F) -> AttributeValue
where
    F: Fn(&AttributeValue) + 'static,
{
    AttributeValue::opaque(std::rc::Rc::new(f))
}

/// Convenience parse helper returning the `action` payload.
pub fn parse_action(
    vm: &IViewModel<ActionModel>,
    view: &crate::port::draft::gts_lang_runtime::view::View,
) -> Result<AttributeValue, RuntimeError> {
    Ok(vm.parse(view, &[])?.action)
}
