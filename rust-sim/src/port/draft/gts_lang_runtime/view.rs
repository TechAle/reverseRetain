//! Port of `packages/runtime/src/view.ts`.
//!
//! Defines the attribute-node tree produced by the GTS transpiler
//! ([`SingleAttributeNode`] / [`NamedAttributesNode`] / [`View`]), the
//! [`BindingContext`] collector, the per-node view cache equivalent to the
//! TypeScript `WeakMap<SingleAttributeNode, RegisteredViews>`, and the
//! `createDefine` / `createBinding` entry points.
//!
//! Differences from TS:
//! - Nodes are identified by a unique numeric `id` rather than JS object
//!   identity, because Rust values are cloned by value. Clones keep the same
//!   `id` and share the same lazy `positionals` closure, so the cached
//!   root/named views stay stable across the binder and action passes.
//! - Attribute names are strings (`AttributeName = String`); symbol-keyed
//!   attributes are not used by the GTS transpiler.
//! - Positionals are lazy `Rc<dyn Fn() -> Vec<AttributeValue>>` matching the
//!   generated `positionals: () => [...]` closures. The runtime does not
//!   evaluate them until an action/binder actually calls them.

use crate::port::draft::gts_lang_runtime::execution_context::{
    run_in_view_model_execution, RuntimePhase, ViewModelExecution,
};
use crate::port::draft::gts_lang_runtime::value::AttributeValue;
use crate::port::draft::gts_lang_runtime::view_model::RuntimeError;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

/// TS `AttributeName = string | symbol`; GTS only emits string attribute names.
pub type AttributeName = String;

/// Lazily evaluated positional arguments of one attribute node.
pub type LazyPositionals = Rc<dyn Fn() -> Vec<AttributeValue>>;

/// TS `binding?: "public" | "private"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BindingAccess {
    Public,
    Private,
}

static NEXT_NODE_ID: AtomicU64 = AtomicU64::new(1);

fn next_node_id() -> u64 {
    NEXT_NODE_ID.fetch_add(1, Ordering::Relaxed)
}

/// TS `SingleAttributeNode`.
#[derive(Clone)]
pub struct SingleAttributeNode {
    /// Stable identity for the view cache (JS object identity equivalent).
    pub id: u64,
    pub name: AttributeName,
    /// Lazy evaluation: only evaluate positional expressions when traversing.
    pub positionals: LazyPositionals,
    pub named: Option<NamedAttributesNode>,
    /// Marks this attribute as a binding export candidate.
    pub binding: Option<BindingAccess>,
}

impl fmt::Debug for SingleAttributeNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SingleAttributeNode")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("named", &self.named)
            .field("binding", &self.binding)
            .finish()
    }
}

impl SingleAttributeNode {
    /// Creates a node with a lazy positionals closure.
    pub fn new<F>(name: impl Into<AttributeName>, positionals: F) -> Self
    where
        F: Fn() -> Vec<AttributeValue> + 'static,
    {
        Self {
            id: next_node_id(),
            name: name.into(),
            positionals: Rc::new(positionals),
            named: None,
            binding: None,
        }
    }

    /// Creates a node whose positionals are already-evaluated values.
    pub fn with_positionals(
        name: impl Into<AttributeName>,
        positionals: Vec<AttributeValue>,
    ) -> Self {
        Self::new(name, move || positionals.clone())
    }

    /// Creates a node with a single positional value.
    pub fn with_positional(
        name: impl Into<AttributeName>,
        positional: impl Into<AttributeValue>,
    ) -> Self {
        Self::with_positionals(name, vec![positional.into()])
    }

    pub fn named(mut self, named: NamedAttributesNode) -> Self {
        self.named = Some(named);
        self
    }

    pub fn binding(mut self, binding: BindingAccess) -> Self {
        self.binding = Some(binding);
        self
    }

    /// Evaluates the lazy positionals (TS `node.positionals()`).
    pub fn eval_positionals(&self) -> Vec<AttributeValue> {
        (self.positionals)()
    }

    pub fn name(&self) -> &str {
        &self.name
    }
}

/// TS `NamedAttributesNode` (`{ attributes: SingleAttributeNode[] }`).
#[derive(Clone, Debug, Default)]
pub struct NamedAttributesNode {
    pub attributes: Vec<SingleAttributeNode>,
}

