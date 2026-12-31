//! Port of `packages/transpiler/src/transform/gts.ts`.
//!
//! The original visitor rewrites the ESTree AST into JavaScript that calls
//! `createDefine(rootVM, node)` and `createBinding(rootVM, node)`. Since the
//! Rust runtime executes a static VM tree instead of JS closures, here we emit
//! an explicit, serializable intermediate representation:
//!
//! * each `define ... { ... }` becomes a [`TransformedAttribute`] tree with
//!   `name`, `positionals`, optional `named` children and binding metadata;
//! * a `GTSDirectFunction` becomes a synthetic `~action` attribute whose single
//!   positional is an arrow function `(__gts_fnArg) => { ... }` (matching the
//!   `commonGtsVisitor.GTSDirectFunction` output in gts.ts);
//! * `:expr` / `:{...}` in attribute position becomes an arrow function taking
//!   `__gts_fnArg`, and `:name` inside shortcut context becomes
//!   `__gts_fnArg.name` (matching `GTSShortcutFunctionExpression` and
//!   `GTSShortcutArgumentExpression`);
//! * positional attributes that are bare lowercase identifiers (`hydro`,
//!   `endPhase`, `sword`, ...) become string literals, matching
//!   `GTSPositionalAttributeList`;
//! * `as private Name` / `as Name` externalize bindings as
//!   `ExternalizedBinding { binding_name, export }`; `protected` is rejected
//!   with the same error message as gts.ts.
//!
//! Non-define module statements are transformed recursively and preserved in
//! `TransformedProgram.items` so a loader can evaluate top-level constants
//! (`customEvent`, `$.union(...)`, arrays, helper functions) before/alongside
//! registering definitions.

use crate::port::draft::gts_transpiler::config::{
    DEFAULT_PROVIDER_IMPORT_SOURCE, DEFAULT_RUNTIME_IMPORT_SOURCE,
};
use crate::port::draft::gts_transpiler::types::*;
use serde::{Deserialize, Serialize};

pub const ACTION_ATTRIBUTE_NAME: &str = "~action";
pub const FN_ARG_NAME: &str = "__gts_fnArg";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TranspileOption {
    pub runtime_import_source: Option<String>,
    pub provider_import_source: Option<String>,
}

impl TranspileOption {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn runtime_import_source(&self) -> &str {
        self.runtime_import_source
            .as_deref()
            .unwrap_or(DEFAULT_RUNTIME_IMPORT_SOURCE)
    }
    pub fn provider_import_source(&self) -> &str {
        self.provider_import_source
            .as_deref()
            .unwrap_or(DEFAULT_PROVIDER_IMPORT_SOURCE)
    }
}

pub fn gts_to_ir(
    program: &Program,
    option: &TranspileOption,
) -> Result<TransformedProgram, TranspileError> {
    let mut items = Vec::new();
    let mut all_bindings: Vec<ExternalizedBinding> = Vec::new();
    let mut define_count = 0usize;

    for stmt in &program.body {
        match &stmt.kind {
            StatementKind::Define(def) => {
                let id = define_count;
                define_count += 1;
                let mut bindings = Vec::new();
                let root = transform_named_attribute(&def.body, &mut bindings)?;
                all_bindings.extend(bindings.iter().cloned());
                items.push(TransformedItem::Define {
                    id,
                    root,
                    bindings,
                });
            }
            _ => items.push(TransformedItem::Statement(transform_stmt(stmt)?)),
        }
    }

    Ok(TransformedProgram {
        runtime_import_source: option.runtime_import_source().to_string(),
        provider_import_source: option.provider_import_source().to_string(),
        bindings: all_bindings,
        items,
        define_count,
    })
}

pub fn gts_to_json(
    program: &Program,
    option: &TranspileOption,
) -> Result<String, TranspileError> {
    let ir = gts_to_ir(program, option)?;
    serde_json::to_string(&ir)
        .map_err(|e| TranspileError::new(format!("Failed to serialize GTS IR: {e}"), None))
}

