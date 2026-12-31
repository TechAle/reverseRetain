//! Port of `packages/runtime/src/view_model.ts`.
//!
//! Runtime plumbing for `defineViewModel` / `extendViewModel`:
//! - [`ViewModelRuntime`] holds registered action and binder handlers plus the
//!   model constructor;
//! - [`AttributeDefHelper`] produces [`AttributeDefinition`] entries
//!   (`attribute`, `simple_attribute`), with `required` / `uniqueKey` /
//!   `mergeMeta` metadata and lazy positional evaluation;
//! - [`IViewModel`] is the descriptor (`parse`, `bind`, `narrow`, `extend`);
//! - [`create_define`](crate::port::draft::gts_lang_runtime::view::create_define)
//!   and
//!   [`create_binding`](crate::port::draft::gts_lang_runtime::view::create_binding)
//!   in `view.rs` drive the action and binder passes.
//!
//! This is a generic, runtime-faithful implementation of the TS view-model
//! machinery. The existing static draft models in `gts_vm.rs` /
//! `gts_impl_*.rs` use a plain `View`/`AttrCall` tree with static `parse_*`
//! functions; this runtime can be layered over them via the bridge helpers in
//! `json_view.rs` and the provider contract in `provider.rs`.
//!
//! Rust notes:
//! - `ModelT` is a generic parameter instead of a JS class; there is no
//!   subclassing, so `extend` builds a new runtime over the same Rust model
//!   type with a child constructor and additional attributes.
//! - Positionals and callback results use [`AttributeValue`] (`serde_json`-
//!   compatible for JSON-shaped values, opaque carrier for callbacks/models).

use crate::port::draft::gts_lang_runtime::execution_context::{
    get_current_view_model_execution, run_with_current_view, RuntimePhase,
};
use crate::port::draft::gts_lang_runtime::value::{AttributeValue, IntoAttributeValue};
use crate::port::draft::gts_lang_runtime::view::{
    get_view_for_node, LazyPositionals, View, ViewKind,
};
use crate::port::draft::gts_vm::GtsError;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// Runtime errors thrown by the TS view-model runtime (`throw new Error(...)`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuntimeError {
    /// `No action registered for attribute "${name}" on model "${modelName}"`
    NoActionRegistered { attribute: String, model: String },
    /// Constructor failure.
    Constructor(String),
    /// Provider/contract validation failure.
    InvalidAttribute(String),
    /// Generic message.
    Message(String),
}

impl RuntimeError {
    pub fn message(message: impl Into<String>) -> Self {
        RuntimeError::Message(message.into())
    }
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RuntimeError::NoActionRegistered { attribute, model } => write!(
                f,
                "No action registered for attribute \"{attribute}\" on model \"{model}\""
            ),
            RuntimeError::Constructor(message) => write!(f, "Model constructor failed: {message}"),
            RuntimeError::InvalidAttribute(message) => write!(f, "{message}"),
            RuntimeError::Message(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for RuntimeError {}

impl From<GtsError> for RuntimeError {
    fn from(error: GtsError) -> Self {
        RuntimeError::Message(error.to_string())
    }
}

impl From<RuntimeError> for GtsError {
    fn from(error: RuntimeError) -> Self {
        GtsError::CoreInternal(error.to_string())
    }
}

// ---------------------------------------------------------------------------
// Handler types
// ---------------------------------------------------------------------------

/// Unified lazy handler: `(model, positionals, namedView)`.
pub type LazyAttributeActionOrBinder<M> = Rc<
    dyn Fn(&mut M, &LazyPositionals, &View) -> Result<AttributeValue, RuntimeError>,
>;

/// Action handler after evaluating positionals:
/// `(model, positionals[], namedView)`.
pub type AttributeAction<M> = Rc<
    dyn Fn(&mut M, &[AttributeValue], &View) -> Result<(), RuntimeError>,
>;

/// Binder handler after evaluating positionals:
/// `(model, positionals[], namedView) -> U`.
pub type AttributeBinderFn<M> = Rc<
    dyn Fn(&mut M, &[AttributeValue], &View) -> Result<AttributeValue, RuntimeError>,
>;

/// Simple attribute binder: `(model, positionals[]) -> U`.
pub type SimpleAttributeBinder<M> = Rc<
    dyn Fn(&mut M, &[AttributeValue]) -> Result<AttributeValue, RuntimeError>,
>;

/// Lazy model constructor receiving parse args (`new Ctor(...args)`).
pub type ModelCtor<M> = Rc<dyn Fn(&[AttributeValue]) -> Result<M, RuntimeError>>;

/// `AttributeDefHelper` context: action or binder map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttributeContext {
    Action,
    Binder,
}

/// Binder variants from `helper.attribute(action, binder?)`.
pub enum AttributeBinder<M> {
    /// No binder: lazy noop returning `undefined`/`null`.
    None,
    /// Explicit `(model, positionals[], namedView) -> U` function.
    Function(AttributeBinderFn<M>),
    /// ViewModel used directly as binder: `vm.parse(namedView)`.
    ViewModel(Rc<dyn Fn(&View) -> Result<AttributeValue, RuntimeError>>),
}

impl<M> AttributeBinder<M> {
    pub fn function<F>(f: F) -> Self
    where
        F: Fn(&mut M, &[AttributeValue], &View) -> Result<AttributeValue, RuntimeError>
            + 'static,
    {
        AttributeBinder::Function(Rc::new(f))
    }