impl NamedAttributesNode {
    pub fn new(attributes: Vec<SingleAttributeNode>) -> Self {
        Self { attributes }
    }

    pub fn empty() -> Self {
        Self {
            attributes: Vec::new(),
        }
    }

    /// Creates a builder for a named attributes block.
    pub fn builder() -> NamedAttributesNodeBuilder {
        NamedAttributesNodeBuilder {
            attributes: Vec::new(),
        }
    }

    pub fn iter(&self) -> std::slice::Iter<'_, SingleAttributeNode> {
        self.attributes.iter()
    }

    pub fn find(&self, name: &str) -> Option<&SingleAttributeNode> {
        self.attributes.iter().find(|attr| attr.name == name)
    }

    pub fn contains(&self, name: &str) -> bool {
        self.find(name).is_some()
    }

    pub fn positionals(&self, name: &str) -> Vec<AttributeValue> {
        self.find(name)
            .map(SingleAttributeNode::eval_positionals)
            .unwrap_or_default()
    }
}

/// Attribute-block builder mirroring the `{ attributes: [...] }` shape.
#[derive(Clone, Debug, Default)]
pub struct NamedAttributesNodeBuilder {
    attributes: Vec<SingleAttributeNode>,
}

impl NamedAttributesNodeBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn attr(mut self, node: SingleAttributeNode) -> Self {
        self.attributes.push(node);
        self
    }

    pub fn attr_with(
        mut self,
        name: impl Into<AttributeName>,
        positionals: Vec<AttributeValue>,
    ) -> Self {
        self.attributes
            .push(SingleAttributeNode::with_positionals(name, positionals));
        self
    }

    pub fn extend<I>(mut self, nodes: I) -> Self
    where
        I: IntoIterator<Item = SingleAttributeNode>,
    {
        self.attributes.extend(nodes);
        self
    }

    pub fn build(self) -> NamedAttributesNode {
        NamedAttributesNode::new(self.attributes)
    }
}

/// TS `View<BlockDef>` wrapping a named attributes node.
#[derive(Clone)]
pub struct View {
    /// TS `view["~node"]`.
    pub node: Rc<NamedAttributesNode>,
}

impl fmt::Debug for View {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("View").field("node", &self.node).finish()
    }
}

impl View {
    pub fn new(node: NamedAttributesNode) -> Self {
        Self {
            node: Rc::new(node),
        }
    }

    pub fn from_attributes(attributes: Vec<SingleAttributeNode>) -> Self {
        Self::new(NamedAttributesNode::new(attributes))
    }

    /// Accessor for `view["~node"].attributes`.
    pub fn attributes(&self) -> &[SingleAttributeNode] {
        &self.node.attributes
    }

    pub fn node(&self) -> &NamedAttributesNode {
        &self.node
    }

    /// TS object identity (`viewA === viewB`) used by the weak-map view cache.
    pub fn ptr_eq(&self, other: &View) -> bool {
        Rc::ptr_eq(&self.node, &other.node)
    }
}

/// TS `BindingContext`: collects binder results during the binder pass.
#[derive(Clone, Debug, Default)]
pub struct BindingContext {
    bindings: Rc<RefCell<Vec<AttributeValue>>>,
}

impl BindingContext {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_binding(&self, value: AttributeValue) {
        self.bindings.borrow_mut().push(value);
    }

    pub fn get_bindings(&self) -> Vec<AttributeValue> {
        self.bindings.borrow().clone()
    }

    pub fn len(&self) -> usize {
        self.bindings.borrow().len()
    }

    pub fn is_empty(&self) -> bool {
        self.bindings.borrow().is_empty()
    }
}

/// TS `kind: "root" | "named"` argument of `getViewForNode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ViewKind {
    Root,
    Named,
}

#[derive(Clone, Default)]
struct RegisteredViews {
    root: Option<View>,
    named: Option<View>,
}

thread_local! {
    /// Equivalent of the WeakMap keyed by `SingleAttributeNode` (keyed here by
    /// the node's stable `id`).
    static VIEW_REGISTRY: RefCell<HashMap<u64, RegisteredViews>> =
        RefCell::new(HashMap::new());
}