pub fn gts_to_json_pretty(
    program: &Program,
    option: &TranspileOption,
) -> Result<String, TranspileError> {
    let ir = gts_to_ir(program, option)?;
    serde_json::to_string_pretty(&ir)
        .map_err(|e| TranspileError::new(format!("Failed to serialize GTS IR: {e}"), None))
}

fn transform_named_attribute(
    def: &GtsNamedAttributeDefinition,
    bindings: &mut Vec<ExternalizedBinding>,
) -> Result<TransformedAttribute, TranspileError> {
    let name = def.name.string_value();
    let mut positionals = Vec::new();
    for expr in &def.body.positional_attributes.attributes {
        positionals.push(transform_positional_expression(expr)?);
    }

    let mut named = None;
    if let Some(block) = &def.body.named_attributes {
        let mut attrs = Vec::new();
        for child in &block.attributes {
            attrs.push(transform_named_attribute(child, bindings)?);
        }
        if let Some(direct) = &block.direct_action {
            attrs.push(transform_direct_action(direct)?);
        }
        named = Some(attrs);
    }

    let mut binding = None;
    if let Some(binding_name) = &def.binding_name {
        if def.binding_access_modifier == Some(BindingAccessModifier::Protected) {
            return Err(TranspileError::at(
                "Protected bindings are not supported in this context.",
                def.span,
            ));
        }
        let export = def.binding_access_modifier != Some(BindingAccessModifier::Private);
        bindings.push(ExternalizedBinding {
            binding_name: binding_name.clone(),
            export,
        });
        binding = Some(if export {
            BindingAccess::Public
        } else {
            BindingAccess::Private
        });
    }

    Ok(TransformedAttribute {
        name,
        positionals,
        named,
        binding,
        span: def.span,
    })
}

/// Positional attribute expressions: bare identifiers starting with a
/// lowercase letter or underscore are converted to string literals, matching
/// `GTSPositionalAttributeList` in `transform/gts.ts`.
fn transform_positional_expression(expr: &Expression) -> Result<Expression, TranspileError> {
    if let ExpressionKind::Identifier(id) = &expr.kind {
        if id.name
            .chars()
            .next()
            .map(|c| c.is_ascii_lowercase() || c == '_')
            .unwrap_or(false)
        {
            return Ok(Expression::new(
                ExpressionKind::Literal(Literal {
                    value: LiteralValue::String(id.name.clone()),
                    raw: None,
                    span: expr.span,
                }),
                expr.span,
            ));
        }
    }
    transform_expr(expr)
}

fn transform_direct_action(direct: &GtsDirectFunction) -> Result<TransformedAttribute, TranspileError> {
    let fn_arg = Identifier::new(FN_ARG_NAME, direct.span);
    let mut body = Vec::new();
    for stmt in &direct.body {
        body.push(transform_stmt(stmt)?);
    }
    let block = BlockStatement {
        body,
        span: direct.span,
    };
    let arrow = ArrowFunctionExpression {
        params: vec![Pattern::new(
            PatternKind::Identifier(fn_arg),
            direct.span,
        )],
        body: ArrowBody::Block(block),
        expression: false,
        is_async: false,
        return_type: None,
        type_parameters: Vec::new(),
        span: direct.span,
    };
    let expr = Expression::new(
        ExpressionKind::Arrow(arrow),
        direct.span,
    );
    Ok(TransformedAttribute {
        name: ACTION_ATTRIBUTE_NAME.to_string(),
        positionals: vec![expr],
        named: None,
        binding: None,
        span: direct.span,
    })
}

fn transform_block(block: &BlockStatement) -> Result<BlockStatement, TranspileError> {
    let mut body = Vec::new();
    for stmt in &block.body {
        body.push(transform_stmt(stmt)?);
    }
    Ok(BlockStatement {
        body,
        span: block.span,
    })
}