    /// `isViewModel(binder)` branch: parses the named view through `vm` and
    /// returns the child model as an opaque binding value.
    pub fn from_view_model<B>(vm: &IViewModel<B>) -> Self
    where
        B: std::any::Any + 'static,
    {
        let vm = vm.clone();
        AttributeBinder::ViewModel(Rc::new(move |named: &View| {
            let model = vm.parse(named, &[])?;
            Ok(AttributeValue::opaque(model))
        }))
    }

    /// Converts any `IntoAttributeValue` result into an opaque/simple binder.
    /// This is a Rust convenience for `AttributeBinder::ViewModel`.
    pub fn from_view_model_value<B>(vm: &IViewModel<B>) -> Self
    where
        B: IntoAttributeValue + 'static,
    {
        let vm = vm.clone();
        AttributeBinder::ViewModel(Rc::new(move |named: &View| {
            let model = vm.parse(named, &[])?;
            Ok(model.into_attribute_value())
        }))
    }
}

impl<M> Default for AttributeBinder<M> {
    fn default() -> Self {
        AttributeBinder::None
    }
}

impl<M> From<()> for AttributeBinder<M> {
    fn from(_: ()) -> Self {
        AttributeBinder::None
    }
}

// ---------------------------------------------------------------------------
// Attribute metadata
// ---------------------------------------------------------------------------

/// `SimpleAttributeOptions` (`required?: true; uniqueKey?: string`).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SimpleAttributeOptions {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub required: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unique_key: Option<String>,
}

impl SimpleAttributeOptions {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }

    pub fn unique_key(mut self, key: impl Into<String>) -> Self {
        self.unique_key = Some(key.into());
        self
    }
}

/// `mergeMeta(meta, subMeta): meta` hook used by provider typing.
pub type MergeMetaFn = Rc<dyn Fn(&AttributeValue, &AttributeValue) -> AttributeValue>;

/// One attribute definition returned by [`AttributeDefHelper::attribute`].
pub struct AttributeDefinition<M> {
    pub required: bool,
    pub unique_key: Option<String>,
    pub merge_meta: Option<MergeMetaFn>,
    pub(crate) action: LazyAttributeActionOrBinder<M>,
    pub(crate) binder: LazyAttributeActionOrBinder<M>,
}

impl<M> AttributeDefinition<M> {
    pub fn required(&self) -> bool {
        self.required
    }

    pub fn unique_key(&self) -> Option<&str> {
        self.unique_key.as_deref()
    }

    pub fn merge_meta(&self, meta: &AttributeValue, sub_meta: &AttributeValue) -> AttributeValue {
        match &self.merge_meta {
            Some(f) => f(meta, sub_meta),
            None => meta.clone(),
        }
    }

    pub fn with_required(mut self) -> Self {
        self.required = true;
        self
    }

    pub fn with_unique_key(mut self, key: impl Into<String>) -> Self {
        self.unique_key = Some(key.into());
        self
    }

    pub fn with_merge_meta<F>(mut self, f: F) -> Self
    where
        F: Fn(&AttributeValue, &AttributeValue) -> AttributeValue + 'static,
    {
        self.merge_meta = Some(Rc::new(f));
        self
    }
}

/// Return value of `modelDefFn(helper)`: named attribute definitions in
/// insertion order (TS `Partial<Record<string, AttributeDefinition>>`).
pub type AttributeBlockDefinition<M> = Vec<(String, AttributeDefinition<M>)>;

/// `AttributeBlockDefinition` with a single `"~meta"` marker (TS interface).
pub type AttributeBlockWithMeta<M> = (AttributeBlockDefinition<M>, AttributeValue);

