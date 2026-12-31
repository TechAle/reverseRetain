//! Port of `packages/transpiler/src/transform/erase_ts.ts`.
//!
//! Removes TypeScript-only syntax from the AST before runtime/IR generation:
//!
//! * drops `typeAnnotation`, `typeParameters`, `typeArguments`, `returnType`,
//!   `accessibility`, `readonly`, `definite`, `override` fields everywhere;
//! * `TSAsExpression`, `TSSatisfiesExpression`, `TSNonNullExpression`,
//!   `TSTypeAssertion`, `TSInstantiationExpression` are replaced by their
//!   inner expression;
//! * type-only imports / exports / specifiers become empty statements or are
//!   filtered out;
//! * interfaces and type aliases become empty statements;
//! * enums, decorators, accessor fields and non-type namespaces raise the same
//!   `TypeScript feature not supported: ...` errors as the original;
//! * `declare` classes/variables/functions and abstract methods are removed;
//! * a leading `this` parameter is stripped from functions.
//!
//! The AST is returned as a transformed copy; the input is not mutated.

use crate::port::draft::gts_transpiler::types::*;

fn unsupported(span: Span, feature: &str) -> TranspileError {
    TranspileError::at(
        format!("TypeScript feature not supported: {feature}"),
        span,
    )
}

pub fn erase_ts(program: &Program) -> Result<Program, TranspileError> {
    let mut body = Vec::with_capacity(program.body.len());
    for stmt in &program.body {
        body.push(erase_statement(stmt)?);
    }
    Ok(Program {
        body,
        comments: program.comments.clone(),
        span: program.span,
        source_type: program.source_type.clone(),
    })
}

fn empty_stmt(span: Span) -> Statement {
    Statement {
        kind: StatementKind::Empty,
        span,
    }
}

fn erase_block(block: &BlockStatement) -> Result<BlockStatement, TranspileError> {
    let mut body = Vec::with_capacity(block.body.len());
    for stmt in &block.body {
        body.push(erase_statement(stmt)?);
    }
    Ok(BlockStatement {
        body,
        span: block.span,
    })
}