fn transform_stmt(stmt: &Statement) -> Result<Statement, TranspileError> {
    let span = stmt.span;
    let kind = match &stmt.kind {
        StatementKind::Empty => StatementKind::Empty,
        StatementKind::Expression(expr) => {
            StatementKind::Expression(transform_expr(expr)?)
        }
        StatementKind::Block(block) => StatementKind::Block(transform_block(block)?),
        StatementKind::VariableDeclaration {
            kind,
            declarations,
            declare,
        } => {
            let mut new_decls = Vec::new();
            for decl in declarations {
                new_decls.push(VariableDeclarator {
                    id: transform_pattern(&decl.id)?,
                    init: match &decl.init {
                        Some(e) => Some(transform_expr(e)?),
                        None => None,
                    },
                    definite: decl.definite,
                    span: decl.span,
                });
            }
            StatementKind::VariableDeclaration {
                kind: *kind,
                declarations: new_decls,
                declare: *declare,
            }
        }
        StatementKind::FunctionDeclaration(func) => {
            StatementKind::FunctionDeclaration(transform_function(func)?)
        }
        StatementKind::ClassDeclaration(class) => {
            StatementKind::ClassDeclaration(transform_class(class)?)
        }
        StatementKind::If {
            test,
            consequent,
            alternate,
        } => StatementKind::If {
            test: transform_expr(test)?,
            consequent: Box::new(transform_stmt(consequent)?),
            alternate: match alternate {
                Some(alt) => Some(Box::new(transform_stmt(alt)?)),
                None => None,
            },
        },
        StatementKind::For {
            init,
            test,
            update,
            body,
        } => StatementKind::For {
            init: match init {
                Some(init) => Some(transform_for_init(init)?),
                None => None,
            },
            test: match test {
                Some(t) => Some(transform_expr(t)?),
                None => None,
            },
            update: match update {
                Some(u) => Some(transform_expr(u)?),
                None => None,
            },
            body: Box::new(transform_stmt(body)?),
        },
        StatementKind::ForIn { left, right, body } => StatementKind::ForIn {
            left: transform_for_init(left)?,
            right: transform_expr(right)?,
            body: Box::new(transform_stmt(body)?),
        },
        StatementKind::ForOf {
            left,
            right,
            body,
            is_await,
        } => StatementKind::ForOf {
            left: transform_for_init(left)?,
            right: transform_expr(right)?,
            body: Box::new(transform_stmt(body)?),
            is_await: *is_await,
        },
        StatementKind::While { test, body } => StatementKind::While {
            test: transform_expr(test)?,
            body: Box::new(transform_stmt(body)?),
        },
        StatementKind::DoWhile { body, test } => StatementKind::DoWhile {
            body: Box::new(transform_stmt(body)?),
            test: transform_expr(test)?,
        },
        StatementKind::Switch {
            discriminant,
            cases,
        } => {
            let mut new_cases = Vec::new();
            for case in cases {
                let mut consequent = Vec::new();
                for s in &case.consequent {
                    consequent.push(transform_stmt(s)?);
                }
                new_cases.push(SwitchCase {
                    test: match &case.test {
                        Some(t) => Some(transform_expr(t)?),
                        None => None,
                    },
                    consequent,
                    span: case.span,
                });
            }
            StatementKind::Switch {
                discriminant: transform_expr(discriminant)?,
                cases: new_cases,
            }
        }
        StatementKind::Return(arg) => StatementKind::Return(match arg {
            Some(e) => Some(transform_expr(e)?),
            None => None,
        }),
        StatementKind::Throw(expr) => StatementKind::Throw(transform_expr(expr)?),
        StatementKind::Try {
            block,
            handler,
            finalizer,
        } => StatementKind::Try {
            block: transform_block(block)?,
            handler: match handler {
                Some(h) => Some(CatchClause {
                    param: match &h.param {
                        Some(p) => Some(transform_pattern(p)?),
                        None => None,
                    },
                    body: transform_block(&h.body)?,
                    span: h.span,
                }),
                None => None,
            },
            finalizer: match finalizer {
                Some(f) => Some(transform_block(f)?),
                None => None,
            },
        },
        StatementKind::Break(label) => StatementKind::Break(label.clone()),
        StatementKind::Continue(label) => StatementKind::Continue(label.clone()),
        StatementKind::Labeled { label, body } => StatementKind::Labeled {
            label: label.clone(),
            body: Box::new(transform_stmt(body)?),
        },
        StatementKind::Debugger => StatementKind::Debugger,
        StatementKind::With { object, body } => StatementKind::With {
            object: transform_expr(object)?,
            body: Box::new(transform_stmt(body)?),
        },
        StatementKind::Import(import) => StatementKind::Import(import.clone()),
        StatementKind::ExportNamed(export) => {
            let mut new_export = export.clone();
            if let Some(decl) = &export.declaration {
                new_export.declaration = Some(Box::new(transform_stmt(decl)?));
            }
            StatementKind::ExportNamed(new_export)
        }
        StatementKind::ExportDefault(export) => {
            let decl = match &export.declaration {
                ExportDefaultDeclarationKind::Declaration(stmt) => {
                    ExportDefaultDeclarationKind::Declaration(Box::new(transform_stmt(stmt)?))
                }
                ExportDefaultDeclarationKind::Expression(expr) => {
                    ExportDefaultDeclarationKind::Expression(transform_expr(expr)?)
                }
            };
            StatementKind::ExportDefault(ExportDefaultDeclaration {
                declaration: decl,
                export_kind: export.export_kind,
                span: export.span,
            })
        }
        StatementKind::ExportAll(export) => StatementKind::ExportAll(export.clone()),
        StatementKind::Define(def) => {
            // A define statement is only legal at top level; if one appears in
            // a nested statement position we still transform its root so the
            // AST remains inspectable.
            let mut bindings = Vec::new();
            let root = transform_named_attribute(&def.body, &mut bindings)?;
            return Err(TranspileError::at(
                format!(
                    "Nested define statement cannot be lowered to IR (attribute '{}' has {} bindings)",
                    root.name,
                    bindings.len()
                ),
                def.span,
            ));
        }
        StatementKind::TsTypeAlias(t) => StatementKind::TsTypeAlias(t.clone()),
        StatementKind::TsInterface(i) => StatementKind::TsInterface(i.clone()),
        StatementKind::TsEnum(e) => StatementKind::TsEnum(e.clone()),
        StatementKind::TsModule(m) => {
            let mut body = Vec::new();
            for s in &m.body {
                body.push(transform_stmt(s)?);
            }
            StatementKind::TsModule(TsModuleDeclaration {
                id: m.id.clone(),
                body,
                declare: m.declare,
                span: m.span,
            })
        }
        StatementKind::TsDeclareFunction(f) => {
            StatementKind::TsDeclareFunction(transform_function(f)?)
        }
        StatementKind::Raw {
            tokens,
            error,
            recovered,
        } => StatementKind::Raw {
            tokens: tokens.clone(),
            error: error.clone(),
            recovered: *recovered,
        },
    };
    Ok(Statement { kind, span })
}