/// Builder facade for attribute blocks. The plain `Vec` alias above preserves
/// the TS object shape; this builder mirrors the generated provider helpers.
pub struct AttributeBlockBuilder<M> {
    entries: AttributeBlockDefinition<M>,
}

impl<M> Default for AttributeBlockBuilder<M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M> AttributeBlockBuilder<M> {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn insert(mut self, name: impl Into<String>, definition: AttributeDefinition<M>) -> Self {
        let name = name.into();
        if let Some(existing) = self.entries.iter_mut().find(|(key, _)| *key == name) {
            existing.1 = definition;
        } else {
            self.entries.push((name, definition));
        }
        self
    }

    pub fn extend<I>(mut self, entries: I) -> Self
    where
        I: IntoIterator<Item = (String, AttributeDefinition<M>)>,
    {
        for (name, definition) in entries {
            self = self.insert(name, definition);
        }
        self
    }

    pub fn build(self) -> AttributeBlockDefinition<M> {
        self.entries
    }
}

// ---------------------------------------------------------------------------
// ViewModelRuntime
// ---------------------------------------------------------------------------

pub struct ViewModelRuntime<M> {
    actions: RefCell<HashMap<String, LazyAttributeActionOrBinder<M>>>,
    binders: RefCell<HashMap<String, LazyAttributeActionOrBinder<M>>>,
    ctor: ModelCtor<M>,
    model_name: String,
}

impl<M> ViewModelRuntime<M> {
    pub fn new<C>(ctor: C, model_name: impl Into<String>) -> Self
    where
        C: Fn(&[AttributeValue]) -> Result<M, RuntimeError> + 'static,
    {
        Self {
            actions: RefCell::new(HashMap::new()),
            binders: RefCell::new(HashMap::new()),
            ctor: Rc::new(ctor),
            model_name: model_name.into(),
        }
    }

    pub fn model_name(&self) -> &str {
        &self.model_name
    }

    pub fn set_action_or_binder(
        &self,
        context: AttributeContext,
        name: impl Into<String>,
        action: LazyAttributeActionOrBinder<M>,
    ) {
        match context {
            AttributeContext::Action => {
                self.actions.borrow_mut().insert(name.into(), action);
            }
            AttributeContext::Binder => {
                self.binders.borrow_mut().insert(name.into(), action);
            }
        }
    }

    /// `#clone(Ctor)`: copies action and binder maps, replacing the ctor.
    pub(crate) fn clone_with_ctor(&self, ctor: ModelCtor<M>) -> Self {
        Self {
            actions: RefCell::new(self.actions.borrow().clone()),
            binders: RefCell::new(self.binders.borrow().clone()),
            ctor,
            model_name: self.model_name.clone(),
        }
    }

    /// `parse(view, ...args)`.
    pub fn parse(&self, view: &View, args: &[AttributeValue]) -> Result<M, RuntimeError> {
        let ctor = self.ctor.clone();
        let model_name = self.model_name.clone();
        run_with_current_view(view.clone(), || {
            let execution = get_current_view_model_execution();
            let phase = execution
                .as_ref()
                .map(|execution| execution.phase)
                .unwrap_or(RuntimePhase::Action);

            let mut model = (ctor)(args)?;
            let attributes = view.node.attributes.clone();
            for attr_node in attributes.iter() {
                let name = attr_node.name.clone();
                let handler: LazyAttributeActionOrBinder<M> = match phase {
                    RuntimePhase::Action => {
                        let found = self.actions.borrow().get(&name).cloned();
                        match found {
                            Some(action) => action,
                            None => {
                                return Err(RuntimeError::NoActionRegistered {
                                    attribute: name,
                                    model: model_name.clone(),
                                })
                            }
                        }
                    }
                    RuntimePhase::Binder => self
                        .binders
                        .borrow()
                        .get(&name)
                        .cloned()
                        .unwrap_or_else(|| {
                            Rc::new(|_, _positionals, _named| Ok(AttributeValue::Null))
                        }),
                };

                let named = get_view_for_node(attr_node, ViewKind::Named);
                let value = handler(&mut model, &attr_node.positionals, &named)?;
                if attr_node.binding.is_some() {
                    if let Some(binding_ctx) = execution
                        .as_ref()
                        .and_then(|execution| execution.binding_context.as_ref())
                    {
                        binding_ctx.add_binding(value);
                    }
                }
            }
            Ok(model)
        })
    }
}

// ---------------------------------------------------------------------------
// AttributeDefHelper
// ---------------------------------------------------------------------------