fn erase_statement(stmt: &Statement) -> Result<Statement, TranspileError> {
    let span = stmt.span;
    let kind = match &stmt.kind {
        StatementKind::Empty => StatementKind::Empty,
        StatementKind::Expression(expr) => {
            StatementKind::Expression(erase_expression(expr)?)
        }
        StatementKind::Block(block) => StatementKind::Block(erase_block(block)?),
        StatementKind::VariableDeclaration {
            kind,
            declarations,
            declare,
        } => {
            if *declare {
                return Ok(empty_stmt(span));
            }
            let mut new_decls = Vec::with_capacity(declarations.len());
            for decl in declarations {
                new_decls.push(VariableDeclarator {
                    id: erase_pattern(&decl.id)?,
                    init: match &decl.init {
                        Some(e) => Some(erase_expression(e)?),
                        None => None,
                    },
                    definite: false,
                    span: decl.span,
                });
            }
            StatementKind::VariableDeclaration {
                kind: *kind,
                declarations: new_decls,
                declare: false,
            }
        }
        StatementKind::FunctionDeclaration(func) => {
            StatementKind::FunctionDeclaration(erase_function(func)?)
        }
        StatementKind::ClassDeclaration(class) => {
            if class.declare {
                return Ok(empty_stmt(span));
            }
            StatementKind::ClassDeclaration(erase_class(class)?)
        }
        StatementKind::If {
            test,
            consequent,
            alternate,
        } => StatementKind::If {
            test: erase_expression(test)?,
            consequent: Box::new(erase_statement(consequent)?),
            alternate: match alternate {
                Some(alt) => Some(Box::new(erase_statement(alt)?)),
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
                Some(init) => Some(erase_for_init(init)?),
                None => None,
            },
            test: match test {
                Some(t) => Some(erase_expression(t)?),
                None => None,
            },
            update: match update {
                Some(u) => Some(erase_expression(u)?),
                None => None,
            },
            body: Box::new(erase_statement(body)?),
        },
        StatementKind::ForIn { left, right, body } => StatementKind::ForIn {
            left: erase_for_init(left)?,
            right: erase_expression(right)?,
            body: Box::new(erase_statement(body)?),
        },
        StatementKind::ForOf {
            left,
            right,
            body,
            is_await,
        } => StatementKind::ForOf {
            left: erase_for_init(left)?,
            right: erase_expression(right)?,
            body: Box::new(erase_statement(body)?),
            is_await: *is_await,
        },
        StatementKind::While { test, body } => StatementKind::While {
            test: erase_expression(test)?,
            body: Box::new(erase_statement(body)?),
        },
        StatementKind::DoWhile { body, test } => StatementKind::DoWhile {
            body: Box::new(erase_statement(body)?),
            test: erase_expression(test)?,
        },
        StatementKind::Switch {
            discriminant,
            cases,
        } => {
            let mut new_cases = Vec::with_capacity(cases.len());
            for case in cases {
                let mut consequent = Vec::with_capacity(case.consequent.len());
                for s in &case.consequent {
                    consequent.push(erase_statement(s)?);
                }
                new_cases.push(SwitchCase {
                    test: match &case.test {
                        Some(t) => Some(erase_expression(t)?),
                        None => None,
                    },
                    consequent,
                    span: case.span,
                });
            }
            StatementKind::Switch {
                discriminant: erase_expression(discriminant)?,
                cases: new_cases,
            }
        }
        StatementKind::Return(arg) => StatementKind::Return(match arg {
            Some(e) => Some(erase_expression(e)?),
            None => None,
        }),
        StatementKind::Throw(expr) => StatementKind::Throw(erase_expression(expr)?),
        StatementKind::Try {
            block,
            handler,
            finalizer,
        } => StatementKind::Try {
            block: erase_block(block)?,
            handler: match handler {
                Some(h) => Some(CatchClause {
                    param: match &h.param {
                        Some(p) => Some(erase_pattern(p)?),
                        None => None,
                    },
                    body: erase_block(&h.body)?,
                    span: h.span,
                }),
                None => None,
            },
            finalizer: match finalizer {
                Some(f) => Some(erase_block(f)?),
                None => None,
            },
        },
        StatementKind::Break(label) => StatementKind::Break(label.clone()),
        StatementKind::Continue(label) => StatementKind::Continue(label.clone()),
        StatementKind::Labeled { label, body } => StatementKind::Labeled {
            label: label.clone(),
            body: Box::new(erase_statement(body)?),
        },
        StatementKind::Debugger => StatementKind::Debugger,
        StatementKind::With { object, body } => StatementKind::With {
            object: erase_expression(object)?,
            body: Box::new(erase_statement(body)?),
        },
        StatementKind::Import(import) => {
            if import.import_kind == ImportKind::Type {
                return Ok(empty_stmt(span));
            }
            let mut import = import.clone();
            if !import.specifiers.is_empty() {
                import
                    .specifiers
                    .retain(|s| import_specifier_kind(s) != ImportKind::Type);
                if import.specifiers.is_empty() {
                    return Ok(empty_stmt(span));
                }
            }
            StatementKind::Import(import)
        }
        StatementKind::ExportNamed(export) => {
            if export.export_kind == ImportKind::Type && export.declaration.is_none() {
                return Ok(empty_stmt(span));
            }
            if let Some(decl) = &export.declaration {
                let erased = erase_statement(decl)?;
                if matches!(erased.kind, StatementKind::Empty) {
                    return Ok(empty_stmt(span));
                }
                let mut export = export.clone();
                export.declaration = Some(Box::new(erased));
                StatementKind::ExportNamed(export)
            } else {
                let mut export = export.clone();
                export.specifiers.retain(|s| s.export_kind != ImportKind::Type);
                if export.specifiers.is_empty() {
                    return Ok(empty_stmt(span));
                }
                StatementKind::ExportNamed(export)
            }
        }
        StatementKind::ExportDefault(export) => {
            if export.export_kind == ImportKind::Type {
                return Ok(empty_stmt(span));
            }
            let declaration = match &export.declaration {
                ExportDefaultDeclarationKind::Declaration(decl) => {
                    let erased = erase_statement(decl)?;
                    if matches!(erased.kind, StatementKind::Empty) {
                        return Ok(empty_stmt(span));
                    }
                    ExportDefaultDeclarationKind::Declaration(Box::new(erased))
                }
                ExportDefaultDeclarationKind::Expression(expr) => {
                    ExportDefaultDeclarationKind::Expression(erase_expression(expr)?)
                }
            };
            StatementKind::ExportDefault(ExportDefaultDeclaration {
                declaration,
                export_kind: export.export_kind,
                span: export.span,
            })
        }
        StatementKind::ExportAll(export) => {
            if export.export_kind == ImportKind::Type {
                return Ok(empty_stmt(span));
            }
            StatementKind::ExportAll(export.clone())
        }
        StatementKind::Define(def) => {
            // Define bodies contain GTS expressions; erase types inside them.
            let mut def = def.clone();
            def.body = erase_named_attribute(&def.body)?;
            def.span = span;
            StatementKind::Define(def)
        }
        StatementKind::TsTypeAlias(_) => return Ok(empty_stmt(span)),
        StatementKind::TsInterface(_) => return Ok(empty_stmt(span)),
        StatementKind::TsEnum(_) => return Err(unsupported(span, "enums")),
        StatementKind::TsModule(module) => {
            if module.body.is_empty() {
                return Ok(empty_stmt(span));
            }
            let mut all_empty = true;
            for s in &module.body {
                let erased = erase_statement(s)?;
                if !matches!(erased.kind, StatementKind::Empty) {
                    all_empty = false;
                }
            }
            if !all_empty {
                return Err(unsupported(span, "namespaces with non-type nodes"));
            }
            return Ok(empty_stmt(span));
        }
        StatementKind::TsDeclareFunction(_) => return Ok(empty_stmt(span)),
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

fn import_specifier_kind(spec: &ImportSpecifier) -> ImportKind {
    match spec {
        ImportSpecifier::Default { import_kind, .. } => *import_kind,
        ImportSpecifier::Namespace { import_kind, .. } => *import_kind,
        ImportSpecifier::Named { import_kind, .. } => *import_kind,
    }
}

fn erase_named_attribute(
    def: &GtsNamedAttributeDefinition,
) -> Result<GtsNamedAttributeDefinition, TranspileError> {
    let mut positionals = Vec::new();
    for attr in &def.body.positional_attributes.attributes {
        positionals.push(erase_expression(attr)?);
    }
    let positional_attributes = GtsPositionalAttributeList {
        attributes: positionals,
        span: def.body.positional_attributes.span,
    };
    let named_attributes = match &def.body.named_attributes {
        Some(block) => {
            let mut attributes = Vec::new();
            for attr in &block.attributes {
                attributes.push(erase_named_attribute(attr)?);
            }
            let direct_action = match &block.direct_action {
                Some(direct) => {
                    let mut body = Vec::new();
                    for s in &direct.body {
                        body.push(erase_statement(s)?);
                    }
                    Some(GtsDirectFunction {
                        body,
                        span: direct.span,
                    })
                }
                None => None,
            };
            Some(GtsNamedAttributeBlock {
                attributes,
                direct_action,
                span: block.span,
            })
        }
        None => None,
    };
    Ok(GtsNamedAttributeDefinition {
        name: def.name.clone(),
        body: GtsAttributeBody {
            positional_attributes,
            named_attributes,
            span: def.body.span,
        },
        binding_access_modifier: def.binding_access_modifier,
        binding_name: def.binding_name.clone(),
        span: def.span,
    })
}

fn erase_for_init(init: &ForInit) -> Result<ForInit, TranspileError> {
    match init {
        ForInit::VariableDeclaration {
            kind,
            declarations,
            declare,
        } => {
            let mut new_decls = Vec::new();
            for decl in declarations {
                new_decls.push(VariableDeclarator {
                    id: erase_pattern(&decl.id)?,
                    init: match &decl.init {
                        Some(e) => Some(erase_expression(e)?),
                        None => None,
                    },
                    definite: false,
                    span: decl.span,
                });
            }
            Ok(ForInit::VariableDeclaration {
                kind: *kind,
                declarations: new_decls,
                declare: *declare,
            })
        }
        ForInit::Expression(e) => Ok(ForInit::Expression(erase_expression(e)?)),
    }
}

fn erase_function(func: &Function) -> Result<Function, TranspileError> {
    if !func.decorators.is_empty() {
        return Err(unsupported(
            func.span,
            "decorators (related TSC proposal is not stage 4 yet)",
        ));
    }
    let mut params = Vec::new();
    for (i, p) in func.params.iter().enumerate() {
        // Remove leading `this` parameter (removeThisParameter).
        if i == 0 {
            if let PatternKind::Identifier(id) = &p.kind {
                if id.name == "this" {
                    continue;
                }
            }
        }
        params.push(erase_pattern(p)?);
    }
    let body = match &func.body {
        Some(b) => Some(erase_block(b)?),
        None => None,
    };
    Ok(Function {
        id: func.id.clone(),
        params,
        body,
        generator: func.generator,
        is_async: func.is_async,
        return_type: None,
        type_parameters: Vec::new(),
        decorators: Vec::new(),
        declare: false,
        span: func.span,
    })
}

fn erase_class(class: &Class) -> Result<Class, TranspileError> {
    if !class.decorators.is_empty() {
        return Err(unsupported(
            class.span,
            "decorators (related TSC proposal is not stage 4 yet)",
        ));
    }
    let super_class = match &class.super_class {
        Some(e) => Some(Box::new(erase_expression(e)?)),
        None => None,
    };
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
                decorators,
                accessibility: _,
                abstract_,
                override_: _,
                optional: _,
                span,
            } => {
                if !decorators.is_empty() {
                    return Err(unsupported(
                        *span,
                        "decorators (related TSC proposal is not stage 4 yet)",
                    ));
                }
                if *abstract_ {
                    continue;
                }
                let key = erase_property_key(key)?;
                let value = erase_function(value)?;
                body.push(ClassMember::Method {
                    key,
                    kind: *kind,
                    computed: *computed,
                    static_: *static_,
                    is_async: *is_async,
                    value,
                    decorators: Vec::new(),
                    accessibility: None,
                    abstract_: false,
                    override_: false,
                    optional: false,
                    span: *span,
                });
            }
            ClassMember::Property {
                key,
                computed,
                static_,
                value,
                type_annotation: _,
                decorators,
                declare,
                accessibility: _,
                readonly: _,
                override_: _,
                optional: _,
                definite: _,
                accessor,
                span,
            } => {
                if !decorators.is_empty() {
                    return Err(unsupported(
                        *span,
                        "decorators (related TSC proposal is not stage 4 yet)",
                    ));
                }
                if *accessor {
                    return Err(unsupported(
                        *span,
                        "accessor fields (related TSC proposal is not stage 4 yet)",
                    ));
                }
                if *declare {
                    continue;
                }
                let key = erase_property_key(key)?;
                let value = match value {
                    Some(v) => Some(erase_expression(v)?),
                    None => None,
                };
                body.push(ClassMember::Property {
                    key,
                    computed: *computed,
                    static_: *static_,
                    value,
                    type_annotation: None,
                    decorators: Vec::new(),
                    declare: false,
                    accessibility: None,
                    readonly: false,
                    override_: false,
                    optional: false,
                    definite: false,
                    accessor: false,
                    span: *span,
                });
            }
            ClassMember::StaticBlock(block) => {
                body.push(ClassMember::StaticBlock(erase_block(block)?));
            }
            ClassMember::Empty => {}
        }
    }
    Ok(Class {
        id: class.id.clone(),
        super_class,
        implements: Vec::new(),
        super_type_arguments: Vec::new(),
        type_parameters: Vec::new(),
        body,
        decorators: Vec::new(),
        declare: false,
        abstract_: false,
        span: class.span,
    })
}