fn transform_for_init(init: &ForInit) -> Result<ForInit, TranspileError> {
    match init {
        ForInit::VariableDeclaration {
            kind,
            declarations,
            declare,
        } => {
            let mut new_decls = Vec::new();
            for decl in declarations {
                new_decls.push(VariableDeclarator {
                    id: transform_pattern(&decl.id)?,
                    init: match &decl.init {
                        Some(e) => Some(transform_expr(e)?),
                        None => None,
                    },
                    definite: decl.definite,
                    span: decl.span,
                });
            }
            Ok(ForInit::VariableDeclaration {
                kind: *kind,
                declarations: new_decls,
                declare: *declare,
            })
        }
        ForInit::Expression(e) => Ok(ForInit::Expression(transform_expr(e)?)),
    }
}

fn transform_function(func: &Function) -> Result<Function, TranspileError> {
    let mut params = Vec::new();
    for p in &func.params {
        params.push(transform_pattern(p)?);
    }
    let body = match &func.body {
        Some(b) => Some(transform_block(b)?),
        None => None,
    };
    let mut decorators = Vec::new();
    for d in &func.decorators {
        decorators.push(transform_expr(d)?);
    }
    Ok(Function {
        id: func.id.clone(),
        params,
        body,
        generator: func.generator,
        is_async: func.is_async,
        return_type: func.return_type.clone(),
        type_parameters: func.type_parameters.clone(),
        decorators,
        declare: func.declare,
        span: func.span,
    })
}