/// `getViewForNode(node, kind)`: returns a stable cached wrapper view for the
/// root attribute (`{ attributes: [node] }`) or the node's named block
/// (`node.named ?? { attributes: [] }`).
pub fn get_view_for_node(node: &SingleAttributeNode, kind: ViewKind) -> View {
    if let Some(view) = VIEW_REGISTRY.with(|registry| {
        registry
            .borrow()
            .get(&node.id)
            .and_then(|registered| match kind {
                ViewKind::Root => registered.root.clone(),
                ViewKind::Named => registered.named.clone(),
            })
    }) {
        return view;
    }

    let view = match kind {
        ViewKind::Root => View::new(NamedAttributesNode::new(vec![node.clone()])),
        ViewKind::Named => View::new(
            node.named
                .clone()
                .unwrap_or_else(NamedAttributesNode::empty),
        ),
    };

    VIEW_REGISTRY.with(|registry| {
        let mut registry = registry.borrow_mut();
        let registered = registry.entry(node.id).or_default();
        match kind {
            ViewKind::Root => registered.root = Some(view.clone()),
            ViewKind::Named => registered.named = Some(view.clone()),
        }
    });
    view
}

/// Clears the cached node views (useful for tests/loaders; TS WeakMap entries
/// are garbage-collected naturally).
pub fn clear_view_registry() {
    VIEW_REGISTRY.with(|registry| registry.borrow_mut().clear());
}

/// Visitor interface over the attribute-node tree.
///
/// The default methods provide a pre-order traversal. Implementors can
/// override `visit_attr` to inspect nodes and optionally recurse through
/// [`walk_attr_named`].
pub trait ViewVisitor {
    type Output;

    fn visit_attr(&mut self, node: &SingleAttributeNode) -> Self::Output;

    fn visit_named(&mut self, node: &NamedAttributesNode) -> Self::Output {
        for attr in node.iter() {
            let _ = self.visit_attr(attr);
        }
        self.finish()
    }

    fn visit_view(&mut self, view: &View) -> Self::Output {
        self.visit_named(view.node())
    }

    fn finish(&mut self) -> Self::Output;

    /// Pre-order traversal: visits `node` then, if it has a named block, its
    /// children. Returns the node's visit output.
    fn walk_node(&mut self, node: &SingleAttributeNode) -> Self::Output
    where
        Self::Output: Clone,
    {
        let output = self.visit_attr(node);
        if let Some(named) = &node.named {
            for child in named.iter() {
                let _ = self.visit_attr(child);
            }
        }
        output
    }
}

/// `createDefine(rootVM, node)`.
///
/// Runs `root_parse` with a fresh action-phase execution context; see
/// [`create_define_with`] to keep the constructed root model.
pub fn create_define<F>(root_parse: F, node: SingleAttributeNode) -> Result<(), RuntimeError>
where
    F: FnOnce(&View) -> Result<(), RuntimeError>,
{
    let view = get_view_for_node(&node, ViewKind::Root);
    run_in_view_model_execution(ViewModelExecution::new_action(), || {
        root_parse(&view)
    })
}

/// Like [`create_define`], but returns whatever the root parser returns (for
/// example the root `Model`).
pub fn create_define_with<T, F>(
    root_parse: F,
    node: SingleAttributeNode,
) -> Result<T, RuntimeError>
where
    F: FnOnce(&View) -> Result<T, RuntimeError>,
{
    let view = get_view_for_node(&node, ViewKind::Root);
    run_in_view_model_execution(ViewModelExecution::new_action(), || {
        root_parse(&view)
    })
}

/// `createBinding(rootVM, node)`: runs the root parser in the binder phase
/// with a `BindingContext` and returns the collected binding values.
pub fn create_binding<F>(
    root_parse: F,
    node: SingleAttributeNode,
) -> Result<Vec<AttributeValue>, RuntimeError>
where
    F: FnOnce(&View) -> Result<(), RuntimeError>,
{
    let view = get_view_for_node(&node, ViewKind::Root);
    let binding_ctx = BindingContext::new();
    run_in_view_model_execution(
        ViewModelExecution {
            phase: RuntimePhase::Binder,
            binding_context: Some(binding_ctx.clone()),
        },
        || root_parse(&view),
    )?;
    Ok(binding_ctx.get_bindings())
}