fn erase_property_key(key: &PropertyKey) -> Result<PropertyKey, TranspileError> {
    Ok(match key {
        PropertyKey::Identifier(id) => PropertyKey::Identifier(id.clone()),
        PropertyKey::Literal(lit) => PropertyKey::Literal(lit.clone()),
        PropertyKey::PrivateIdentifier(id) => PropertyKey::PrivateIdentifier(id.clone()),
        PropertyKey::Expression(expr) => PropertyKey::Expression(Box::new(erase_expression(expr)?)),
    })
}

fn erase_pattern(pattern: &Pattern) -> Result<Pattern, TranspileError> {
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
                        key: erase_property_key(key)?,
                        value: erase_pattern(value)?,
                        shorthand: *shorthand,
                        computed: *computed,
                        span: *span,
                    }),
                    PatternProperty::Rest(rest) => props.push(PatternProperty::Rest(RestElement {
                        argument: Box::new(erase_pattern(&rest.argument)?),
                        span: rest.span,
                    })),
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
                    Some(p) => Some(erase_pattern(p)?),
                    None => None,
                });
            }
            PatternKind::Array(ArrayPattern {
                elements,
                span: arr.span,
            })
        }
        PatternKind::Assignment(a) => PatternKind::Assignment(AssignmentPattern {
            left: Box::new(erase_pattern(&a.left)?),
            right: Box::new(erase_expression(&a.right)?),
        }),
        PatternKind::Rest(rest) => PatternKind::Rest(RestElement {
            argument: Box::new(erase_pattern(&rest.argument)?),
            span: rest.span,
        }),
        PatternKind::Member(expr) => PatternKind::Member(Box::new(erase_expression(expr)?)),
        PatternKind::Raw { tokens, error } => PatternKind::Raw {
            tokens: tokens.clone(),
            error: error.clone(),
        },
    };
    Ok(Pattern {
        kind,
        type_annotation: None,
        optional: pattern.optional,
        span: pattern.span,
    })
}