fn transform_class(class: &Class) -> Result<Class, TranspileError> {
    let super_class = match &class.super_class {
        Some(e) => Some(Box::new(transform_expr(e)?)),
        None => None,
    };
    let mut decorators = Vec::new();
    for d in &class.decorators {
        decorators.push(transform_expr(d)?);
    }
    let mut body = Vec::new();
    for member in &class.body {
        match member {
            ClassMember::Method {
                key,
                kind,
                computed,
                static_,
                is_async,
                value,
                decorators: member_decorators,
                accessibility,
                abstract_,
                override_,
                optional,
                span,
            } => {
                let key = transform_property_key(key)?;
                let mut new_decorators = Vec::new();
                for d in member_decorators {
                    new_decorators.push(transform_expr(d)?);
                }
                body.push(ClassMember::Method {
                    key,
                    kind: *kind,
                    computed: *computed,
                    static_: *static_,
                    is_async: *is_async,
                    value: transform_function(value)?,
                    decorators: new_decorators,
                    accessibility: *accessibility,
                    abstract_: *abstract_,
                    override_: *override_,
                    optional: *optional,
                    span: *span,
                });
            }
            ClassMember::Property {
                key,
                computed,
                static_,
                value,
                type_annotation,
                decorators: member_decorators,
                declare,
                accessibility,
                readonly,
                override_,
                optional,
                definite,
                accessor,
                span,
            } => {
                let key = transform_property_key(key)?;
                let value = match value {
                    Some(v) => Some(transform_expr(v)?),
                    None => None,
                };
                let mut new_decorators = Vec::new();
                for d in member_decorators {
                    new_decorators.push(transform_expr(d)?);
                }
                body.push(ClassMember::Property {
                    key,
                    computed: *computed,
                    static_: *static_,
                    value,
                    type_annotation: type_annotation.clone(),
                    decorators: new_decorators,
                    declare: *declare,
                    accessibility: *accessibility,
                    readonly: *readonly,
                    override_: *override_,
                    optional: *optional,
                    definite: *definite,
                    accessor: *accessor,
                    span: *span,
                });
            }
            ClassMember::StaticBlock(block) => {
                body.push(ClassMember::StaticBlock(transform_block(block)?))
            }
            ClassMember::Empty => body.push(ClassMember::Empty),
        }
    }
    Ok(Class {
        id: class.id.clone(),
        super_class,
        implements: class.implements.clone(),
        super_type_arguments: class.super_type_arguments.clone(),
        type_parameters: class.type_parameters.clone(),
        body,
        decorators,
        declare: class.declare,
        abstract_: class.abstract_,
        span: class.span,
    })
}

fn transform_property_key(key: &PropertyKey) -> Result<PropertyKey, TranspileError> {
    Ok(match key {
        PropertyKey::Identifier(id) => PropertyKey::Identifier(id.clone()),
        PropertyKey::Literal(lit) => PropertyKey::Literal(lit.clone()),
        PropertyKey::PrivateIdentifier(id) => PropertyKey::PrivateIdentifier(id.clone()),
        PropertyKey::Expression(expr) => {
            PropertyKey::Expression(Box::new(transform_expr(expr)?))
        }
    })
}