/// `AttributeDefHelper<ModelT>`: registers/creates attribute definitions.
pub struct AttributeDefHelper<M> {
    vmr: Rc<ViewModelRuntime<M>>,
}

impl<M: 'static> AttributeDefHelper<M> {
    pub(crate) fn new(vmr: Rc<ViewModelRuntime<M>>) -> Self {
        Self { vmr }
    }

    pub fn runtime(&self) -> &Rc<ViewModelRuntime<M>> {
        &self.vmr
    }

    /// `~assignActions(defResult)`: registers each definition's action and
    /// binder in the runtime maps.
    pub fn assign_actions(&self, def_result: AttributeBlockDefinition<M>) {
        for (name, definition) in def_result {
            self.vmr
                .set_action_or_binder(AttributeContext::Action, name.clone(), definition.action);
            self.vmr
                .set_action_or_binder(AttributeContext::Binder, name, definition.binder);
        }
    }

    /// `helper.attribute(action, binder?)`.
    pub fn attribute<A, B>(&self, action: A, binder: B) -> AttributeDefinition<M>
    where
        A: Fn(&mut M, &[AttributeValue], &View) -> Result<(), RuntimeError> + 'static,
        B: Into<AttributeBinder<M>>,
    {
        let action = Rc::new(action);
        let lazy_action: LazyAttributeActionOrBinder<M> =
            Rc::new(move |model, positionals, named| {
                let positional = positionals();
                action(model, &positional, named)?;
                Ok(AttributeValue::Null)
            });

        let lazy_binder: LazyAttributeActionOrBinder<M> = match binder.into() {
            AttributeBinder::None => Rc::new(|_, _positionals, _named| Ok(AttributeValue::Null)),
            AttributeBinder::Function(binder) => {
                Rc::new(move |model, positionals, named| {
                    let positional = positionals();
                    binder(model, &positional, named)
                })
            }
            AttributeBinder::ViewModel(binder) => {
                // ViewModel binders ignore positionals (TS: `vm.parse(named)`).
                Rc::new(move |_model, _positionals, named| binder(named))
            }
        };

        AttributeDefinition {
            required: false,
            unique_key: None,
            merge_meta: None,
            action: lazy_action,
            binder: lazy_binder,
        }
    }

    /// `helper.simpleAttribute(options?)(action)` without a binder.
    pub fn simple_attribute<A>(
        &self,
        options: SimpleAttributeOptions,
        action: A,
    ) -> AttributeDefinition<M>
    where
        A: Fn(&mut M, &[AttributeValue]) -> Result<(), RuntimeError> + 'static,
    {
        let definition = {
            let action = Rc::new(action);
            self.attribute(
                move |model: &mut M, positionals: &[AttributeValue], _named: &View| {
                    action(model, positionals)
                },
                AttributeBinder::None,
            )
        };
        AttributeDefinition {
            required: options.required,
            unique_key: options.unique_key,
            ..definition
        }
    }

    /// `helper.simpleAttribute(options?)(action, binder)`.
    pub fn simple_attribute_with_binder<A, B>(
        &self,
        options: SimpleAttributeOptions,
        action: A,
        binder: B,
    ) -> AttributeDefinition<M>
    where
        A: Fn(&mut M, &[AttributeValue]) -> Result<(), RuntimeError> + 'static,
        B: Fn(&mut M, &[AttributeValue]) -> Result<AttributeValue, RuntimeError> + 'static,
    {
        let definition = {
            let action = Rc::new(action);
            let binder = Rc::new(binder);
            let binder_fn: AttributeBinderFn<M> =
                Rc::new(move |model, positionals, _named| binder(model, positionals));
            self.attribute(
                move |model: &mut M, positionals: &[AttributeValue], _named: &View| {
                    action(model, positionals)
                },
                AttributeBinder::Function(binder_fn),
            )
        };
        AttributeDefinition {
            required: options.required,
            unique_key: options.unique_key,
            ..definition
        }
    }

    /// `simpleAttribute()` with default options and no binder.
    pub fn simple_attribute_default<A>(&self, action: A) -> AttributeDefinition<M>
    where
        A: Fn(&mut M, &[AttributeValue]) -> Result<(), RuntimeError> + 'static,
    {
        self.simple_attribute(SimpleAttributeOptions::default(), action)
    }
}

// ---------------------------------------------------------------------------
// IViewModel descriptor
// ---------------------------------------------------------------------------

/// `IViewModel<ModelT, BlockDef, CtorArgs>` runtime descriptor.
pub struct IViewModel<M> {
    pub runtime: Rc<ViewModelRuntime<M>>,
    /// Runtime copy of the narrowing/base meta (`~meta`); TS narrow only
    /// changes the type-level meta, but keeping it is useful for providers.
    pub meta: AttributeValue,
}