fn erase_expression(expr: &Expression) -> Result<Expression, TranspileError> {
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
                        Some(ArrayElement::Expression(erase_expression(e)?))
                    }
                    Some(ArrayElement::Spread(s)) => Some(ArrayElement::Spread(SpreadElement {
                        argument: Box::new(erase_expression(&s.argument)?),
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
                        key: erase_property_key(key)?,
                        value: erase_expression(value)?,
                        computed: *computed,
                        shorthand: *shorthand,
                        method: *method,
                        kind: *kind,
                        span: *span,
                    }),
                    ObjectProperty::Spread(s) => {
                        properties.push(ObjectProperty::Spread(SpreadElement {
                            argument: Box::new(erase_expression(&s.argument)?),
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
        ExpressionKind::Function(func) => ExpressionKind::Function(erase_function(func)?),
        ExpressionKind::Arrow(arrow) => {
            let mut params = Vec::new();
            for p in &arrow.params {
                params.push(erase_pattern(p)?);
            }
            let body = match &arrow.body {
                ArrowBody::Block(b) => ArrowBody::Block(erase_block(b)?),
                ArrowBody::Expression(e) => {
                    ArrowBody::Expression(Box::new(erase_expression(e)?))
                }
            };
            ExpressionKind::Arrow(ArrowFunctionExpression {
                params,
                body,
                expression: arrow.expression,
                is_async: arrow.is_async,
                return_type: None,
                type_parameters: Vec::new(),
                span: arrow.span,
            })
        }
        ExpressionKind::Class(class) => ExpressionKind::Class(erase_class(class)?),
        ExpressionKind::Sequence(seq) => {
            let mut expressions = Vec::new();
            for e in &seq.expressions {
                expressions.push(erase_expression(e)?);
            }
            ExpressionKind::Sequence(SequenceExpression {
                expressions,
                span: seq.span,
            })
        }
        ExpressionKind::Unary(u) => ExpressionKind::Unary(UnaryExpression {
            operator: u.operator.clone(),
            prefix: u.prefix,
            argument: Box::new(erase_expression(&u.argument)?),
            span: u.span,
        }),
        ExpressionKind::Update(u) => ExpressionKind::Update(UpdateExpression {
            operator: u.operator.clone(),
            prefix: u.prefix,
            argument: Box::new(erase_expression(&u.argument)?),
            span: u.span,
        }),
        ExpressionKind::Binary(b) => ExpressionKind::Binary(BinaryExpression {
            operator: b.operator.clone(),
            left: Box::new(erase_expression(&b.left)?),
            right: Box::new(erase_expression(&b.right)?),
            span: b.span,
        }),
        ExpressionKind::Logical(l) => ExpressionKind::Logical(LogicalExpression {
            operator: l.operator.clone(),
            left: Box::new(erase_expression(&l.left)?),
            right: Box::new(erase_expression(&l.right)?),
            span: l.span,
        }),
        ExpressionKind::Assignment(a) => ExpressionKind::Assignment(AssignmentExpression {
            operator: a.operator.clone(),
            left: Box::new(erase_expression(&a.left)?),
            right: Box::new(erase_expression(&a.right)?),
            span: a.span,
        }),
        ExpressionKind::Conditional(c) => ExpressionKind::Conditional(ConditionalExpression {
            test: Box::new(erase_expression(&c.test)?),
            consequent: Box::new(erase_expression(&c.consequent)?),
            alternate: Box::new(erase_expression(&c.alternate)?),
            span: c.span,
        }),
        ExpressionKind::Member(m) => ExpressionKind::Member(MemberExpression {
            object: Box::new(erase_expression(&m.object)?),
            property: Box::new(erase_expression(&m.property)?),
            computed: m.computed,
            optional: m.optional,
            span: m.span,
        }),
        ExpressionKind::Call(c) => {
            let mut arguments = Vec::new();
            for a in &c.arguments {
                arguments.push(match a {
                    CallArgument::Expression(e) => CallArgument::Expression(erase_expression(e)?),
                    CallArgument::Spread(s) => CallArgument::Spread(SpreadElement {
                        argument: Box::new(erase_expression(&s.argument)?),
                        span: s.span,
                    }),
                });
            }
            ExpressionKind::Call(CallExpression {
                callee: Box::new(erase_expression(&c.callee)?),
                arguments,
                optional: c.optional,
                type_arguments: Vec::new(),
                l_paren_range: c.l_paren_range,
                span: c.span,
            })
        }
        ExpressionKind::New(n) => {
            let mut arguments = Vec::new();
            for a in &n.arguments {
                arguments.push(match a {
                    CallArgument::Expression(e) => CallArgument::Expression(erase_expression(e)?),
                    CallArgument::Spread(s) => CallArgument::Spread(SpreadElement {
                        argument: Box::new(erase_expression(&s.argument)?),
                        span: s.span,
                    }),
                });
            }
            ExpressionKind::New(NewExpression {
                callee: Box::new(erase_expression(&n.callee)?),
                arguments,
                type_arguments: Vec::new(),
                l_paren_range: n.l_paren_range,
                span: n.span,
            })
        }
        ExpressionKind::Template(t) => {
            let mut expressions = Vec::new();
            for e in &t.expressions {
                expressions.push(erase_expression(e)?);
            }
            ExpressionKind::Template(TemplateLiteral {
                quasis: t.quasis.clone(),
                expressions,
                span: t.span,
            })
        }
        ExpressionKind::TaggedTemplate(t) => {
            let tag = erase_expression(&t.tag)?;
            let mut expressions = Vec::new();
            for e in &t.quasi.expressions {
                expressions.push(erase_expression(e)?);
            }
            ExpressionKind::TaggedTemplate(TaggedTemplateExpression {
                tag: Box::new(tag),
                quasi: TemplateLiteral {
                    quasis: t.quasi.quasis.clone(),
                    expressions,
                    span: t.quasi.span,
                },
                type_arguments: Vec::new(),
                span: t.span,
            })
        }
        ExpressionKind::Await(e) => ExpressionKind::Await(Box::new(erase_expression(e)?)),
        ExpressionKind::Yield(y) => ExpressionKind::Yield(YieldExpression {
            argument: match &y.argument {
                Some(a) => Some(Box::new(erase_expression(a)?)),
                None => None,
            },
            delegate: y.delegate,
            span: y.span,
        }),
        ExpressionKind::Import(i) => ExpressionKind::Import(ImportExpression {
            source: Box::new(erase_expression(&i.source)?),
            options: match &i.options {
                Some(o) => Some(Box::new(erase_expression(o)?)),
                None => None,
            },
            span: i.span,
        }),
        ExpressionKind::MetaProperty { meta, property } => ExpressionKind::MetaProperty {
            meta: meta.clone(),
            property: property.clone(),
        },
        ExpressionKind::Chain(inner) => {
            ExpressionKind::Chain(Box::new(erase_expression(inner)?))
        }
        ExpressionKind::GtsShortcutArgument(arg) => {
            ExpressionKind::GtsShortcutArgument(arg.clone())
        }
        ExpressionKind::GtsShortcutFunction(shortcut) => {
            let body = match &shortcut.body {
                ShortcutBody::Block(b) => ShortcutBody::Block(erase_block(b)?),
                ShortcutBody::Expression(e) => {
                    ShortcutBody::Expression(Box::new(erase_expression(e)?))
                }
            };
            ExpressionKind::GtsShortcutFunction(GtsShortcutFunctionExpression {
                body,
                expression: shortcut.expression,
                return_type: None,
                span: shortcut.span,
            })
        }
        ExpressionKind::TsAs { expression, .. } => return erase_expression(expression),
        ExpressionKind::TsSatisfies { expression, .. } => return erase_expression(expression),
        ExpressionKind::TsNonNull(inner) => return erase_expression(inner),
        ExpressionKind::TsTypeAssertion { expression, .. } => return erase_expression(expression),
        ExpressionKind::TsInstantiation { expression, .. } => {
            return erase_expression(expression)
        }
        ExpressionKind::Raw { tokens, error } => ExpressionKind::Raw {
            tokens: tokens.clone(),
            error: error.clone(),
        },
    };
    Ok(Expression { kind, span })
}