fn transform_pattern(pattern: &Pattern) -> Result<Pattern, TranspileError> {
    let kind = match &pattern.kind {
        PatternKind::Identifier(id) => PatternKind::Identifier(id.clone()),
        PatternKind::Object(obj) => {
            let mut props = Vec::new();
            for p in &obj.properties {
                match p {
                    PatternProperty::Property {
                        key,
                        value,
                        shorthand,
                        computed,
                        span,
                    } => props.push(PatternProperty::Property {
                        key: transform_property_key(key)?,
                        value: transform_pattern(value)?,
                        shorthand: *shorthand,
                        computed: *computed,
                        span: *span,
                    }),
                    PatternProperty::Rest(rest) => props.push(PatternProperty::Rest(
                        RestElement {
                            argument: Box::new(transform_pattern(&rest.argument)?),
                            span: rest.span,
                        },
                    )),
                }
            }
            PatternKind::Object(ObjectPattern {
                properties: props,
                span: obj.span,
            })
        }
        PatternKind::Array(arr) => {
            let mut elements = Vec::new();
            for e in &arr.elements {
                elements.push(match e {
                    Some(p) => Some(transform_pattern(p)?),
                    None => None,
                });
            }
            PatternKind::Array(ArrayPattern {
                elements,
                span: arr.span,
            })
        }
        PatternKind::Assignment(assign) => PatternKind::Assignment(AssignmentPattern {
            left: Box::new(transform_pattern(&assign.left)?),
            right: Box::new(transform_expr(&assign.right)?),
        }),
        PatternKind::Rest(rest) => PatternKind::Rest(RestElement {
            argument: Box::new(transform_pattern(&rest.argument)?),
            span: rest.span,
        }),
        PatternKind::Member(expr) => PatternKind::Member(Box::new(transform_expr(expr)?)),
        PatternKind::Raw { tokens, error } => PatternKind::Raw {
            tokens: tokens.clone(),
            error: error.clone(),
        },
    };
    Ok(Pattern {
        kind,
        type_annotation: pattern.type_annotation.clone(),
        optional: pattern.optional,
        span: pattern.span,
    })
}