impl<M> Clone for IViewModel<M> {
    fn clone(&self) -> Self {
        Self {
            runtime: self.runtime.clone(),
            meta: self.meta.clone(),
        }
    }
}

impl<M: 'static> IViewModel<M> {
    /// `VM.parse(view, ...args)`.
    pub fn parse(&self, view: &View, args: &[AttributeValue]) -> Result<M, RuntimeError> {
        self.runtime.parse(view, args)
    }

    /// `VM.parse(view)` with no constructor args.
    pub fn parse_no_args(&self, view: &View) -> Result<M, RuntimeError> {
        self.parse(view, &[])
    }

    /// `VM.bind(...args)`: creates a rebound view model whose constructor
    /// always receives `args`, ignoring parse-time args (TS `ReboundCtor`).
    pub fn bind(&self, args: Vec<AttributeValue>) -> Self {
        let parent_ctor = self.runtime.ctor.clone();
        let bound_args = args;
        let ctor: ModelCtor<M> = Rc::new(move |_parse_args: &[AttributeValue]| {
            (parent_ctor)(&bound_args)
        });
        Self {
            runtime: Rc::new(self.runtime.clone_with_ctor(ctor)),
            meta: self.meta.clone(),
        }
    }

    /// `VM.narrow(newMeta)`: in TS this returns the same VM; Rust stores the
    /// meta so provider introspection can observe narrowing.
    pub fn narrow(&self, new_meta: AttributeValue) -> Self {
        Self {
            runtime: self.runtime.clone(),
            meta: new_meta,
        }
    }

    /// `VM.extend(Ctor, modelDefFn)`: clones actions/binders, installs the
    /// child constructor and registers the child attribute definitions.
    pub fn extend<C, F>(&self, child_ctor: C, model_def_fn: F) -> Self
    where
        C: Fn(&[AttributeValue]) -> Result<M, RuntimeError> + 'static,
        F: FnOnce(&AttributeDefHelper<M>) -> AttributeBlockDefinition<M>,
    {
        let ctor: ModelCtor<M> = Rc::new(child_ctor);
        let new_runtime = Rc::new(self.runtime.clone_with_ctor(ctor));
        let helper = AttributeDefHelper::new(new_runtime.clone());
        let defs = model_def_fn(&helper);
        helper.assign_actions(defs);
        Self {
            runtime: new_runtime,
            meta: self.meta.clone(),
        }
    }

    pub fn model_name(&self) -> &str {
        self.runtime.model_name()
    }
}

// ---------------------------------------------------------------------------
// createViewModel / defineViewModel / extendViewModel
// ---------------------------------------------------------------------------

/// `createViewModel(vmr)`.
pub fn create_view_model<M>(runtime: Rc<ViewModelRuntime<M>>, init_meta: AttributeValue) -> IViewModel<M> {
    IViewModel {
        runtime,
        meta: init_meta,
    }
}

/// `defineViewModel(Ctor, modelDefFn, initMeta?)`.
///
/// The Rust constructor takes the positional arguments passed to `parse`:
/// `ctor(&args) -> Result<M, RuntimeError>`. Use `|_| Ok(Model::default())`
/// for constructors that ignore args.
pub fn define_view_model<M, C, F>(
    ctor: C,
    model_def_fn: F,
    init_meta: AttributeValue,
) -> IViewModel<M>
where
    M: 'static,
    C: Fn(&[AttributeValue]) -> Result<M, RuntimeError> + 'static,
    F: FnOnce(&AttributeDefHelper<M>) -> AttributeBlockDefinition<M>,
{
    let runtime = Rc::new(ViewModelRuntime::new(ctor, std::any::type_name::<M>()));
    let helper = AttributeDefHelper::new(runtime.clone());
    let defs = model_def_fn(&helper);
    helper.assign_actions(defs);
    create_view_model(runtime, init_meta)
}

/// `extendViewModel(baseViewModel, Ctor, modelDefFn)`.
pub fn extend_view_model<M, C, F>(
    base_view_model: &IViewModel<M>,
    ctor: C,
    model_def_fn: F,
) -> IViewModel<M>
where
    M: 'static,
    C: Fn(&[AttributeValue]) -> Result<M, RuntimeError> + 'static,
    F: FnOnce(&AttributeDefHelper<M>) -> AttributeBlockDefinition<M>,
{
    base_view_model.extend(ctor, model_def_fn)
}