pub fn transform_expr(expr: &Expression) -> Result<Expression, TranspileError> {
    let span = expr.span;
    let kind = match &expr.kind {
        ExpressionKind::Identifier(id) => ExpressionKind::Identifier(id.clone()),
        ExpressionKind::Literal(lit) => ExpressionKind::Literal(lit.clone()),
        ExpressionKind::This => ExpressionKind::This,
        ExpressionKind::Super => ExpressionKind::Super,
        ExpressionKind::Array(arr) => {
            let mut elements = Vec::new();
            for e in &arr.elements {
                elements.push(match e {
                    Some(ArrayElement::Expression(e)) => {
                        Some(ArrayElement::Expression(transform_expr(e)?))
                    }
                    Some(ArrayElement::Spread(s)) => Some(ArrayElement::Spread(SpreadElement {
                        argument: Box::new(transform_expr(&s.argument)?),
                        span: s.span,
                    })),
                    None => None,
                });
            }
            ExpressionKind::Array(ArrayExpression {
                elements,
                span: arr.span,
            })
        }
        ExpressionKind::Object(obj) => {
            let mut properties = Vec::new();
            for p in &obj.properties {
                match p {
                    ObjectProperty::Property {
                        key,
                        value,
                        computed,
                        shorthand,
                        method,
                        kind,
                        span,
                    } => properties.push(ObjectProperty::Property {
                        key: transform_property_key(key)?,
                        value: transform_expr(value)?,
                        computed: *computed,
                        shorthand: *shorthand,
                        method: *method,
                        kind: *kind,
                        span: *span,
                    }),
                    ObjectProperty::Spread(s) => {
                        properties.push(ObjectProperty::Spread(SpreadElement {
                            argument: Box::new(transform_expr(&s.argument)?),
                            span: s.span,
                        }))
                    }
                }
            }
            ExpressionKind::Object(ObjectExpression {
                properties,
                span: obj.span,
            })
        }
        ExpressionKind::Function(func) => {
            ExpressionKind::Function(transform_function(func)?)
        }
        ExpressionKind::Arrow(arrow) => {
            let mut params = Vec::new();
            for p in &arrow.params {
                params.push(transform_pattern(p)?);
            }
            let body = match &arrow.body {
                ArrowBody::Block(b) => ArrowBody::Block(transform_block(b)?),
                ArrowBody::Expression(e) => {
                    ArrowBody::Expression(Box::new(transform_expr(e)?))
                }
            };
            ExpressionKind::Arrow(ArrowFunctionExpression {
                params,
                body,
                expression: arrow.expression,
                is_async: arrow.is_async,
                return_type: arrow.return_type.clone(),
                type_parameters: arrow.type_parameters.clone(),
                span: arrow.span,
            })
        }
        ExpressionKind::Class(class) => {
            ExpressionKind::Class(transform_class(class)?)
        }
        ExpressionKind::Sequence(seq) => {
            let mut expressions = Vec::new();
            for e in &seq.expressions {
                expressions.push(transform_expr(e)?);
            }
            ExpressionKind::Sequence(SequenceExpression {
                expressions,
                span: seq.span,
            })
        }
        ExpressionKind::Unary(u) => ExpressionKind::Unary(UnaryExpression {
            operator: u.operator.clone(),
            prefix: u.prefix,
            argument: Box::new(transform_expr(&u.argument)?),
            span: u.span,
        }),
        ExpressionKind::Update(u) => ExpressionKind::Update(UpdateExpression {
            operator: u.operator.clone(),
            prefix: u.prefix,
            argument: Box::new(transform_expr(&u.argument)?),
            span: u.span,
        }),
        ExpressionKind::Binary(b) => ExpressionKind::Binary(BinaryExpression {
            operator: b.operator.clone(),
            left: Box::new(transform_expr(&b.left)?),
            right: Box::new(transform_expr(&b.right)?),
            span: b.span,
        }),
        ExpressionKind::Logical(l) => ExpressionKind::Logical(LogicalExpression {
            operator: l.operator.clone(),
            left: Box::new(transform_expr(&l.left)?),
            right: Box::new(transform_expr(&l.right)?),
            span: l.span,
        }),
        ExpressionKind::Assignment(a) => ExpressionKind::Assignment(AssignmentExpression {
            operator: a.operator.clone(),
            left: Box::new(transform_expr(&a.left)?),
            right: Box::new(transform_expr(&a.right)?),
            span: a.span,
        }),
        ExpressionKind::Conditional(c) => {
            ExpressionKind::Conditional(ConditionalExpression {
                test: Box::new(transform_expr(&c.test)?),
                consequent: Box::new(transform_expr(&c.consequent)?),
                alternate: Box::new(transform_expr(&c.alternate)?),
                span: c.span,
            })
        }
        ExpressionKind::Member(m) => ExpressionKind::Member(MemberExpression {
            object: Box::new(transform_expr(&m.object)?),
            property: Box::new(transform_expr(&m.property)?),
            computed: m.computed,
            optional: m.optional,
            span: m.span,
        }),
        ExpressionKind::Call(c) => {
            let mut arguments = Vec::new();
            for a in &c.arguments {
                arguments.push(match a {
                    CallArgument::Expression(e) => {
                        CallArgument::Expression(transform_expr(e)?)
                    }
                    CallArgument::Spread(s) => CallArgument::Spread(SpreadElement {
                        argument: Box::new(transform_expr(&s.argument)?),
                        span: s.span,
                    }),
                });
            }
            ExpressionKind::Call(CallExpression {
                callee: Box::new(transform_expr(&c.callee)?),
                arguments,
                optional: c.optional,
                type_arguments: c.type_arguments.clone(),
                l_paren_range: c.l_paren_range,
                span: c.span,
            })
        }
        ExpressionKind::New(n) => {
            let mut arguments = Vec::new();
            for a in &n.arguments {
                arguments.push(match a {
                    CallArgument::Expression(e) => {
                        CallArgument::Expression(transform_expr(e)?)
                    }
                    CallArgument::Spread(s) => CallArgument::Spread(SpreadElement {
                        argument: Box::new(transform_expr(&s.argument)?),
                        span: s.span,
                    }),
                });
            }
            ExpressionKind::New(NewExpression {
                callee: Box::new(transform_expr(&n.callee)?),
                arguments,
                type_arguments: n.type_arguments.clone(),
                l_paren_range: n.l_paren_range,
                span: n.span,
            })
        }
        ExpressionKind::Template(t) => {
            let mut expressions = Vec::new();
            for e in &t.expressions {
                expressions.push(transform_expr(e)?);
            }
            ExpressionKind::Template(TemplateLiteral {
                quasis: t.quasis.clone(),
                expressions,
                span: t.span,
            })
        }
        ExpressionKind::TaggedTemplate(t) => {
            let tag = transform_expr(&t.tag)?;
            let mut expressions = Vec::new();
            for e in &t.quasi.expressions {
                expressions.push(transform_expr(e)?);
            }
            ExpressionKind::TaggedTemplate(TaggedTemplateExpression {
                tag: Box::new(tag),
                quasi: TemplateLiteral {
                    quasis: t.quasi.quasis.clone(),
                    expressions,
                    span: t.quasi.span,
                },
                type_arguments: t.type_arguments.clone(),
                span: t.span,
            })
        }
        ExpressionKind::Await(e) => ExpressionKind::Await(Box::new(transform_expr(e)?)),
        ExpressionKind::Yield(y) => ExpressionKind::Yield(YieldExpression {
            argument: match &y.argument {
                Some(arg) => Some(Box::new(transform_expr(arg)?)),
                None => None,
            },
            delegate: y.delegate,
            span: y.span,
        }),
        ExpressionKind::Import(i) => ExpressionKind::Import(ImportExpression {
            source: Box::new(transform_expr(&i.source)?),
            options: match &i.options {
                Some(o) => Some(Box::new(transform_expr(o)?)),
                None => None,
            },
            span: i.span,
        }),
        ExpressionKind::MetaProperty { meta, property } => ExpressionKind::MetaProperty {
            meta: meta.clone(),
            property: property.clone(),
        },
        ExpressionKind::Chain(inner) => {
            ExpressionKind::Chain(Box::new(transform_expr(inner)?))
        }
        ExpressionKind::GtsShortcutArgument(arg) => {
            let fn_arg = Identifier::new(FN_ARG_NAME, arg.span);
            ExpressionKind::Member(MemberExpression {
                object: Box::new(Expression::new(
                    ExpressionKind::Identifier(fn_arg),
                    arg.span,
                )),
                property: Box::new(Expression::new(
                    ExpressionKind::Identifier(arg.property.clone()),
                    arg.property.span,
                )),
                computed: false,
                optional: false,
                span: arg.span,
            })
        }
        ExpressionKind::GtsShortcutFunction(shortcut) => {
            let fn_arg = Identifier::new(FN_ARG_NAME, shortcut.span);
            let body = match &shortcut.body {
                ShortcutBody::Block(b) => ArrowBody::Block(transform_block(b)?),
                ShortcutBody::Expression(e) => {
                    ArrowBody::Expression(Box::new(transform_expr(e)?))
                }
            };
            let arrow = ArrowFunctionExpression {
                params: vec![Pattern::new(
                    PatternKind::Identifier(fn_arg),
                    shortcut.span,
                )],
                body,
                expression: shortcut.expression,
                is_async: false,
                return_type: shortcut.return_type.clone(),
                type_parameters: Vec::new(),
                span: shortcut.span,
            };
            ExpressionKind::Arrow(arrow)
        }
        ExpressionKind::TsAs {
            expression,
            type_annotation,
        } => ExpressionKind::TsAs {
            expression: Box::new(transform_expr(expression)?),
            type_annotation: type_annotation.clone(),
        },
        ExpressionKind::TsSatisfies {
            expression,
            type_annotation,
        } => ExpressionKind::TsSatisfies {
            expression: Box::new(transform_expr(expression)?),
            type_annotation: type_annotation.clone(),
        },
        ExpressionKind::TsNonNull(e) => {
            ExpressionKind::TsNonNull(Box::new(transform_expr(e)?))
        }
        ExpressionKind::TsTypeAssertion {
            type_annotation,
            expression,
        } => ExpressionKind::TsTypeAssertion {
            type_annotation: type_annotation.clone(),
            expression: Box::new(transform_expr(expression)?),
        },
        ExpressionKind::TsInstantiation {
            expression,
            type_arguments,
        } => ExpressionKind::TsInstantiation {
            expression: Box::new(transform_expr(expression)?),
            type_arguments: type_arguments.clone(),
        },
        ExpressionKind::Raw { tokens, error } => ExpressionKind::Raw {
            tokens: tokens.clone(),
            error: error.clone(),
        },
    };
    Ok(Expression { kind, span })
}
