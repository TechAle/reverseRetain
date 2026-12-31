//! Pure-Rust GTS + TypeScript-subset parser.
//!
//! Replaces the acorn + acorn-typescript + `gts_plugin` + `loose_plugin`
//! pipeline in `packages/transpiler/src/parse/`. The grammar implemented here is
//! the one documented in `gts_plugin.ts`:
//!
//! ```text
//! DefineStatement:
//!   "define" NamedAttributeDefinition
//!
//! NamedAttributeDefinition:
//!   AttributeName AttributeBody ("as" BindingAccessModifier? Identifier)? ";"
//!
//! AttributeBody:
//!   (AttributeExpression ("," AttributeExpression)* ","?)? NamedAttributeBlock?
//!
//! NamedAttributeBlock:
//!   "{" (NamedAttributeDefinition* DirectShortcutFunction)? "}"
//!
//! AttributeExpression:
//!   ":" ShortcutFunction
//!   | CallExpression / MemberExpression (no leading "{")
//!
//! DirectShortcutFunction:
//!   Statement*            (until matching "}")
//!
//! ShortcutFunction:
//!   "(" Expression ")" | "{" FunctionBody "}"
//! ```
//!
//! Statements and expressions inside functions / blocks / top-level modules are
//! parsed into the ESTree-like AST in `types.rs` by a pragmatic recursive
//! descent + Pratt parser covering the constructs used by the real
//! `genius-invokation/packages/data/src/**/*.gts` files.
//!
//! Differences from acorn-based parsing:
//! * Reserved words are all lexed as `Identifier`; context decides validity.
//! * `parse_loose` recovers at statement boundaries by emitting `Raw` /
//!   `Error` statements instead of the acorn `ErrorStatement` loose plugin.
//! * Non-call generic arguments (`x<y>` comparisons) are disambiguated by
//!   speculative parsing; type arguments are only committed when followed by
//!   `(` or a template literal.
//! * Decorators are parsed and stored, then rejected by `erase_ts` (matching
//!   the TS transpiler error).

use crate::port::draft::gts_transpiler::keywords::is_special_identifier;
use crate::port::draft::gts_transpiler::lexer::tokenize;
use crate::port::draft::gts_transpiler::types::*;

#[derive(Clone, Debug)]
pub struct ParseOptions {
    pub loose: bool,
    pub allow_empty_shortcut_member: bool,
    pub allow_empty_positional_attribute: bool,
    pub filename: Option<String>,
}

impl Default for ParseOptions {
    fn default() -> Self {
        Self {
            loose: false,
            allow_empty_shortcut_member: false,
            allow_empty_positional_attribute: false,
            filename: None,
        }
    }
}

pub fn parse(source: &str) -> Result<Program, TranspileError> {
    parse_with_options(source, ParseOptions::default())
}

pub fn parse_loose(source: &str) -> Result<Program, TranspileError> {
    parse_with_options(
        source,
        ParseOptions {
            loose: true,
            allow_empty_shortcut_member: true,
            allow_empty_positional_attribute: true,
            filename: None,
        },
    )
}

pub fn parse_with_options(source: &str, options: ParseOptions) -> Result<Program, TranspileError> {
    let lexed = tokenize(source)?;
    let mut parser = Parser {
        tokens: lexed.tokens,
        index: 0,
        comments: lexed.comments,
        options,
        shortcut_context: false,
        disallow_in: false,
        split_log: Vec::new(),
    };
    parser.parse_program().map_err(|e| {
        if let Some(file) = &parser.options.filename {
            e.with_filename(file.clone())
        } else {
            e
        }
    })
}

struct Parser {
    tokens: Vec<Token>,
    index: usize,
    comments: Vec<Comment>,
    options: ParseOptions,
    shortcut_context: bool,
    disallow_in: bool,
    split_log: Vec<(usize, Token)>,
}

impl Parser {
    // -----------------------------------------------------------------
    // Token helpers
    // -----------------------------------------------------------------

    fn peek(&self) -> &Token {
        &self.tokens[self.index.min(self.tokens.len() - 1)]
    }

    fn peek_at(&self, n: usize) -> &Token {
        let idx = (self.index + n).min(self.tokens.len() - 1);
        &self.tokens[idx]
    }

    fn prev(&self) -> Option<&Token> {
        if self.index > 0 {
            Some(&self.tokens[self.index - 1])
        } else {
            None
        }
    }

    fn eof(&self) -> bool {
        self.peek().is_eof()
    }

    fn bump(&mut self) -> Token {
        let tok = self.peek().clone();
        if !tok.is_eof() {
            self.index += 1;
        }
        tok
    }

    fn at(&self, kind: TokenKind) -> bool {
        self.peek().kind == kind
    }

    fn eat(&mut self, kind: TokenKind) -> bool {
        if self.at(kind.clone()) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, kind: TokenKind, msg: &str) -> Result<Token, TranspileError> {
        if self.at(kind.clone()) {
            Ok(self.bump())
        } else {
            Err(self.error_here(format!(
                "{}; expected '{}', got {}",
                msg,
                kind.punct_label(),
                self.describe_peek()
            )))
        }
    }

    fn at_word(&self, word: &str) -> bool {
        self.peek().is_word(word)
    }

    fn eat_word(&mut self, word: &str) -> bool {
        if self.at_word(word) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn expect_word(&mut self, word: &str) -> Result<Token, TranspileError> {
        if self.at_word(word) {
            Ok(self.bump())
        } else {
            Err(self.error_here(format!(
                "Expected '{}', got {}",
                word,
                self.describe_peek()
            )))
        }
    }

    fn describe_peek(&self) -> String {
        match &self.peek().kind {
            TokenKind::Eof => "end of file".to_string(),
            TokenKind::Identifier(s) => format!("identifier '{}'", s),
            TokenKind::String(s) => format!("string {:?}", s),
            TokenKind::Number(n) => format!("number {}", n),
            _ => format!("'{}'", self.peek().text),
        }
    }

    fn error_here(&self, message: impl Into<String>) -> TranspileError {
        TranspileError::at(message, self.peek().span)
    }

    fn error_at_idx(&self, idx: usize, message: impl Into<String>) -> TranspileError {
        let span = self
            .tokens
            .get(idx)
            .map(|t| t.span)
            .unwrap_or_else(|| self.peek().span);
        TranspileError::at(message, span)
    }

    fn span_from(&self, start_idx: usize) -> Span {
        let len = self.tokens.len();
        let start_tok = &self.tokens[start_idx.min(len - 1)];
        let end_tok = if self.index > 0 {
            let end_idx = (self.index - 1).min(len - 1);
            &self.tokens[end_idx]
        } else {
            start_tok
        };
        if end_tok.span.end < start_tok.span.start {
            start_tok.span
        } else {
            Span {
                start: start_tok.span.start,
                end: end_tok.span.end,
                start_loc: start_tok.span.start_loc,
                end_loc: end_tok.span.end_loc,
            }
        }
    }

    fn consume_semicolon(&mut self) -> Result<(), TranspileError> {
        if self.eat(TokenKind::Semi) {
            return Ok(());
        }
        if self.eof()
            || self.at(TokenKind::RBrace)
            || self.peek().had_newline_before
            || self.options.loose
        {
            return Ok(());
        }
        Err(self.error_here("Expected ';' (or a line break for ASI)"))
    }

    fn expect_identifier(&mut self) -> Result<Identifier, TranspileError> {
        match self.peek().word().map(|s| s.to_string()) {
            Some(name) => {
                let tok = self.bump();
                Ok(Identifier::new(name, tok.span))
            }
            None => Err(self.error_here("Expected identifier")),
        }
    }

    fn expect_identifier_name(&mut self) -> Result<Identifier, TranspileError> {
        let name = match &self.peek().kind {
            TokenKind::Identifier(s) => s.clone(),
            TokenKind::String(s) => s.clone(),
            _ => return Err(self.error_here("Expected identifier name")),
        };
        let tok = self.bump();
        Ok(Identifier::new(name, tok.span))
    }

    fn expect_string_literal(&mut self) -> Result<Literal, TranspileError> {
        match self.peek().kind.clone() {
            TokenKind::String(s) => {
                let tok = self.bump();
                Ok(Literal {
                    value: LiteralValue::String(s),
                    raw: Some(tok.text),
                    span: tok.span,
                })
            }
            _ => Err(self.error_here("Expected string literal")),
        }
    }

    // -----------------------------------------------------------------
    // Program / statements
    // -----------------------------------------------------------------

    fn parse_program(&mut self) -> Result<Program, TranspileError> {
        let start_idx = self.index;
        let mut body = Vec::new();
        while !self.eof() {
            let before = self.index;
            match self.parse_statement(true) {
                Ok(stmt) => body.push(stmt),
                Err(e) => {
                    if self.options.loose {
                        body.push(self.recover_statement(e, before));
                    } else {
                        return Err(e);
                    }
                }
            }
            if self.index == before {
                // Safety net against infinite loops on malformed input.
                let tok = self.bump();
                body.push(Statement {
                    kind: StatementKind::Raw {
                        tokens: vec![tok.clone()],
                        error: Some("Parser made no progress".to_string()),
                        recovered: self.options.loose,
                    },
                    span: tok.span,
                });
            }
        }
        Ok(Program {
            body,
            comments: self.comments.clone(),
            span: self.span_from(start_idx),
            source_type: "module".to_string(),
        })
    }

    fn recover_statement(&mut self, error: TranspileError, start_idx: usize) -> Statement {
        if self.index == start_idx {
            // Ensure progress.
            if !self.eof() {
                self.bump();
            }
        }
        let mut depth = 0usize;
        loop {
            if self.eof() {
                break;
            }
            if self.at(TokenKind::LBrace) {
                depth += 1;
                self.bump();
            } else if self.at(TokenKind::RBrace) {
                if depth == 0 {
                    break;
                }
                depth -= 1;
                self.bump();
            } else if self.at(TokenKind::Semi) && depth == 0 {
                self.bump();
                break;
            } else {
                self.bump();
            }
        }
        let end = self.index.min(self.tokens.len());
        let tokens: Vec<Token> = self.tokens[start_idx.min(end)..end]
            .iter()
            .cloned()
            .collect();
        let span = self.span_from(start_idx);
        Statement {
            kind: StatementKind::Raw {
                tokens,
                error: Some(error.message),
                recovered: true,
            },
            span,
        }
    }

    fn parse_statement(&mut self, top_level: bool) -> Result<Statement, TranspileError> {
        let start_idx = self.index;
        match self.parse_statement_inner(top_level) {
            Ok(stmt) => Ok(stmt),
            Err(e) => {
                if self.options.loose && !top_level {
                    let before = start_idx;
                    Ok(self.recover_statement(e, before))
                } else {
                    Err(e)
                }
            }
        }
    }

    fn parse_statement_inner(&mut self, top_level: bool) -> Result<Statement, TranspileError> {
        let start_idx = self.index;
        if self.eat(TokenKind::Semi) {
            return Ok(Statement {
                kind: StatementKind::Empty,
                span: self.span_from(start_idx),
            });
        }
        if self.at(TokenKind::LBrace) {
            let block = self.parse_block()?;
            let span = block.span;
            return Ok(Statement {
                kind: StatementKind::Block(block),
                span,
            });
        }

        // Decorators before class declarations.
        if self.at(TokenKind::At) {
            let decorators = self.parse_decorators()?;
            let mut stmt = self.parse_statement_inner(top_level)?;
            match &mut stmt.kind {
                StatementKind::ClassDeclaration(c) => c.decorators = decorators,
                _ => {
                    return Err(self.error_at_idx(
                        start_idx,
                        "Decorators are only supported on class declarations here",
                    ))
                }
            }
            stmt.span = self.span_from(start_idx);
            return Ok(stmt);
        }

        if let Some(word) = self.peek().word().map(|s| s.to_string()) {
            match word.as_str() {
                "define" if top_level && !self.peek_at(1).had_newline_before => {
                    let stmt = self.parse_define_statement()?;
                    let span = stmt.span;
                    return Ok(Statement {
                        kind: StatementKind::Define(stmt),
                        span,
                    });
                }
                "import" if !matches!(self.peek_at(1).kind, TokenKind::LParen | TokenKind::Dot) => {
                    let decl = self.parse_import_declaration()?;
                    let span = decl.span;
                    return Ok(Statement {
                        kind: StatementKind::Import(decl),
                        span,
                    });
                }
                "export" => return self.parse_export_declaration(),
                "const" if self.peek_at(1).is_word("enum") => {
                    self.bump();
                    let decl = self.parse_enum_declaration(true)?;
                    let span = decl.span;
                    return Ok(Statement {
                        kind: StatementKind::TsEnum(decl),
                        span,
                    });
                }
                "const" | "let" | "var" => {
                    let (var_kind, declarations, span) = self.parse_var_declaration(true, false)?;
                    return Ok(Statement {
                        kind: StatementKind::VariableDeclaration {
                            kind: var_kind,
                            declarations,
                            declare: false,
                        },
                        span,
                    });
                }
                "function" => {
                    let func = self.parse_function(true, false)?;
                    let span = func.span;
                    let is_declare = func.declare || func.body.is_none();
                    if is_declare {
                        return Ok(Statement {
                            kind: StatementKind::TsDeclareFunction(func),
                            span,
                        });
                    }
                    return Ok(Statement {
                        kind: StatementKind::FunctionDeclaration(func),
                        span,
                    });
                }
                "async" if self.peek_at(1).is_word("function") && !self.peek_at(1).had_newline_before => {
                    self.bump();
                    let func = self.parse_function(true, true)?;
                    let span = func.span;
                    return Ok(Statement {
                        kind: StatementKind::FunctionDeclaration(func),
                        span,
                    });
                }
                "class" => {
                    let class = self.parse_class(false, Vec::new())?;
                    let span = class.span;
                    return Ok(Statement {
                        kind: StatementKind::ClassDeclaration(class),
                        span,
                    });
                }
                "if" => return self.parse_if_statement(),
                "for" => return self.parse_for_statement(),
                "while" => return self.parse_while_statement(),
                "do" => return self.parse_do_while_statement(),
                "switch" => return self.parse_switch_statement(),
                "try" => return self.parse_try_statement(),
                "return" => return self.parse_return_statement(),
                "throw" => return self.parse_throw_statement(),
                "break" | "continue" => return self.parse_break_continue(word == "break"),
                "debugger" => {
                    self.bump();
                    self.consume_semicolon()?;
                    return Ok(Statement {
                        kind: StatementKind::Debugger,
                        span: self.span_from(start_idx),
                    });
                }
                "with" => return self.parse_with_statement(),
                "type"
                    if self.peek_at(1).word().is_some()
                        && matches!(
                            self.peek_at(2).kind,
                            TokenKind::Assign | TokenKind::Lt
                        ) =>
                {
                    return self.parse_type_alias(false);
                }
                "interface"
                    if self.peek_at(1).word().is_some()
                        && !self.peek_at(1).had_newline_before =>
                {
                    return self.parse_interface_declaration(false);
                }
                "enum" if self.peek_at(1).word().is_some() => {
                    let decl = self.parse_enum_declaration(false)?;
                    let span = decl.span;
                    return Ok(Statement {
                        kind: StatementKind::TsEnum(decl),
                        span,
                    });
                }
                "namespace" | "module" if self.peek_at(1).word().is_some() || matches!(self.peek_at(1).kind, TokenKind::String(_)) => {
                    return self.parse_module_declaration();
                }
                "declare" if !matches!(self.peek_at(1).kind, TokenKind::Assign | TokenKind::LParen | TokenKind::Dot) => {
                    self.bump();
                    let mut inner = self.parse_statement_inner(top_level)?;
                    match &mut inner.kind {
                        StatementKind::VariableDeclaration { declare, .. } => *declare = true,
                        StatementKind::FunctionDeclaration(f) => {
                            f.declare = true;
                            let span = inner.span;
                            let f = f.clone();
                            return Ok(Statement {
                                kind: StatementKind::TsDeclareFunction(f),
                                span,
                            });
                        }
                        StatementKind::ClassDeclaration(c) => c.declare = true,
                        StatementKind::TsTypeAlias(t) => t.declare = true,
                        StatementKind::TsInterface(i) => i.declare = true,
                        StatementKind::TsEnum(e) => e.declare = true,
                        StatementKind::TsModule(m) => m.declare = true,
                        _ => {}
                    }
                    inner.span = self.span_from(start_idx);
                    return Ok(inner);
                }
                _ => {}
            }
        }

        // Labeled statement: `identifier : statement`.
        if matches!(self.peek().kind, TokenKind::Identifier(_))
            && self.peek_at(1).kind == TokenKind::Colon
            && !self.peek_at(1).had_newline_before
        {
            let label = self.expect_identifier()?;
            self.bump(); // ':'
            let body = self.parse_statement(false)?;
            return Ok(Statement {
                kind: StatementKind::Labeled {
                    label,
                    body: Box::new(body),
                },
                span: self.span_from(start_idx),
            });
        }

        let expr = self.parse_expression()?;
        self.consume_semicolon()?;
        Ok(Statement {
            kind: StatementKind::Expression(expr),
            span: self.span_from(start_idx),
        })
    }

    fn parse_block(&mut self) -> Result<BlockStatement, TranspileError> {
        let start_idx = self.index;
        self.expect(TokenKind::LBrace, "Expected '{'")?;
        let mut body = Vec::new();
        while !self.at(TokenKind::RBrace) && !self.eof() {
            let before = self.index;
            match self.parse_statement(false) {
                Ok(stmt) => body.push(stmt),
                Err(e) => {
                    if self.options.loose {
                        body.push(self.recover_statement(e, before));
                    } else {
                        return Err(e);
                    }
                }
            }
            if self.index == before {
                let tok = self.bump();
                body.push(Statement {
                    kind: StatementKind::Raw {
                        tokens: vec![tok.clone()],
                        error: Some("Parser made no progress".to_string()),
                        recovered: self.options.loose,
                    },
                    span: tok.span,
                });
            }
        }
        self.expect(TokenKind::RBrace, "Expected '}'")?;
        Ok(BlockStatement {
            body,
            span: self.span_from(start_idx),
        })
    }

    fn parse_decorators(&mut self) -> Result<Vec<Expression>, TranspileError> {
        let mut decorators = Vec::new();
        while self.eat(TokenKind::At) {
            let expr = self.parse_assignment_expression()?;
            decorators.push(expr);
        }
        Ok(decorators)
    }

    // -----------------------------------------------------------------
    // GTS definitions and attributes
    // -----------------------------------------------------------------

    fn parse_define_statement(&mut self) -> Result<GtsDefineStatement, TranspileError> {
        let start_idx = self.index;
        self.expect_word("define")?;
        let body = self.parse_named_attribute_definition()?;
        Ok(GtsDefineStatement {
            body,
            span: self.span_from(start_idx),
        })
    }

    fn parse_named_attribute_definition(
        &mut self,
    ) -> Result<GtsNamedAttributeDefinition, TranspileError> {
        let start_idx = self.index;
        let name = match self.peek().kind.clone() {
            TokenKind::String(s) => {
                let tok = self.bump();
                if s.starts_with('~') {
                    return Err(self.error_at_idx(
                        start_idx,
                        "Attribute name starts with '~' is reserved for internal use.",
                    ));
                }
                GtsAttributeName::Literal(Literal {
                    value: LiteralValue::String(s),
                    raw: Some(tok.text),
                    span: tok.span,
                })
            }
            TokenKind::Identifier(_) => {
                let id = self.expect_identifier()?;
                GtsAttributeName::Identifier(id)
            }
            _ => return Err(self.error_here("Expected attribute name")),
        };

        let body = self.parse_attribute_body()?;

        let mut binding_access_modifier = None;
        let mut binding_name = None;
        if self.eat_word("as") {
            if self.eat_word("public") {
                binding_access_modifier = Some(BindingAccessModifier::Public);
            } else if self.eat_word("protected") {
                binding_access_modifier = Some(BindingAccessModifier::Protected);
            } else if self.eat_word("private") {
                binding_access_modifier = Some(BindingAccessModifier::Private);
            }
            binding_name = Some(self.expect_identifier()?);
        }

        self.consume_semicolon()?;

        Ok(GtsNamedAttributeDefinition {
            name,
            body,
            binding_access_modifier,
            binding_name,
            span: self.span_from(start_idx),
        })
    }

    fn parse_attribute_body(&mut self) -> Result<GtsAttributeBody, TranspileError> {
        let start_idx = self.index;
        let positional_attributes = self.parse_positional_attribute_list()?;
        let named_attributes = if self.at(TokenKind::LBrace) {
            Some(self.parse_named_attribute_block()?)
        } else {
            None
        };
        Ok(GtsAttributeBody {
            positional_attributes,
            named_attributes,
            span: self.span_from(start_idx),
        })
    }

    fn parse_positional_attribute_list(
        &mut self,
    ) -> Result<GtsPositionalAttributeList, TranspileError> {
        let start_idx = self.index;
        let mut attributes = Vec::new();
        let mut first = true;
        loop {
            if self.at(TokenKind::LBrace)
                || self.at(TokenKind::Semi)
                || self.eof()
                || self.at_word("as")
                || self.peek().had_newline_before
            {
                break;
            }
            if !first {
                if !self.eat(TokenKind::Comma) {
                    return Err(self.error_here("Expected ',' between positional attributes"));
                }
                if self.at(TokenKind::LBrace) {
                    break;
                }
            } else {
                first = false;
            }
            let attr = self.parse_attribute_expression()?;
            attributes.push(attr);
        }
        Ok(GtsPositionalAttributeList {
            attributes,
            span: self.span_from(start_idx),
        })
    }

    fn parse_attribute_expression(&mut self) -> Result<Expression, TranspileError> {
        let start_idx = self.index;
        if self.at(TokenKind::LBrace) {
            return Err(self.error_here("Expected attribute expression, got '{'."));
        }
        if self.at(TokenKind::Colon) {
            self.bump();
            return self.parse_shortcut_function(start_idx);
        }
        if self.options.allow_empty_positional_attribute
            && (self.at(TokenKind::Comma)
                || self.at(TokenKind::RBrace)
                || self.at(TokenKind::Semi)
                || self.at_word("as"))
        {
            let span = self.prev().map(|t| t.span).unwrap_or(self.peek().span);
            let mut id = Identifier::new("✖", span);
            id.is_dummy = true;
            return Ok(Expression::new(ExpressionKind::Identifier(id), span));
        }
        // The original grammar only parses ExprSubscripts here (so that
        // `id 1 as Name` leaves `as` for the binding clause). We additionally
        // allow unary +/- around a literal for convenience.
        let expr = if self.at(TokenKind::Minus) || self.at(TokenKind::Plus) {
            let op_tok = self.bump();
            let arg = self.parse_expr_subscripts()?;
            let op = match op_tok.kind {
                TokenKind::Minus => "-",
                _ => "+",
            };
            Expression::new(
                ExpressionKind::Unary(UnaryExpression {
                    operator: op.to_string(),
                    prefix: true,
                    argument: Box::new(arg),
                    span: self.span_from(start_idx),
                }),
                self.span_from(start_idx),
            )
        } else {
            self.parse_expr_subscripts()?
        };
        Ok(expr)
    }

    fn parse_named_attribute_block(&mut self) -> Result<GtsNamedAttributeBlock, TranspileError> {
        let start_idx = self.index;
        self.expect(TokenKind::LBrace, "Expected '{'")?;
        let mut attributes = Vec::new();
        let mut direct_action = None;
        while !self.at(TokenKind::RBrace) && !self.eof() {
            let is_direct = self.at(TokenKind::Colon)
                || self
                    .peek()
                    .word()
                    .map(is_special_identifier)
                    .unwrap_or(false);
            if is_direct {
                direct_action = Some(self.parse_direct_function()?);
                break;
            }
            attributes.push(self.parse_named_attribute_definition()?);
        }
        self.expect(TokenKind::RBrace, "Expected '}'")?;
        Ok(GtsNamedAttributeBlock {
            attributes,
            direct_action,
            span: self.span_from(start_idx),
        })
    }

    fn parse_direct_function(&mut self) -> Result<GtsDirectFunction, TranspileError> {
        let start_idx = self.index;
        let old_shortcut = self.shortcut_context;
        self.shortcut_context = true;
        let mut body = Vec::new();
        while !self.at(TokenKind::RBrace) && !self.eof() {
            let before = self.index;
            match self.parse_statement(false) {
                Ok(stmt) => {
                    if matches!(stmt.kind, StatementKind::Define(_)) {
                        return Err(self.error_at_idx(
                            before,
                            "DefineStatement is not allowed in direct function.",
                        ));
                    }
                    body.push(stmt);
                }
                Err(e) => {
                    if self.options.loose {
                        body.push(self.recover_statement(e, before));
                    } else {
                        self.shortcut_context = old_shortcut;
                        return Err(e);
                    }
                }
            }
            if self.index == before {
                let tok = self.bump();
                body.push(Statement {
                    kind: StatementKind::Raw {
                        tokens: vec![tok.clone()],
                        error: Some("Parser made no progress".to_string()),
                        recovered: self.options.loose,
                    },
                    span: tok.span,
                });
            }
        }
        self.shortcut_context = old_shortcut;
        Ok(GtsDirectFunction {
            body,
            span: self.span_from(start_idx),
        })
    }

    fn parse_shortcut_function(&mut self, start_idx: usize) -> Result<Expression, TranspileError> {
        let mut return_type = None;
        if self.at(TokenKind::Lt) {
            let rt_start = self.index;
            self.bump();
            let ty = self.parse_type()?;
            self.eat_type_gt()?;
            return_type = Some(TypeAnnotation {
                type_annotation: Box::new(ty),
                span: self.span_from(rt_start),
            });
        }
        let old_shortcut = self.shortcut_context;
        self.shortcut_context = true;
        let result = (|| -> Result<GtsShortcutFunctionExpression, TranspileError> {
            if self.at(TokenKind::LParen) {
                self.bump();
                let expr = self.parse_expression()?;
                self.expect(TokenKind::RParen, "Expected ')' after shortcut expression")?;
                Ok(GtsShortcutFunctionExpression {
                    body: ShortcutBody::Expression(Box::new(expr)),
                    expression: true,
                    return_type: return_type.clone(),
                    span: self.span_from(start_idx),
                })
            } else if self.at(TokenKind::LBrace) {
                let block = self.parse_block()?;
                Ok(GtsShortcutFunctionExpression {
                    body: ShortcutBody::Block(block),
                    expression: false,
                    return_type: return_type.clone(),
                    span: self.span_from(start_idx),
                })
            } else {
                Err(self.error_here("Expected '(' or '{' after ':'"))
            }
        })();
        self.shortcut_context = old_shortcut;
        let shortcut = result?;
        let span = shortcut.span;
        Ok(Expression::new(
            ExpressionKind::GtsShortcutFunction(shortcut),
            span,
        ))
    }

    // -----------------------------------------------------------------
    // Imports / exports / TS declarations
    // -----------------------------------------------------------------

    fn parse_import_declaration(&mut self) -> Result<ImportDeclaration, TranspileError> {
        let start_idx = self.index;
        self.expect_word("import")?;
        let mut import_kind = ImportKind::Value;
        if self.at_word("type") && !self.peek_at(1).is_word("from") {
            self.bump();
            import_kind = ImportKind::Type;
        }

        let mut specifiers = Vec::new();
        if let TokenKind::String(_) = self.peek().kind {
            let source = self.expect_string_literal()?;
            let attributes = self.parse_import_attributes()?;
            self.consume_semicolon()?;
            return Ok(ImportDeclaration {
                specifiers,
                source,
                import_kind,
                attributes,
                span: self.span_from(start_idx),
            });
        }

        if matches!(self.peek().kind, TokenKind::Identifier(_)) && !self.at_word("from") {
            let local = self.expect_identifier()?;
            let span = local.span;
            specifiers.push(ImportSpecifier::Default {
                local,
                import_kind,
                span,
            });
            if self.eat(TokenKind::Comma) {
                // continue with namespace/named specifiers
            } else {
                self.expect_word("from")?;
                let source = self.expect_string_literal()?;
                let attributes = self.parse_import_attributes()?;
                self.consume_semicolon()?;
                return Ok(ImportDeclaration {
                    specifiers,
                    source,
                    import_kind,
                    attributes,
                    span: self.span_from(start_idx),
                });
            }
        }

        if self.eat(TokenKind::Star) {
            self.expect_word("as")?;
            let local = self.expect_identifier()?;
            let span = local.span;
            specifiers.push(ImportSpecifier::Namespace {
                local,
                import_kind,
                span,
            });
        } else if self.eat(TokenKind::LBrace) {
            while !self.at(TokenKind::RBrace) && !self.eof() {
                let spec_start = self.index;
                let mut spec_kind = import_kind;
                if self.at_word("type")
                    && !matches!(self.peek_at(1).kind, TokenKind::Comma | TokenKind::RBrace)
                    && !self.peek_at(1).is_word("as")
                {
                    self.bump();
                    spec_kind = ImportKind::Type;
                }
                let imported = self.expect_identifier_name()?;
                let local = if self.eat_word("as") {
                    Some(self.expect_identifier()?)
                } else {
                    None
                };
                let span = self.span_from(spec_start);
                specifiers.push(ImportSpecifier::Named {
                    imported,
                    local,
                    import_kind: spec_kind,
                    span,
                });
                if !self.eat(TokenKind::Comma) {
                    break;
                }
            }
            self.expect(TokenKind::RBrace, "Expected '}' after import specifiers")?;
        } else if let TokenKind::String(_) = self.peek().kind {
            let source = self.expect_string_literal()?;
            let attributes = self.parse_import_attributes()?;
            self.consume_semicolon()?;
            return Ok(ImportDeclaration {
                specifiers,
                source,
                import_kind,
                attributes,
                span: self.span_from(start_idx),
            });
        }

        if !self.eat_word("from") {
            // Side-effect import `import "mod";` may already have been handled.
            if specifiers.is_empty() {
                let source = self.expect_string_literal()?;
                let attributes = self.parse_import_attributes()?;
                self.consume_semicolon()?;
                return Ok(ImportDeclaration {
                    specifiers,
                    source,
                    import_kind,
                    attributes,
                    span: self.span_from(start_idx),
                });
            }
            return Err(self.error_here("Expected 'from' in import declaration"));
        }
        let source = self.expect_string_literal()?;
        let attributes = self.parse_import_attributes()?;
        self.consume_semicolon()?;
        Ok(ImportDeclaration {
            specifiers,
            source,
            import_kind,
            attributes,
            span: self.span_from(start_idx),
        })
    }

    fn parse_import_attributes(&mut self) -> Result<Vec<(String, Literal)>, TranspileError> {
        let mut attributes = Vec::new();
        if self.at_word("with") || self.at_word("assert") {
            self.bump();
            self.expect(TokenKind::LBrace, "Expected '{' for import attributes")?;
            while !self.at(TokenKind::RBrace) && !self.eof() {
                let key = match &self.peek().kind {
                    TokenKind::Identifier(s) | TokenKind::String(s) => s.clone(),
                    _ => return Err(self.error_here("Expected import attribute key")),
                };
                self.bump();
                self.expect(TokenKind::Colon, "Expected ':' in import attributes")?;
                let value = self.expect_string_literal()?;
                attributes.push((key, value));
                if !self.eat(TokenKind::Comma) {
                    break;
                }
            }
            self.expect(TokenKind::RBrace, "Expected '}' after import attributes")?;
        }
        Ok(attributes)
    }

    fn parse_export_declaration(&mut self) -> Result<Statement, TranspileError> {
        let start_idx = self.index;
        self.expect_word("export")?;
        let mut export_kind = ImportKind::Value;
        if self.at_word("type") {
            match self.peek_at(1).kind {
                TokenKind::LBrace | TokenKind::Star => {
                    self.bump();
                    export_kind = ImportKind::Type;
                }
                TokenKind::Identifier(_) => {
                    // `export type Foo = ...`
                    self.bump();
                    return self.parse_type_alias_after_keyword(ImportKind::Type, start_idx);
                }
                _ => {}
            }
        }

        if self.at_word("default") {
            self.bump();
            let decl = if self.at_word("function")
                || (self.at_word("async") && self.peek_at(1).is_word("function"))
                || self.at_word("class")
                || self.at_word("interface")
            {
                let stmt = self.parse_statement_inner(true)?;
                ExportDefaultDeclarationKind::Declaration(Box::new(stmt))
            } else {
                let expr = self.parse_assignment_expression()?;
                self.consume_semicolon()?;
                ExportDefaultDeclarationKind::Expression(expr)
            };
            let span = self.span_from(start_idx);
            return Ok(Statement {
                kind: StatementKind::ExportDefault(ExportDefaultDeclaration {
                    declaration: decl,
                    export_kind,
                    span,
                }),
                span,
            });
        }

        if self.eat(TokenKind::Star) {
            let exported = if self.eat_word("as") {
                Some(self.expect_identifier_name()?)
            } else {
                None
            };
            self.expect_word("from")?;
            let source = self.expect_string_literal()?;
            let _ = self.parse_import_attributes()?;
            self.consume_semicolon()?;
            let span = self.span_from(start_idx);
            return Ok(Statement {
                kind: StatementKind::ExportAll(ExportAllDeclaration {
                    exported,
                    source,
                    export_kind,
                    span,
                }),
                span,
            });
        }

        if self.eat(TokenKind::LBrace) {
            let mut specifiers = Vec::new();
            while !self.at(TokenKind::RBrace) && !self.eof() {
                let spec_start = self.index;
                let mut spec_kind = export_kind;
                if self.at_word("type")
                    && !matches!(self.peek_at(1).kind, TokenKind::Comma | TokenKind::RBrace)
                    && !self.peek_at(1).is_word("as")
                {
                    self.bump();
                    spec_kind = ImportKind::Type;
                }
                let local = self.expect_identifier_name()?;
                let exported = if self.eat_word("as") {
                    self.expect_identifier_name()?
                } else {
                    local.clone()
                };
                specifiers.push(ExportSpecifier {
                    local,
                    exported,
                    export_kind: spec_kind,
                    span: self.span_from(spec_start),
                });
                if !self.eat(TokenKind::Comma) {
                    break;
                }
            }
            self.expect(TokenKind::RBrace, "Expected '}' after export specifiers")?;
            let source = if self.eat_word("from") {
                Some(self.expect_string_literal()?)
            } else {
                None
            };
            if source.is_some() {
                let _ = self.parse_import_attributes()?;
            }
            self.consume_semicolon()?;
            let span = self.span_from(start_idx);
            return Ok(Statement {
                kind: StatementKind::ExportNamed(ExportNamedDeclaration {
                    declaration: None,
                    specifiers,
                    source,
                    export_kind,
                    span,
                }),
                span,
            });
        }

        // `export <declaration>`
        let declaration = self.parse_statement_inner(true)?;
        let span = self.span_from(start_idx);
        Ok(Statement {
            kind: StatementKind::ExportNamed(ExportNamedDeclaration {
                declaration: Some(Box::new(declaration)),
                specifiers: Vec::new(),
                source: None,
                export_kind,
                span,
            }),
            span,
        })
    }

    fn parse_type_alias_after_keyword(
        &mut self,
        export_kind: ImportKind,
        start_idx: usize,
    ) -> Result<Statement, TranspileError> {
        // `export type Foo = ...` consumed `type` already.
        let id_start = self.index;
        let id = self.expect_identifier()?;
        let type_parameters = if self.at(TokenKind::Lt) {
            self.parse_type_parameters()?
        } else {
            Vec::new()
        };
        self.expect(TokenKind::Assign, "Expected '=' in type alias")?;
        let type_annotation = self.parse_type()?;
        self.consume_semicolon()?;
        let inner = Statement {
            kind: StatementKind::TsTypeAlias(TsTypeAliasDeclaration {
                id,
                type_parameters,
                type_annotation,
                declare: false,
                span: self.span_from(id_start),
            }),
            span: self.span_from(id_start),
        };
        let span = self.span_from(start_idx);
        Ok(Statement {
            kind: StatementKind::ExportNamed(ExportNamedDeclaration {
                declaration: Some(Box::new(inner)),
                specifiers: Vec::new(),
                source: None,
                export_kind,
                span,
            }),
            span,
        })
    }

    fn parse_type_alias(&mut self, declare: bool) -> Result<Statement, TranspileError> {
        let start_idx = self.index;
        self.expect_word("type")?;
        let id = self.expect_identifier()?;
        let type_parameters = if self.at(TokenKind::Lt) {
            self.parse_type_parameters()?
        } else {
            Vec::new()
        };
        self.expect(TokenKind::Assign, "Expected '=' in type alias")?;
        let type_annotation = self.parse_type()?;
        self.consume_semicolon()?;
        let span = self.span_from(start_idx);
        Ok(Statement {
            kind: StatementKind::TsTypeAlias(TsTypeAliasDeclaration {
                id,
                type_parameters,
                type_annotation,
                declare,
                span,
            }),
            span,
        })
    }

    fn parse_interface_declaration(&mut self, declare: bool) -> Result<Statement, TranspileError> {
        let start_idx = self.index;
        self.expect_word("interface")?;
        let id = self.expect_identifier()?;
        let type_parameters = if self.at(TokenKind::Lt) {
            self.parse_type_parameters()?
        } else {
            Vec::new()
        };
        let mut extends = Vec::new();
        if self.eat_word("extends") {
            loop {
                extends.push(self.parse_type()?);
                if !self.eat(TokenKind::Comma) {
                    break;
                }
            }
        }
        let body = self.parse_type_members_block()?;
        let span = self.span_from(start_idx);
        Ok(Statement {
            kind: StatementKind::TsInterface(TsInterfaceDeclaration {
                id,
                type_parameters,
                extends,
                body,
                declare,
                span,
            }),
            span,
        })
    }

    fn parse_enum_declaration(&mut self, const_: bool) -> Result<TsEnumDeclaration, TranspileError> {
        let start_idx = self.index;
        self.expect_word("enum")?;
        let id = self.expect_identifier()?;
        self.expect(TokenKind::LBrace, "Expected '{' after enum name")?;
        let mut members = Vec::new();
        while !self.at(TokenKind::RBrace) && !self.eof() {
            let m_start = self.index;
            let name = match &self.peek().kind {
                TokenKind::Identifier(s) | TokenKind::String(s) => s.clone(),
                _ => return Err(self.error_here("Expected enum member name")),
            };
            let tok = self.bump();
            let member_id = Identifier::new(name, tok.span);
            let initializer = if self.eat(TokenKind::Assign) {
                Some(self.parse_assignment_expression()?)
            } else {
                None
            };
            members.push(TsEnumMember {
                id: member_id,
                initializer,
                span: self.span_from(m_start),
            });
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        self.expect(TokenKind::RBrace, "Expected '}' after enum")?;
        Ok(TsEnumDeclaration {
            id,
            members,
            const_,
            declare: false,
            span: self.span_from(start_idx),
        })
    }

    fn parse_module_declaration(&mut self) -> Result<Statement, TranspileError> {
        let start_idx = self.index;
        self.bump(); // namespace / module
        let id = self.expect_identifier_name()?;
        // Nested dotted namespaces `namespace A.B {}` are flattened.
        self.expect(TokenKind::LBrace, "Expected '{' after namespace name")?;
        let mut body = Vec::new();
        while !self.at(TokenKind::RBrace) && !self.eof() {
            body.push(self.parse_statement(false)?);
        }
        self.expect(TokenKind::RBrace, "Expected '}' after namespace body")?;
        let span = self.span_from(start_idx);
        Ok(Statement {
            kind: StatementKind::TsModule(TsModuleDeclaration {
                id,
                body,
                declare: false,
                span,
            }),
            span,
        })
    }

    // -----------------------------------------------------------------
    // Control flow statements
    // -----------------------------------------------------------------

    fn parse_if_statement(&mut self) -> Result<Statement, TranspileError> {
        let start_idx = self.index;
        self.expect_word("if")?;
        self.expect(TokenKind::LParen, "Expected '(' after if")?;
        let test = self.parse_expression()?;
        self.expect(TokenKind::RParen, "Expected ')' after if condition")?;
        let consequent = self.parse_statement(false)?;
        let alternate = if self.eat_word("else") {
            Some(Box::new(self.parse_statement(false)?))
        } else {
            None
        };
        Ok(Statement {
            kind: StatementKind::If {
                test,
                consequent: Box::new(consequent),
                alternate,
            },
            span: self.span_from(start_idx),
        })
    }

    fn parse_for_statement(&mut self) -> Result<Statement, TranspileError> {
        let start_idx = self.index;
        self.expect_word("for")?;
        let is_await = self.eat_word("await");
        self.expect(TokenKind::LParen, "Expected '(' after for")?;

        if self.at(TokenKind::Semi) {
            self.bump();
            let test = if self.at(TokenKind::Semi) {
                None
            } else {
                Some(self.parse_expression()?)
            };
            self.expect(TokenKind::Semi, "Expected ';' in for loop")?;
            let update = if self.at(TokenKind::RParen) {
                None
            } else {
                Some(self.parse_expression()?)
            };
            self.expect(TokenKind::RParen, "Expected ')' in for loop")?;
            let body = self.parse_statement(false)?;
            return Ok(Statement {
                kind: StatementKind::For {
                    init: None,
                    test,
                    update,
                    body: Box::new(body),
                },
                span: self.span_from(start_idx),
            });
        }

        let old_disallow_in = self.disallow_in;
        self.disallow_in = true;
        let init_result = if self.at_word("const") || self.at_word("let") || self.at_word("var") {
            let kind = match self.peek().word().unwrap() {
                "const" => VarKind::Const,
                "let" => VarKind::Let,
                _ => VarKind::Var,
            };
            self.bump();
            let (decl_kind, declarations, _) = self.parse_var_declarators(kind, true)?;
            Ok(ForInit::VariableDeclaration {
                kind: decl_kind,
                declarations,
                declare: false,
            })
        } else {
            self.parse_expression().map(ForInit::Expression)
        };
        self.disallow_in = old_disallow_in;
        let init = init_result?;

        if self.eat_word("in") {
            let right = self.parse_expression()?;
            self.expect(TokenKind::RParen, "Expected ')' after for-in")?;
            let body = self.parse_statement(false)?;
            return Ok(Statement {
                kind: StatementKind::ForIn {
                    left: init,
                    right,
                    body: Box::new(body),
                },
                span: self.span_from(start_idx),
            });
        }
        if self.eat_word("of") {
            let right = self.parse_assignment_expression()?;
            self.expect(TokenKind::RParen, "Expected ')' after for-of")?;
            let body = self.parse_statement(false)?;
            return Ok(Statement {
                kind: StatementKind::ForOf {
                    left: init,
                    right,
                    body: Box::new(body),
                    is_await,
                },
                span: self.span_from(start_idx),
            });
        }

        self.expect(TokenKind::Semi, "Expected ';' after for initializer")?;
        let test = if self.at(TokenKind::Semi) {
            None
        } else {
            Some(self.parse_expression()?)
        };
        self.expect(TokenKind::Semi, "Expected ';' in for loop")?;
        let update = if self.at(TokenKind::RParen) {
            None
        } else {
            Some(self.parse_expression()?)
        };
        self.expect(TokenKind::RParen, "Expected ')' in for loop")?;
        let body = self.parse_statement(false)?;
        Ok(Statement {
            kind: StatementKind::For {
                init: Some(init),
                test,
                update,
                body: Box::new(body),
            },
            span: self.span_from(start_idx),
        })
    }

    fn parse_while_statement(&mut self) -> Result<Statement, TranspileError> {
        let start_idx = self.index;
        self.expect_word("while")?;
        self.expect(TokenKind::LParen, "Expected '(' after while")?;
        let test = self.parse_expression()?;
        self.expect(TokenKind::RParen, "Expected ')' after while condition")?;
        let body = self.parse_statement(false)?;
        Ok(Statement {
            kind: StatementKind::While {
                test,
                body: Box::new(body),
            },
            span: self.span_from(start_idx),
        })
    }

    fn parse_do_while_statement(&mut self) -> Result<Statement, TranspileError> {
        let start_idx = self.index;
        self.expect_word("do")?;
        let body = self.parse_statement(false)?;
        self.expect_word("while")?;
        self.expect(TokenKind::LParen, "Expected '(' after while")?;
        let test = self.parse_expression()?;
        self.expect(TokenKind::RParen, "Expected ')' after while condition")?;
        let _ = self.eat(TokenKind::Semi);
        Ok(Statement {
            kind: StatementKind::DoWhile {
                body: Box::new(body),
                test,
            },
            span: self.span_from(start_idx),
        })
    }

    fn parse_switch_statement(&mut self) -> Result<Statement, TranspileError> {
        let start_idx = self.index;
        self.expect_word("switch")?;
        self.expect(TokenKind::LParen, "Expected '(' after switch")?;
        let discriminant = self.parse_expression()?;
        self.expect(TokenKind::RParen, "Expected ')' after switch expression")?;
        self.expect(TokenKind::LBrace, "Expected '{' after switch")?;
        let mut cases = Vec::new();
        while !self.at(TokenKind::RBrace) && !self.eof() {
            let c_start = self.index;
            let test = if self.eat_word("case") {
                let expr = self.parse_expression()?;
                Some(expr)
            } else if self.eat_word("default") {
                None
            } else {
                return Err(self.error_here("Expected 'case' or 'default' in switch"));
            };
            self.expect(TokenKind::Colon, "Expected ':' after switch clause")?;
            let mut consequent = Vec::new();
            while !self.at(TokenKind::RBrace)
                && !self.at_word("case")
                && !self.at_word("default")
                && !self.eof()
            {
                consequent.push(self.parse_statement(false)?);
            }
            cases.push(SwitchCase {
                test,
                consequent,
                span: self.span_from(c_start),
            });
        }
        self.expect(TokenKind::RBrace, "Expected '}' after switch")?;
        Ok(Statement {
            kind: StatementKind::Switch {
                discriminant,
                cases,
            },
            span: self.span_from(start_idx),
        })
    }

    fn parse_try_statement(&mut self) -> Result<Statement, TranspileError> {
        let start_idx = self.index;
        self.expect_word("try")?;
        let block = self.parse_block()?;
        let handler = if self.eat_word("catch") {
            let c_start = self.index;
            let param = if self.eat(TokenKind::LParen) {
                let p = self.parse_pattern()?;
                self.expect(TokenKind::RParen, "Expected ')' after catch binding")?;
                Some(p)
            } else {
                None
            };
            let body = self.parse_block()?;
            Some(CatchClause {
                param,
                body,
                span: self.span_from(c_start),
            })
        } else {
            None
        };
        let finalizer = if self.eat_word("finally") {
            Some(self.parse_block()?)
        } else {
            None
        };
        if handler.is_none() && finalizer.is_none() {
            return Err(self.error_at_idx(start_idx, "Missing catch or finally after try"));
        }
        Ok(Statement {
            kind: StatementKind::Try {
                block,
                handler,
                finalizer,
            },
            span: self.span_from(start_idx),
        })
    }

    fn parse_return_statement(&mut self) -> Result<Statement, TranspileError> {
        let start_idx = self.index;
        self.expect_word("return")?;
        let argument = if self.at(TokenKind::Semi)
            || self.at(TokenKind::RBrace)
            || self.eof()
            || self.peek().had_newline_before
        {
            None
        } else {
            Some(self.parse_expression()?)
        };
        self.consume_semicolon()?;
        Ok(Statement {
            kind: StatementKind::Return(argument),
            span: self.span_from(start_idx),
        })
    }

    fn parse_throw_statement(&mut self) -> Result<Statement, TranspileError> {
        let start_idx = self.index;
        self.expect_word("throw")?;
        if self.peek().had_newline_before {
            return Err(self.error_here("Illegal newline after throw"));
        }
        let argument = self.parse_expression()?;
        self.consume_semicolon()?;
        Ok(Statement {
            kind: StatementKind::Throw(argument),
            span: self.span_from(start_idx),
        })
    }

    fn parse_break_continue(&mut self, is_break: bool) -> Result<Statement, TranspileError> {
        let start_idx = self.index;
        self.bump();
        let label = if !self.at(TokenKind::Semi)
            && !self.at(TokenKind::RBrace)
            && !self.eof()
            && !self.peek().had_newline_before
        {
            if matches!(self.peek().kind, TokenKind::Identifier(_)) {
                Some(self.expect_identifier()?)
            } else {
                None
            }
        } else {
            None
        };
        self.consume_semicolon()?;
        let kind = if is_break {
            StatementKind::Break(label)
        } else {
            StatementKind::Continue(label)
        };
        Ok(Statement {
            kind,
            span: self.span_from(start_idx),
        })
    }

    fn parse_with_statement(&mut self) -> Result<Statement, TranspileError> {
        let start_idx = self.index;
        self.expect_word("with")?;
        self.expect(TokenKind::LParen, "Expected '(' after with")?;
        let object = self.parse_expression()?;
        self.expect(TokenKind::RParen, "Expected ')' after with object")?;
        let body = self.parse_statement(false)?;
        Ok(Statement {
            kind: StatementKind::With {
                object,
                body: Box::new(body),
            },
            span: self.span_from(start_idx),
        })
    }

    // -----------------------------------------------------------------
    // Variable declarations / patterns
    // -----------------------------------------------------------------

    fn parse_var_declaration(
        &mut self,
        consume_semi: bool,
        in_for: bool,
    ) -> Result<(VarKind, Vec<VariableDeclarator>, Span), TranspileError> {
        let start_idx = self.index;
        let kind = match self.peek().word() {
            Some("const") => VarKind::Const,
            Some("let") => VarKind::Let,
            Some("var") => VarKind::Var,
            Some("using") => VarKind::Using,
            _ => return Err(self.error_here("Expected variable declaration")),
        };
        self.bump();
        let (kind, declarations, _) = self.parse_var_declarators(kind, in_for)?;
        if consume_semi {
            self.consume_semicolon()?;
        }
        Ok((kind, declarations, self.span_from(start_idx)))
    }

    fn parse_var_declarators(
        &mut self,
        kind: VarKind,
        in_for: bool,
    ) -> Result<(VarKind, Vec<VariableDeclarator>, Span), TranspileError> {
        let start_idx = self.index;
        let mut declarations = Vec::new();
        loop {
            let d_start = self.index;
            let id = self.parse_pattern()?;
            let init = if self.eat(TokenKind::Assign) {
                Some(self.parse_assignment_expression()?)
            } else {
                None
            };
            declarations.push(VariableDeclarator {
                id,
                init,
                definite: false,
                span: self.span_from(d_start),
            });
            if in_for && (self.at_word("in") || self.at_word("of")) {
                break;
            }
            if !self.eat(TokenKind::Comma) {
                break;
            }
            if self.at(TokenKind::Semi) || self.at(TokenKind::RBrace) || self.eof() {
                break;
            }
        }
        Ok((kind, declarations, self.span_from(start_idx)))
    }

    fn parse_pattern(&mut self) -> Result<Pattern, TranspileError> {
        let start_idx = self.index;
        let mut pat = if self.at(TokenKind::LBrace) {
            self.parse_object_pattern()?
        } else if self.at(TokenKind::LBracket) {
            self.parse_array_pattern()?
        } else if matches!(self.peek().kind, TokenKind::Identifier(_)) {
            let id = self.expect_identifier()?;
            let span = id.span;
            Pattern::new(PatternKind::Identifier(id), span)
        } else {
            return Err(self.error_here("Expected binding pattern"));
        };

        if self.at(TokenKind::Question) && !self.peek().had_newline_before {
            self.bump();
            pat.optional = true;
        }
        if self.at(TokenKind::Colon) && !self.peek().had_newline_before {
            let ann = self.parse_type_annotation()?;
            pat.type_annotation = Some(ann);
        }
        pat.span = self.span_from(start_idx);
        Ok(pat)
    }

    fn parse_binding_element(&mut self) -> Result<Pattern, TranspileError> {
        let start_idx = self.index;
        let left = self.parse_pattern()?;
        if self.eat(TokenKind::Assign) {
            let right = self.parse_assignment_expression()?;
            let span = self.span_from(start_idx);
            return Ok(Pattern {
                kind: PatternKind::Assignment(AssignmentPattern {
                    left: Box::new(left),
                    right: Box::new(right),
                }),
                type_annotation: None,
                optional: false,
                span,
            });
        }
        Ok(left)
    }

    fn parse_object_pattern(&mut self) -> Result<Pattern, TranspileError> {
        let start_idx = self.index;
        self.expect(TokenKind::LBrace, "Expected '{'")?;
        let mut properties = Vec::new();
        while !self.at(TokenKind::RBrace) && !self.eof() {
            let p_start = self.index;
            if self.at(TokenKind::Ellipsis) {
                self.bump();
                let argument = self.parse_pattern()?;
                let span = self.span_from(p_start);
                properties.push(PatternProperty::Rest(RestElement {
                    argument: Box::new(argument),
                    span,
                }));
            } else {
                let (key, computed) = self.parse_property_key(false)?;
                let (value, shorthand) = if self.eat(TokenKind::Colon) {
                    (self.parse_binding_element()?, false)
                } else {
                    let id = match &key {
                        PropertyKey::Identifier(id) => id.clone(),
                        _ => {
                            return Err(self.error_here(
                                "Expected ':' after non-identifier property in pattern",
                            ))
                        }
                    };
                    let mut value = Pattern::new(PatternKind::Identifier(id), key_span(&key));
                    if self.eat(TokenKind::Assign) {
                        let right = self.parse_assignment_expression()?;
                        let span = value.span.merge(right.span);
                        value = Pattern {
                            kind: PatternKind::Assignment(AssignmentPattern {
                                left: Box::new(value),
                                right: Box::new(right),
                            }),
                            type_annotation: None,
                            optional: false,
                            span,
                        };
                    }
                    (value, true)
                };
                properties.push(PatternProperty::Property {
                    key,
                    value,
                    shorthand,
                    computed,
                    span: self.span_from(p_start),
                });
            }
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        self.expect(TokenKind::RBrace, "Expected '}' in object pattern")?;
        Ok(Pattern::new(
            PatternKind::Object(ObjectPattern {
                properties,
                span: self.span_from(start_idx),
            }),
            self.span_from(start_idx),
        ))
    }

    fn parse_array_pattern(&mut self) -> Result<Pattern, TranspileError> {
        let start_idx = self.index;
        self.expect(TokenKind::LBracket, "Expected '['")?;
        let mut elements = Vec::new();
        while !self.at(TokenKind::RBracket) && !self.eof() {
            if self.at(TokenKind::Comma) {
                elements.push(None);
                self.bump();
                continue;
            }
            if self.at(TokenKind::Ellipsis) {
                let r_start = self.index;
                self.bump();
                let argument = self.parse_pattern()?;
                let span = self.span_from(r_start);
                elements.push(Some(Pattern::new(
                    PatternKind::Rest(RestElement {
                        argument: Box::new(argument),
                        span,
                    }),
                    span,
                )));
                let _ = self.eat(TokenKind::Comma);
                break;
            }
            elements.push(Some(self.parse_binding_element()?));
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        self.expect(TokenKind::RBracket, "Expected ']' in array pattern")?;
        Ok(Pattern::new(
            PatternKind::Array(ArrayPattern {
                elements,
                span: self.span_from(start_idx),
            }),
            self.span_from(start_idx),
        ))
    }

    // -----------------------------------------------------------------
    // Functions / classes
    // -----------------------------------------------------------------

    fn parse_function(
        &mut self,
        is_declaration: bool,
        is_async: bool,
    ) -> Result<Function, TranspileError> {
        let start_idx = self.index;
        self.expect_word("function")?;
        let generator = self.eat(TokenKind::Star);
        let id = if matches!(self.peek().kind, TokenKind::Identifier(_))
            && !self.at_word("is")
            && !self.at(TokenKind::LParen)
        {
            if self.at(TokenKind::LParen) {
                None
            } else {
                Some(self.expect_identifier()?)
            }
        } else {
            None
        };
        let type_parameters = if self.at(TokenKind::Lt) {
            self.parse_type_parameters()?
        } else {
            Vec::new()
        };
        let params = self.parse_parameters()?;
        let return_type = if self.at(TokenKind::Colon) {
            Some(self.parse_type_annotation()?)
        } else {
            None
        };
        let body = if self.at(TokenKind::LBrace) {
            Some(self.parse_block()?)
        } else {
            let _ = self.consume_semicolon();
            None
        };
        if is_declaration && id.is_none() {
            return Err(self.error_at_idx(start_idx, "Function declaration requires a name"));
        }
        Ok(Function {
            id,
            params,
            body,
            generator,
            is_async,
            return_type,
            type_parameters,
            decorators: Vec::new(),
            declare: false,
            span: self.span_from(start_idx),
        })
    }

    fn parse_parameters(&mut self) -> Result<Vec<Pattern>, TranspileError> {
        self.expect(TokenKind::LParen, "Expected '(' before parameters")?;
        let mut params = Vec::new();
        while !self.at(TokenKind::RParen) && !self.eof() {
            // Skip TS parameter modifiers (`public`, `private`, ...).
            loop {
                if self.at_word("public")
                    || self.at_word("private")
                    || self.at_word("protected")
                    || self.at_word("readonly")
                    || self.at_word("override")
                {
                    if matches!(
                        self.peek_at(1).kind,
                        TokenKind::Comma | TokenKind::RParen | TokenKind::Colon | TokenKind::Assign
                    ) {
                        break;
                    }
                    self.bump();
                } else {
                    break;
                }
            }
            if self.at(TokenKind::Ellipsis) {
                let r_start = self.index;
                self.bump();
                let argument = self.parse_pattern()?;
                let span = self.span_from(r_start);
                params.push(Pattern::new(
                    PatternKind::Rest(RestElement {
                        argument: Box::new(argument),
                        span,
                    }),
                    span,
                ));
            } else {
                params.push(self.parse_binding_element()?);
            }
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        self.expect(TokenKind::RParen, "Expected ')' after parameters")?;
        Ok(params)
    }

    fn parse_class(
        &mut self,
        is_expression: bool,
        decorators: Vec<Expression>,
    ) -> Result<Class, TranspileError> {
        let start_idx = self.index;
        self.expect_word("class")?;
        let id = if matches!(self.peek().kind, TokenKind::Identifier(_))
            && !self.at_word("extends")
            && !self.at_word("implements")
        {
            Some(self.expect_identifier()?)
        } else {
            None
        };
        if !is_expression && id.is_none() {
            return Err(self.error_at_idx(start_idx, "Class declaration requires a name"));
        }
        let type_parameters = if self.at(TokenKind::Lt) {
            self.parse_type_parameters()?
        } else {
            Vec::new()
        };
        let mut super_class = None;
        let mut super_type_arguments = Vec::new();
        if self.eat_word("extends") {
            let base = self.parse_expr_subscripts()?;
            super_class = Some(Box::new(base));
            // `extends` expression already may include `<...>` as generic call
            // only when followed by `(`; class heritage generic args are rare
            // and parsed as type args if present.
            if self.at(TokenKind::Lt) {
                let save = self.index;
                let log_len = self.split_log.len();
                self.bump();
                if let Ok(mut args) = self.parse_type_arguments_after_lt() {
                    if !args.is_empty() {
                        super_type_arguments.append(&mut args);
                    }
                } else {
                    self.index = save;
                    self.rollback_splits(log_len);
                }
            }
        }
        let mut implements = Vec::new();
        if self.eat_word("implements") {
            loop {
                implements.push(self.parse_type()?);
                if !self.eat(TokenKind::Comma) {
                    break;
                }
            }
        }
        self.expect(TokenKind::LBrace, "Expected '{' in class body")?;
        let mut body = Vec::new();
        while !self.at(TokenKind::RBrace) && !self.eof() {
            if self.eat(TokenKind::Semi) {
                continue;
            }
            let m_start = self.index;
            let member_decorators = if self.at(TokenKind::At) {
                self.parse_decorators()?
            } else {
                Vec::new()
            };
            if self.at_word("static") && self.peek_at(1).kind == TokenKind::LBrace {
                self.bump();
                let block = self.parse_block()?;
                body.push(ClassMember::StaticBlock(block));
                continue;
            }
            let mut static_ = false;
            let mut accessibility = None;
            let mut readonly = false;
            let mut abstract_ = false;
            let mut override_ = false;
            let mut declare = false;
            let mut accessor = false;
            let mut is_async = false;
            let mut method_kind = MethodKind::Method;
            let mut generator = false;

            loop {
                let word = match self.peek().word() {
                    Some(w) => w.to_string(),
                    None => break,
                };
                let next_is_member_start = !matches!(
                    self.peek_at(1).kind,
                    TokenKind::LParen
                        | TokenKind::Assign
                        | TokenKind::Semi
                        | TokenKind::RBrace
                        | TokenKind::Colon
                        | TokenKind::Question
                        | TokenKind::Bang
                ) || matches!(self.peek_at(1).kind, TokenKind::LBracket);
                let is_modifier = matches!(
                    word.as_str(),
                    "static"
                        | "public"
                        | "private"
                        | "protected"
                        | "readonly"
                        | "abstract"
                        | "override"
                        | "declare"
                        | "accessor"
                        | "async"
                        | "get"
                        | "set"
                );
                if !is_modifier {
                    break;
                }
                if matches!(word.as_str(), "get" | "set")
                    && !matches!(
                        self.peek_at(1).kind,
                        TokenKind::Identifier(_) | TokenKind::String(_) | TokenKind::LBracket
                    )
                {
                    break;
                }
                if !next_is_member_start && !matches!(word.as_str(), "get" | "set" | "async") {
                    break;
                }
                self.bump();
                match word.as_str() {
                    "static" => static_ = true,
                    "public" => accessibility = Some(Accessibility::Public),
                    "private" => accessibility = Some(Accessibility::Private),
                    "protected" => accessibility = Some(Accessibility::Protected),
                    "readonly" => readonly = true,
                    "abstract" => abstract_ = true,
                    "override" => override_ = true,
                    "declare" => declare = true,
                    "accessor" => accessor = true,
                    "async" => is_async = true,
                    "get" => method_kind = MethodKind::Get,
                    "set" => method_kind = MethodKind::Set,
                    _ => {}
                }
            }
            if self.eat(TokenKind::Star) {
                generator = true;
            }
            let (key, computed) = self.parse_property_key(true)?;
            let mut optional = false;
            if self.eat(TokenKind::Question) {
                optional = true;
            }
            let mut definite = false;
            if self.eat(TokenKind::Bang) {
                definite = true;
            }
            let member_type_parameters = if self.at(TokenKind::Lt) {
                self.parse_type_parameters()?
            } else {
                Vec::new()
            };
            if self.at(TokenKind::LParen) {
                let kind = if let PropertyKey::Identifier(id) = &key {
                    if id.name == "constructor" {
                        MethodKind::Constructor
                    } else {
                        method_kind
                    }
                } else {
                    method_kind
                };
                let params = self.parse_parameters()?;
                let return_type = if self.at(TokenKind::Colon) {
                    Some(self.parse_type_annotation()?)
                } else {
                    None
                };
                let method_body = if self.at(TokenKind::LBrace) {
                    Some(self.parse_block()?)
                } else {
                    let _ = self.consume_semicolon();
                    None
                };
                let span = self.span_from(m_start);
                let func = Function {
                    id: None,
                    params,
                    body: method_body,
                    generator,
                    is_async,
                    return_type,
                    type_parameters: member_type_parameters,
                    decorators: member_decorators.clone(),
                    declare: false,
                    span,
                };
                body.push(ClassMember::Method {
                    key,
                    kind,
                    computed,
                    static_,
                    is_async,
                    value: func,
                    decorators: member_decorators,
                    accessibility,
                    abstract_,
                    override_,
                    optional,
                    span,
                });
            } else {
                let type_annotation = if self.at(TokenKind::Colon) {
                    Some(self.parse_type_annotation()?)
                } else {
                    None
                };
                let value = if self.eat(TokenKind::Assign) {
                    Some(self.parse_assignment_expression()?)
                } else {
                    None
                };
                self.consume_semicolon()?;
                let span = self.span_from(m_start);
                body.push(ClassMember::Property {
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
                });
            }
        }
        self.expect(TokenKind::RBrace, "Expected '}' after class body")?;
        Ok(Class {
            id,
            super_class,
            implements,
            super_type_arguments,
            type_parameters,
            body,
            decorators,
            declare: false,
            abstract_: false,
            span: self.span_from(start_idx),
        })
    }

    // -----------------------------------------------------------------
    // Expressions
    // -----------------------------------------------------------------

    fn parse_expression(&mut self) -> Result<Expression, TranspileError> {
        let start_idx = self.index;
        let first = self.parse_assignment_expression()?;
        if !self.at(TokenKind::Comma) {
            return Ok(first);
        }
        let mut expressions = vec![first];
        while self.eat(TokenKind::Comma) {
            expressions.push(self.parse_assignment_expression()?);
        }
        Ok(Expression::new(
            ExpressionKind::Sequence(SequenceExpression {
                expressions,
                span: self.span_from(start_idx),
            }),
            self.span_from(start_idx),
        ))
    }

    fn parse_assignment_expression(&mut self) -> Result<Expression, TranspileError> {
        // Arrow function forms.
        if self.at_word("async") && !self.peek_at(1).had_newline_before {
            if matches!(self.peek_at(1).kind, TokenKind::Identifier(_))
                && self.peek_at(2).kind == TokenKind::Arrow
                && !self.peek_at(2).had_newline_before
            {
                return self.parse_arrow_single(true);
            }
            if self.peek_at(1).kind == TokenKind::LParen && self.is_paren_arrow_at(1) {
                return self.parse_arrow_paren(true);
            }
        }
        if matches!(self.peek().kind, TokenKind::Identifier(_))
            && self.peek_at(1).kind == TokenKind::Arrow
            && !self.peek_at(1).had_newline_before
        {
            return self.parse_arrow_single(false);
        }
        if self.at(TokenKind::LParen) && self.is_paren_arrow_at(0) {
            return self.parse_arrow_paren(false);
        }

        let start_idx = self.index;
        let left = self.parse_conditional_expression()?;
        if let Some(op) = self.peek_assignment_operator() {
            self.bump();
            let right = self.parse_assignment_expression()?;
            let span = self.span_from(start_idx);
            return Ok(Expression::new(
                ExpressionKind::Assignment(AssignmentExpression {
                    operator: op.to_string(),
                    left: Box::new(left),
                    right: Box::new(right),
                    span,
                }),
                span,
            ));
        }
        Ok(left)
    }

    fn peek_assignment_operator(&self) -> Option<&'static str> {
        Some(match self.peek().kind {
            TokenKind::Assign => "=",
            TokenKind::PlusAssign => "+=",
            TokenKind::MinusAssign => "-=",
            TokenKind::StarAssign => "*=",
            TokenKind::SlashAssign => "/=",
            TokenKind::PercentAssign => "%=",
            TokenKind::StarStarAssign => "**=",
            TokenKind::LtLtAssign => "<<=",
            TokenKind::GtGtAssign => ">>=",
            TokenKind::GtGtGtAssign => ">>>=",
            TokenKind::AmpAssign => "&=",
            TokenKind::PipeAssign => "|=",
            TokenKind::CaretAssign => "^=",
            TokenKind::AmpAmpAssign => "&&=",
            TokenKind::PipePipeAssign => "||=",
            TokenKind::QuestionQuestionAssign => "??=",
            _ => return None,
        })
    }

    /// Checks whether a `(` at `offset` starts an arrow parameter list.
    fn is_paren_arrow_at(&self, offset: usize) -> bool {
        let mut i = self.index + offset;
        if !matches!(self.tokens.get(i).map(|t| &t.kind), Some(TokenKind::LParen)) {
            return false;
        }
        let mut depth = 0i32;
        while i < self.tokens.len() {
            match &self.tokens[i].kind {
                TokenKind::LParen => depth += 1,
                TokenKind::RParen => {
                    depth -= 1;
                    if depth == 0 {
                        i += 1;
                        break;
                    }
                }
                TokenKind::Eof => return false,
                _ => {}
            }
            i += 1;
        }
        if i >= self.tokens.len() {
            return false;
        }
        if self.tokens[i].kind == TokenKind::Arrow
            && !self.tokens[i].had_newline_before
        {
            return true;
        }
        // Optional return type annotation before `=>`.
        if self.tokens[i].kind == TokenKind::Colon {
            let mut angle = 0i32;
            let mut paren = 0i32;
            let mut bracket = 0i32;
            let mut brace = 0i32;
            let mut j = i + 1;
            while j < self.tokens.len() {
                match &self.tokens[j].kind {
                    TokenKind::Arrow if paren == 0 && bracket == 0 && brace == 0 && angle == 0 => {
                        return !self.tokens[j].had_newline_before
                    }
                    TokenKind::Lt => angle += 1,
                    TokenKind::Gt => angle -= 1,
                    TokenKind::GtGt => angle -= 2,
                    TokenKind::LParen => paren += 1,
                    TokenKind::RParen => paren -= 1,
                    TokenKind::LBracket => bracket += 1,
                    TokenKind::RBracket => bracket -= 1,
                    TokenKind::LBrace => brace += 1,
                    TokenKind::RBrace => brace -= 1,
                    TokenKind::Semi | TokenKind::Eof => return false,
                    _ => {}
                }
                j += 1;
            }
        }
        false
    }

    fn parse_arrow_single(&mut self, is_async: bool) -> Result<Expression, TranspileError> {
        let start_idx = self.index;
        if is_async {
            self.expect_word("async")?;
        }
        let id = self.expect_identifier()?;
        let param_span = id.span;
        let params = vec![Pattern::new(PatternKind::Identifier(id), param_span)];
        self.expect(TokenKind::Arrow, "Expected '=>'")?;
        let (body, expression) = self.parse_arrow_body()?;
        Ok(Expression::new(
            ExpressionKind::Arrow(ArrowFunctionExpression {
                params,
                body,
                expression,
                is_async,
                return_type: None,
                type_parameters: Vec::new(),
                span: self.span_from(start_idx),
            }),
            self.span_from(start_idx),
        ))
    }

    fn parse_arrow_paren(&mut self, is_async: bool) -> Result<Expression, TranspileError> {
        let start_idx = self.index;
        if is_async {
            self.expect_word("async")?;
        }
        let type_parameters = Vec::new();
        let params = self.parse_parameters()?;
        let return_type = if self.at(TokenKind::Colon) {
            Some(self.parse_type_annotation()?)
        } else {
            None
        };
        self.expect(TokenKind::Arrow, "Expected '=>' after arrow parameters")?;
        let (body, expression) = self.parse_arrow_body()?;
        Ok(Expression::new(
            ExpressionKind::Arrow(ArrowFunctionExpression {
                params,
                body,
                expression,
                is_async,
                return_type,
                type_parameters,
                span: self.span_from(start_idx),
            }),
            self.span_from(start_idx),
        ))
    }

    fn parse_arrow_body(&mut self) -> Result<(ArrowBody, bool), TranspileError> {
        if self.at(TokenKind::LBrace) {
            let block = self.parse_block()?;
            Ok((ArrowBody::Block(block), false))
        } else {
            let expr = self.parse_assignment_expression()?;
            Ok((ArrowBody::Expression(Box::new(expr)), true))
        }
    }

    fn parse_conditional_expression(&mut self) -> Result<Expression, TranspileError> {
        let start_idx = self.index;
        let test = self.parse_binary_expression(0)?;
        if self.eat(TokenKind::Question) {
            let consequent = self.parse_assignment_expression()?;
            self.expect(TokenKind::Colon, "Expected ':' in conditional expression")?;
            let alternate = self.parse_assignment_expression()?;
            let span = self.span_from(start_idx);
            return Ok(Expression::new(
                ExpressionKind::Conditional(ConditionalExpression {
                    test: Box::new(test),
                    consequent: Box::new(consequent),
                    alternate: Box::new(alternate),
                    span,
                }),
                span,
            ));
        }
        Ok(test)
    }

    fn peek_binary_operator(&self) -> Option<(&'static str, u8, bool, bool)> {
        // (operator, precedence, right_assoc, is_logical)
        let tok = self.peek();
        let result = match &tok.kind {
            TokenKind::QuestionQuestion => ("??", 1, false, true),
            TokenKind::PipePipe => ("||", 1, false, true),
            TokenKind::AmpAmp => ("&&", 2, false, true),
            TokenKind::Pipe => ("|", 3, false, false),
            TokenKind::Caret => ("^", 4, false, false),
            TokenKind::Amp => ("&", 5, false, false),
            TokenKind::EqEq => ("==", 6, false, false),
            TokenKind::NotEq => ("!=", 6, false, false),
            TokenKind::EqEqEq => ("===", 6, false, false),
            TokenKind::NotEqEq => ("!==", 6, false, false),
            TokenKind::Lt => ("<", 7, false, false),
            TokenKind::Gt => (">", 7, false, false),
            TokenKind::LtEq => ("<=", 7, false, false),
            TokenKind::GtEq => (">=", 7, false, false),
            TokenKind::LtLt => ("<<", 8, false, false),
            TokenKind::GtGt => (">>", 8, false, false),
            TokenKind::GtGtGt => (">>>", 8, false, false),
            TokenKind::Plus => ("+", 9, false, false),
            TokenKind::Minus => ("-", 9, false, false),
            TokenKind::Star => ("*", 10, false, false),
            TokenKind::Slash => ("/", 10, false, false),
            TokenKind::Percent => ("%", 10, false, false),
            TokenKind::StarStar => ("**", 11, true, false),
            TokenKind::Identifier(w) if w == "in" => {
                if self.disallow_in {
                    return None;
                }
                ("in", 7, false, false)
            }
            TokenKind::Identifier(w) if w == "instanceof" => ("instanceof", 7, false, false),
            _ => return None,
        };
        Some(result)
    }

    fn parse_binary_expression(&mut self, min_prec: u8) -> Result<Expression, TranspileError> {
        let start_idx = self.index;
        let mut left = self.parse_unary_expression()?;
        loop {
            // TypeScript `as` / `satisfies` casts at relational precedence.
            if min_prec <= 7
                && (self.at_word("as") || self.at_word("satisfies"))
                && !self.peek().had_newline_before
            {
                let is_as = self.at_word("as");
                self.bump();
                let ty = self.parse_type()?;
                let span = self.span_from(start_idx);
                let kind = if is_as {
                    ExpressionKind::TsAs {
                        expression: Box::new(left),
                        type_annotation: ty,
                    }
                } else {
                    ExpressionKind::TsSatisfies {
                        expression: Box::new(left),
                        type_annotation: ty,
                    }
                };
                left = Expression::new(kind, span);
                continue;
            }
            let Some((op, prec, right_assoc, logical)) = self.peek_binary_operator() else {
                break;
            };
            if prec < min_prec {
                break;
            }
            self.bump();
            let next_min = if right_assoc { prec } else { prec + 1 };
            let right = self.parse_binary_expression(next_min)?;
            let span = self.span_from(start_idx);
            left = if logical {
                Expression::new(
                    ExpressionKind::Logical(LogicalExpression {
                        operator: op.to_string(),
                        left: Box::new(left),
                        right: Box::new(right),
                        span,
                    }),
                    span,
                )
            } else {
                Expression::new(
                    ExpressionKind::Binary(BinaryExpression {
                        operator: op.to_string(),
                        left: Box::new(left),
                        right: Box::new(right),
                        span,
                    }),
                    span,
                )
            };
        }
        Ok(left)
    }

    fn parse_unary_expression(&mut self) -> Result<Expression, TranspileError> {
        let start_idx = self.index;
        if let Some(op) = match &self.peek().kind {
            TokenKind::Bang => Some("!"),
            TokenKind::Tilde => Some("~"),
            TokenKind::Plus => Some("+"),
            TokenKind::Minus => Some("-"),
            TokenKind::PlusPlus => Some("++"),
            TokenKind::MinusMinus => Some("--"),
            TokenKind::Identifier(w) if w == "typeof" => Some("typeof"),
            TokenKind::Identifier(w) if w == "void" => Some("void"),
            TokenKind::Identifier(w) if w == "delete" => Some("delete"),
            _ => None,
        } {
            self.bump();
            let arg = self.parse_unary_expression()?;
            let span = self.span_from(start_idx);
            if op == "++" || op == "--" {
                return Ok(Expression::new(
                    ExpressionKind::Update(UpdateExpression {
                        operator: op.to_string(),
                        prefix: true,
                        argument: Box::new(arg),
                        span,
                    }),
                    span,
                ));
            }
            return Ok(Expression::new(
                ExpressionKind::Unary(UnaryExpression {
                    operator: op.to_string(),
                    prefix: true,
                    argument: Box::new(arg),
                    span,
                }),
                span,
            ));
        }
        if self.at_word("await") && !self.peek_at(1).had_newline_before {
            self.bump();
            let arg = self.parse_unary_expression()?;
            let span = self.span_from(start_idx);
            return Ok(Expression::new(
                ExpressionKind::Await(Box::new(arg)),
                span,
            ));
        }
        if self.at_word("yield") {
            self.bump();
            let delegate = self.eat(TokenKind::Star);
            let argument = if self.at(TokenKind::Semi)
                || self.at(TokenKind::RBrace)
                || self.at(TokenKind::RParen)
                || self.eof()
                || self.peek().had_newline_before
            {
                None
            } else {
                Some(Box::new(self.parse_assignment_expression()?))
            };
            let span = self.span_from(start_idx);
            return Ok(Expression::new(
                ExpressionKind::Yield(YieldExpression {
                    argument,
                    delegate,
                    span,
                }),
                span,
            ));
        }
        if self.at_word("new") {
            if self.peek_at(1).kind == TokenKind::Dot {
                self.bump();
                self.bump();
                let prop = self.expect_identifier()?;
                let span = self.span_from(start_idx);
                return Ok(Expression::new(
                    ExpressionKind::MetaProperty {
                        meta: Identifier::new("new", self.span_from(start_idx)),
                        property: prop,
                    },
                    span,
                ));
            }
            let new_expr = self.parse_new_expression()?;
            return self.parse_postfix(new_expr);
        }

        let primary = self.parse_primary_expression()?;
        let mut expr = self.parse_postfix(primary)?;
        // Postfix update operator.
        if !self.peek().had_newline_before
            && (self.at(TokenKind::PlusPlus) || self.at(TokenKind::MinusMinus))
        {
            let op = self.bump();
            let op = match op.kind {
                TokenKind::PlusPlus => "++",
                _ => "--",
            };
            let span = self.span_from(start_idx);
            expr = Expression::new(
                ExpressionKind::Update(UpdateExpression {
                    operator: op.to_string(),
                    prefix: false,
                    argument: Box::new(expr),
                    span,
                }),
                span,
            );
        }
        Ok(expr)
    }

    fn parse_new_expression(&mut self) -> Result<Expression, TranspileError> {
        let start_idx = self.index;
        self.expect_word("new")?;
        let mut callee = self.parse_primary_expression()?;
        let mut type_arguments = Vec::new();
        loop {
            if self.eat(TokenKind::Dot) {
                let property = self.expect_member_property()?;
                let span = self.span_from(start_idx);
                callee = Expression::new(
                    ExpressionKind::Member(MemberExpression {
                        object: Box::new(callee),
                        property: Box::new(property),
                        computed: false,
                        optional: false,
                        span,
                    }),
                    span,
                );
            } else if self.eat(TokenKind::LBracket) {
                let property = self.parse_expression()?;
                self.expect(TokenKind::RBracket, "Expected ']'")?;
                let span = self.span_from(start_idx);
                callee = Expression::new(
                    ExpressionKind::Member(MemberExpression {
                        object: Box::new(callee),
                        property: Box::new(property),
                        computed: true,
                        optional: false,
                        span,
                    }),
                    span,
                );
            } else if self.at(TokenKind::Lt) {
                if let Some(args) = self.try_parse_call_type_arguments(true) {
                    type_arguments = args;
                }
                break;
            } else {
                break;
            }
        }
        let mut arguments = Vec::new();
        let mut l_paren_range = None;
        if self.at(TokenKind::LParen) {
            let open = self.bump();
            l_paren_range = Some((open.span.start, open.span.end));
            arguments = self.parse_arguments_after_lparen()?;
        }
        let span = self.span_from(start_idx);
        Ok(Expression::new(
            ExpressionKind::New(NewExpression {
                callee: Box::new(callee),
                arguments,
                type_arguments,
                l_paren_range,
                span,
            }),
            span,
        ))
    }

    fn parse_postfix(&mut self, mut expr: Expression) -> Result<Expression, TranspileError> {
        let chain_start = self.index;
        let mut saw_optional = false;
        loop {
            if self.at(TokenKind::QuestionDot) {
                saw_optional = true;
                self.bump();
                if self.at(TokenKind::LBracket) {
                    self.bump();
                    let property = self.parse_expression()?;
                    self.expect(TokenKind::RBracket, "Expected ']' after optional index")?;
                    let span = self.span_from(chain_start);
                    expr = Expression::new(
                        ExpressionKind::Member(MemberExpression {
                            object: Box::new(expr),
                            property: Box::new(property),
                            computed: true,
                            optional: true,
                            span,
                        }),
                        span,
                    );
                } else if self.at(TokenKind::LParen) {
                    let open = self.bump();
                    let l_paren_range = Some((open.span.start, open.span.end));
                    let arguments = self.parse_arguments_after_lparen()?;
                    let span = self.span_from(chain_start);
                    expr = Expression::new(
                        ExpressionKind::Call(CallExpression {
                            callee: Box::new(expr),
                            arguments,
                            optional: true,
                            type_arguments: Vec::new(),
                            l_paren_range,
                            span,
                        }),
                        span,
                    );
                } else {
                    let property = self.expect_member_property()?;
                    let span = self.span_from(chain_start);
                    expr = Expression::new(
                        ExpressionKind::Member(MemberExpression {
                            object: Box::new(expr),
                            property: Box::new(property),
                            computed: false,
                            optional: true,
                            span,
                        }),
                        span,
                    );
                }
                continue;
            }
            if self.eat(TokenKind::Dot) {
                let property = self.expect_member_property()?;
                let span = self.span_from(chain_start);
                expr = Expression::new(
                    ExpressionKind::Member(MemberExpression {
                        object: Box::new(expr),
                        property: Box::new(property),
                        computed: false,
                        optional: false,
                        span,
                    }),
                    span,
                );
                continue;
            }
            if self.eat(TokenKind::LBracket) {
                let property = self.parse_expression()?;
                self.expect(TokenKind::RBracket, "Expected ']'")?;
                let span = self.span_from(chain_start);
                expr = Expression::new(
                    ExpressionKind::Member(MemberExpression {
                        object: Box::new(expr),
                        property: Box::new(property),
                        computed: true,
                        optional: false,
                        span,
                    }),
                    span,
                );
                continue;
            }
            if self.at(TokenKind::Lt) {
                if let Some(args) = self.try_parse_call_type_arguments(false) {
                    if self.at(TokenKind::LParen) {
                        let open = self.bump();
                        let l_paren_range = Some((open.span.start, open.span.end));
                        let arguments = self.parse_arguments_after_lparen()?;
                        let span = self.span_from(chain_start);
                        expr = Expression::new(
                            ExpressionKind::Call(CallExpression {
                                callee: Box::new(expr),
                                arguments,
                                optional: false,
                                type_arguments: args,
                                l_paren_range,
                                span,
                            }),
                            span,
                        );
                        continue;
                    }
                    // Tagged template with type arguments.
                    if self.is_template_start() {
                        let quasi = self.parse_template_literal()?;
                        let span = self.span_from(chain_start);
                        let quasi = match quasi.kind {
                            ExpressionKind::Template(t) => t,
                            _ => unreachable!(),
                        };
                        expr = Expression::new(
                            ExpressionKind::TaggedTemplate(TaggedTemplateExpression {
                                tag: Box::new(expr),
                                quasi,
                                type_arguments: args,
                                span,
                            }),
                            span,
                        );
                        continue;
                    }
                    // Committed args but next token unexpected: leave expr as-is.
                }
            }
            if self.at(TokenKind::LParen) {
                let open = self.bump();
                let l_paren_range = Some((open.span.start, open.span.end));
                let arguments = self.parse_arguments_after_lparen()?;
                let span = self.span_from(chain_start);
                expr = Expression::new(
                    ExpressionKind::Call(CallExpression {
                        callee: Box::new(expr),
                        arguments,
                        optional: false,
                        type_arguments: Vec::new(),
                        l_paren_range,
                        span,
                    }),
                    span,
                );
                continue;
            }
            if self.is_template_start() {
                let quasi = self.parse_template_literal()?;
                let span = self.span_from(chain_start);
                let quasi = match quasi.kind {
                    ExpressionKind::Template(t) => t,
                    _ => unreachable!(),
                };
                expr = Expression::new(
                    ExpressionKind::TaggedTemplate(TaggedTemplateExpression {
                        tag: Box::new(expr),
                        quasi,
                        type_arguments: Vec::new(),
                        span,
                    }),
                    span,
                );
                continue;
            }
            if self.at(TokenKind::Bang) && !self.peek().had_newline_before {
                self.bump();
                let span = self.span_from(chain_start);
                expr = Expression::new(ExpressionKind::TsNonNull(Box::new(expr)), span);
                continue;
            }
            if !self.peek().had_newline_before
                && (self.at(TokenKind::PlusPlus) || self.at(TokenKind::MinusMinus))
            {
                let op = self.bump();
                let op = match op.kind {
                    TokenKind::PlusPlus => "++",
                    _ => "--",
                };
                let span = self.span_from(chain_start);
                expr = Expression::new(
                    ExpressionKind::Update(UpdateExpression {
                        operator: op.to_string(),
                        prefix: false,
                        argument: Box::new(expr),
                        span,
                    }),
                    span,
                );
                continue;
            }
            break;
        }
        if saw_optional {
            let span = expr.span;
            expr = Expression::new(ExpressionKind::Chain(Box::new(expr)), span);
        }
        Ok(expr)
    }

    fn parse_expr_subscripts(&mut self) -> Result<Expression, TranspileError> {
        let primary = self.parse_primary_expression()?;
        self.parse_postfix(primary)
    }

    fn expect_member_property(&mut self) -> Result<Expression, TranspileError> {
        match self.peek().kind.clone() {
            TokenKind::PrivateIdentifier(name) => {
                let tok = self.bump();
                let id = Identifier::new(name, tok.span);
                Ok(Expression::new(
                    ExpressionKind::Identifier(id),
                    tok.span,
                ))
            }
            TokenKind::Identifier(_) => {
                let id = self.expect_identifier()?;
                let span = id.span;
                Ok(Expression::new(ExpressionKind::Identifier(id), span))
            }
            _ => Err(self.error_here("Expected property name after '.'")),
        }
    }

    fn parse_arguments_after_lparen(&mut self) -> Result<Vec<CallArgument>, TranspileError> {
        let mut args = Vec::new();
        while !self.at(TokenKind::RParen) && !self.eof() {
            if self.at(TokenKind::Ellipsis) {
                let start_idx = self.index;
                self.bump();
                let argument = self.parse_assignment_expression()?;
                let span = self.span_from(start_idx);
                args.push(CallArgument::Spread(SpreadElement {
                    argument: Box::new(argument),
                    span,
                }));
            } else {
                args.push(CallArgument::Expression(
                    self.parse_assignment_expression()?,
                ));
            }
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        self.expect(TokenKind::RParen, "Expected ')' after arguments")?;
        Ok(args)
    }

    fn is_template_start(&self) -> bool {
        matches!(
            self.peek().kind,
            TokenKind::TemplateNoSub { .. } | TokenKind::TemplateHead { .. }
        )
    }

    fn parse_template_literal(&mut self) -> Result<Expression, TranspileError> {
        let start_idx = self.index;
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::TemplateNoSub { raw, cooked } => {
                self.bump();
                let quasi = TemplateElement {
                    raw,
                    cooked,
                    tail: true,
                    span: tok.span,
                };
                let span = self.span_from(start_idx);
                Ok(Expression::new(
                    ExpressionKind::Template(TemplateLiteral {
                        quasis: vec![quasi],
                        expressions: Vec::new(),
                        span,
                    }),
                    span,
                ))
            }
            TokenKind::TemplateHead { raw, cooked } => {
                self.bump();
                let mut quasis = vec![TemplateElement {
                    raw,
                    cooked,
                    tail: false,
                    span: tok.span,
                }];
                let mut expressions = Vec::new();
                loop {
                    let expr = self.parse_expression()?;
                    expressions.push(expr);
                    let next = self.peek().clone();
                    match next.kind {
                        TokenKind::TemplateMiddle { raw, cooked } => {
                            self.bump();
                            quasis.push(TemplateElement {
                                raw,
                                cooked,
                                tail: false,
                                span: next.span,
                            });
                        }
                        TokenKind::TemplateTail { raw, cooked } => {
                            self.bump();
                            quasis.push(TemplateElement {
                                raw,
                                cooked,
                                tail: true,
                                span: next.span,
                            });
                            break;
                        }
                        _ => {
                            return Err(self.error_here("Unterminated template literal"));
                        }
                    }
                }
                let span = self.span_from(start_idx);
                Ok(Expression::new(
                    ExpressionKind::Template(TemplateLiteral {
                        quasis,
                        expressions,
                        span,
                    }),
                    span,
                ))
            }
            _ => Err(self.error_here("Expected template literal")),
        }
    }

    fn parse_primary_expression(&mut self) -> Result<Expression, TranspileError> {
        let start_idx = self.index;
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Number(n) => {
                self.bump();
                Ok(Expression::new(
                    ExpressionKind::Literal(Literal {
                        value: LiteralValue::Number(n),
                        raw: Some(tok.text),
                        span: tok.span,
                    }),
                    tok.span,
                ))
            }
            TokenKind::BigInt(s) => {
                self.bump();
                Ok(Expression::new(
                    ExpressionKind::Literal(Literal {
                        value: LiteralValue::BigInt(s),
                        raw: Some(tok.text),
                        span: tok.span,
                    }),
                    tok.span,
                ))
            }
            TokenKind::String(s) => {
                self.bump();
                Ok(Expression::new(
                    ExpressionKind::Literal(Literal {
                        value: LiteralValue::String(s),
                        raw: Some(tok.text),
                        span: tok.span,
                    }),
                    tok.span,
                ))
            }
            TokenKind::RegExp { pattern, flags } => {
                self.bump();
                Ok(Expression::new(
                    ExpressionKind::Literal(Literal {
                        value: LiteralValue::RegExp { pattern, flags },
                        raw: Some(tok.text),
                        span: tok.span,
                    }),
                    tok.span,
                ))
            }
            TokenKind::TemplateNoSub { .. } | TokenKind::TemplateHead { .. } => {
                self.parse_template_literal()
            }
            TokenKind::LParen => {
                self.bump();
                let expr = self.parse_expression()?;
                self.expect(TokenKind::RParen, "Expected ')'")?;
                Ok(expr)
            }
            TokenKind::LBracket => self.parse_array_literal(),
            TokenKind::LBrace => self.parse_object_literal(),
            TokenKind::Colon => {
                if !self.shortcut_context {
                    return Err(self.error_here(
                        "ShortcutArgumentExpression ':' must be inside ShortcutFunction or DirectShortcutFunction.",
                    ));
                }
                self.bump();
                let property = if self.options.allow_empty_shortcut_member
                    && !matches!(self.peek().kind, TokenKind::Identifier(_))
                {
                    let span = self.prev().map(|t| t.span).unwrap_or(tok.span);
                    let mut id = Identifier::new("✖", span);
                    id.is_dummy = true;
                    id
                } else {
                    self.expect_identifier()?
                };
                let span = self.span_from(start_idx);
                Ok(Expression::new(
                    ExpressionKind::GtsShortcutArgument(GtsShortcutArgumentExpression {
                        property,
                        span,
                    }),
                    span,
                ))
            }
            TokenKind::Lt => {
                // Type assertion `<T>expr`.
                self.bump();
                let ty = self.parse_type()?;
                self.eat_type_gt()?;
                let expr = self.parse_unary_expression()?;
                let span = self.span_from(start_idx);
                Ok(Expression::new(
                    ExpressionKind::TsTypeAssertion {
                        type_annotation: ty,
                        expression: Box::new(expr),
                    },
                    span,
                ))
            }
            TokenKind::Identifier(ref word) if word == "this" => {
                self.bump();
                Ok(Expression::new(ExpressionKind::This, tok.span))
            }
            TokenKind::Identifier(ref word) if word == "super" => {
                self.bump();
                Ok(Expression::new(ExpressionKind::Super, tok.span))
            }
            TokenKind::Identifier(ref word) if word == "true" || word == "false" => {
                let value = word == "true";
                self.bump();
                Ok(Expression::new(
                    ExpressionKind::Literal(Literal {
                        value: LiteralValue::Boolean(value),
                        raw: Some(tok.text.clone()),
                        span: tok.span,
                    }),
                    tok.span,
                ))
            }
            TokenKind::Identifier(ref word) if word == "null" => {
                self.bump();
                Ok(Expression::new(
                    ExpressionKind::Literal(Literal {
                        value: LiteralValue::Null,
                        raw: Some(tok.text.clone()),
                        span: tok.span,
                    }),
                    tok.span,
                ))
            }
            TokenKind::Identifier(ref word) if word == "function" => {
                let func = self.parse_function(false, false)?;
                let span = func.span;
                Ok(Expression::new(ExpressionKind::Function(func), span))
            }
            TokenKind::Identifier(ref word)
                if word == "async" && self.peek_at(1).is_word("function") =>
            {
                self.bump();
                let func = self.parse_function(false, true)?;
                let span = func.span;
                Ok(Expression::new(ExpressionKind::Function(func), span))
            }
            TokenKind::Identifier(ref word) if word == "class" => {
                let class = self.parse_class(true, Vec::new())?;
                let span = class.span;
                Ok(Expression::new(ExpressionKind::Class(class), span))
            }
            TokenKind::Identifier(ref word) if word == "import" => {
                if self.peek_at(1).kind == TokenKind::LParen {
                    self.bump();
                    self.bump();
                    let source = self.parse_assignment_expression()?;
                    let options = if self.eat(TokenKind::Comma) {
                        if self.at(TokenKind::RParen) {
                            None
                        } else {
                            Some(Box::new(self.parse_assignment_expression()?))
                        }
                    } else {
                        None
                    };
                    self.expect(TokenKind::RParen, "Expected ')' after import()")?;
                    let span = self.span_from(start_idx);
                    return Ok(Expression::new(
                        ExpressionKind::Import(ImportExpression {
                            source: Box::new(source),
                            options,
                            span,
                        }),
                        span,
                    ));
                }
                if self.peek_at(1).kind == TokenKind::Dot {
                    self.bump();
                    self.bump();
                    let property = self.expect_identifier()?;
                    let span = self.span_from(start_idx);
                    return Ok(Expression::new(
                        ExpressionKind::MetaProperty {
                            meta: Identifier::new("import", tok.span),
                            property,
                        },
                        span,
                    ));
                }
                self.bump();
                Ok(Expression::new(
                    ExpressionKind::Identifier(Identifier::new("import", tok.span)),
                    tok.span,
                ))
            }
            TokenKind::Identifier(name) => {
                self.bump();
                Ok(Expression::new(
                    ExpressionKind::Identifier(Identifier::new(name, tok.span)),
                    tok.span,
                ))
            }
            _ => Err(self.error_here(format!(
                "Unexpected token {} in expression",
                self.describe_peek()
            ))),
        }
    }

    fn parse_array_literal(&mut self) -> Result<Expression, TranspileError> {
        let start_idx = self.index;
        self.expect(TokenKind::LBracket, "Expected '['")?;
        let mut elements = Vec::new();
        while !self.at(TokenKind::RBracket) && !self.eof() {
            if self.at(TokenKind::Comma) {
                elements.push(None);
                self.bump();
                continue;
            }
            if self.at(TokenKind::Ellipsis) {
                let s_start = self.index;
                self.bump();
                let argument = self.parse_assignment_expression()?;
                let span = self.span_from(s_start);
                elements.push(Some(ArrayElement::Spread(SpreadElement {
                    argument: Box::new(argument),
                    span,
                })));
            } else {
                elements.push(Some(ArrayElement::Expression(
                    self.parse_assignment_expression()?,
                )));
            }
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        self.expect(TokenKind::RBracket, "Expected ']' after array literal")?;
        let span = self.span_from(start_idx);
        Ok(Expression::new(
            ExpressionKind::Array(ArrayExpression { elements, span }),
            span,
        ))
    }

    fn parse_property_key(
        &mut self,
        allow_private: bool,
    ) -> Result<(PropertyKey, bool), TranspileError> {
        if self.eat(TokenKind::LBracket) {
            let expr = self.parse_assignment_expression()?;
            self.expect(TokenKind::RBracket, "Expected ']' after computed key")?;
            return Ok((PropertyKey::Expression(Box::new(expr)), true));
        }
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::String(s) => {
                self.bump();
                Ok((
                    PropertyKey::Literal(Literal {
                        value: LiteralValue::String(s),
                        raw: Some(tok.text),
                        span: tok.span,
                    }),
                    false,
                ))
            }
            TokenKind::Number(n) => {
                self.bump();
                Ok((
                    PropertyKey::Literal(Literal {
                        value: LiteralValue::Number(n),
                        raw: Some(tok.text),
                        span: tok.span,
                    }),
                    false,
                ))
            }
            TokenKind::PrivateIdentifier(name) => {
                if !allow_private {
                    return Err(self.error_here("Private identifier not allowed here"));
                }
                self.bump();
                Ok((
                    PropertyKey::PrivateIdentifier(Identifier::new(name, tok.span)),
                    false,
                ))
            }
            TokenKind::Identifier(name) => {
                self.bump();
                Ok((
                    PropertyKey::Identifier(Identifier::new(name, tok.span)),
                    false,
                ))
            }
            _ => Err(self.error_here("Expected property key")),
        }
    }

    fn parse_object_literal(&mut self) -> Result<Expression, TranspileError> {
        let start_idx = self.index;
        self.expect(TokenKind::LBrace, "Expected '{'")?;
        let mut properties = Vec::new();
        while !self.at(TokenKind::RBrace) && !self.eof() {
            let p_start = self.index;
            if self.at(TokenKind::Ellipsis) {
                self.bump();
                let argument = self.parse_assignment_expression()?;
                let span = self.span_from(p_start);
                properties.push(ObjectProperty::Spread(SpreadElement {
                    argument: Box::new(argument),
                    span,
                }));
            } else {
                let mut is_async = false;
                let mut generator = false;
                let mut kind = ObjectPropertyKind::Init;
                if self.at_word("async")
                    && !matches!(
                        self.peek_at(1).kind,
                        TokenKind::Colon | TokenKind::Comma | TokenKind::RBrace | TokenKind::LParen | TokenKind::Assign
                    )
                {
                    self.bump();
                    is_async = true;
                }
                if self.eat(TokenKind::Star) {
                    generator = true;
                }
                if self.at_word("get")
                    && matches!(
                        self.peek_at(1).kind,
                        TokenKind::Identifier(_) | TokenKind::String(_) | TokenKind::Number(_) | TokenKind::LBracket
                    )
                {
                    self.bump();
                    kind = ObjectPropertyKind::Get;
                } else if self.at_word("set")
                    && matches!(
                        self.peek_at(1).kind,
                        TokenKind::Identifier(_) | TokenKind::String(_) | TokenKind::Number(_) | TokenKind::LBracket
                    )
                {
                    self.bump();
                    kind = ObjectPropertyKind::Set;
                }
                let (key, computed) = self.parse_property_key(false)?;
                if self.at(TokenKind::LParen) {
                    let params = self.parse_parameters()?;
                    let return_type = if self.at(TokenKind::Colon) {
                        Some(self.parse_type_annotation()?)
                    } else {
                        None
                    };
                    let body = Some(self.parse_block()?);
                    let span = self.span_from(p_start);
                    let func = Function {
                        id: None,
                        params,
                        body,
                        generator,
                        is_async,
                        return_type,
                        type_parameters: Vec::new(),
                        decorators: Vec::new(),
                        declare: false,
                        span,
                    };
                    let value = Expression::new(ExpressionKind::Function(func), span);
                    properties.push(ObjectProperty::Property {
                        key,
                        value,
                        computed,
                        shorthand: false,
                        method: true,
                        kind,
                        span,
                    });
                } else if self.eat(TokenKind::Colon) {
                    let value = self.parse_assignment_expression()?;
                    let span = self.span_from(p_start);
                    properties.push(ObjectProperty::Property {
                        key,
                        value,
                        computed,
                        shorthand: false,
                        method: false,
                        kind,
                        span,
                    });
                } else {
                    // Shorthand property.
                    let id = match &key {
                        PropertyKey::Identifier(id) => id.clone(),
                        _ => return Err(self.error_here("Expected ':' after property key")),
                    };
                    let value = Expression::new(
                        ExpressionKind::Identifier(id.clone()),
                        id.span,
                    );
                    let span = self.span_from(p_start);
                    properties.push(ObjectProperty::Property {
                        key,
                        value,
                        computed,
                        shorthand: true,
                        method: false,
                        kind,
                        span,
                    });
                }
            }
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        self.expect(TokenKind::RBrace, "Expected '}' after object literal")?;
        let span = self.span_from(start_idx);
        Ok(Expression::new(
            ExpressionKind::Object(ObjectExpression { properties, span }),
            span,
        ))
    }

    // -----------------------------------------------------------------
    // TypeScript types
    // -----------------------------------------------------------------

    fn parse_type_annotation(&mut self) -> Result<TypeAnnotation, TranspileError> {
        let start_idx = self.index;
        self.expect(TokenKind::Colon, "Expected ':' before type annotation")?;
        let ty = self.parse_type()?;
        Ok(TypeAnnotation {
            type_annotation: Box::new(ty),
            span: self.span_from(start_idx),
        })
    }

    fn parse_type(&mut self) -> Result<TypeNode, TranspileError> {
        let start_idx = self.index;
        let first = self.parse_union_type()?;
        if self.eat_word("extends") {
            let extends_type = self.parse_union_type()?;
            self.expect(TokenKind::Question, "Expected '?' in conditional type")?;
            let true_type = self.parse_type()?;
            self.expect(TokenKind::Colon, "Expected ':' in conditional type")?;
            let false_type = self.parse_type()?;
            let span = self.span_from(start_idx);
            return Ok(TypeNode::new(
                TypeNodeKind::Conditional {
                    check_type: Box::new(first),
                    extends_type: Box::new(extends_type),
                    true_type: Box::new(true_type),
                    false_type: Box::new(false_type),
                },
                span,
            ));
        }
        Ok(first)
    }

    fn parse_union_type(&mut self) -> Result<TypeNode, TranspileError> {
        let start_idx = self.index;
        let _ = self.eat(TokenKind::Pipe);
        let first = self.parse_intersection_type()?;
        if !self.at(TokenKind::Pipe) {
            return Ok(first);
        }
        let mut types = vec![first];
        while self.eat(TokenKind::Pipe) {
            types.push(self.parse_intersection_type()?);
        }
        let span = self.span_from(start_idx);
        Ok(TypeNode::new(TypeNodeKind::Union(types), span))
    }

    fn parse_intersection_type(&mut self) -> Result<TypeNode, TranspileError> {
        let start_idx = self.index;
        let _ = self.eat(TokenKind::Amp);
        let first = self.parse_type_operator()?;
        if !self.at(TokenKind::Amp) {
            return Ok(first);
        }
        let mut types = vec![first];
        while self.eat(TokenKind::Amp) {
            types.push(self.parse_type_operator()?);
        }
        let span = self.span_from(start_idx);
        Ok(TypeNode::new(TypeNodeKind::Intersection(types), span))
    }

    fn parse_type_operator(&mut self) -> Result<TypeNode, TranspileError> {
        let start_idx = self.index;
        if self.at_word("keyof") || self.at_word("unique") || self.at_word("readonly") {
            let op = self.bump().text;
            let ty = self.parse_type_operator()?;
            let span = self.span_from(start_idx);
            return Ok(TypeNode::new(
                TypeNodeKind::Operator {
                    operator: op,
                    type_annotation: Box::new(ty),
                },
                span,
            ));
        }
        if self.at_word("infer") {
            self.bump();
            let id = self.expect_identifier()?;
            let span = self.span_from(start_idx);
            return Ok(TypeNode::new(
                TypeNodeKind::Reference {
                    type_name: Identifier::new(format!("infer {}", id.name), span),
                    type_arguments: Vec::new(),
                },
                span,
            ));
        }
        if self.at_word("typeof") {
            self.bump();
            let mut name = self.expect_identifier_name()?.name;
            while self.eat(TokenKind::Dot) {
                name.push('.');
                name.push_str(&self.expect_identifier_name()?.name);
            }
            let type_arguments = if self.at(TokenKind::Lt) {
                self.parse_type_arguments()?
            } else {
                Vec::new()
            };
            let span = self.span_from(start_idx);
            return Ok(TypeNode::new(
                TypeNodeKind::TypeQuery {
                    expr_name: name,
                    type_arguments,
                },
                span,
            ));
        }
        if self.at_word("new") {
            self.bump();
            let type_parameters = if self.at(TokenKind::Lt) {
                self.parse_type_parameters()?
            } else {
                Vec::new()
            };
            let params = self.parse_type_parameter_likes()?;
            self.expect(TokenKind::Arrow, "Expected '=>' in constructor type")?;
            let return_type = self.parse_type()?;
            let span = self.span_from(start_idx);
            return Ok(TypeNode::new(
                TypeNodeKind::Constructor {
                    params,
                    return_type: Box::new(return_type),
                    type_parameters,
                },
                span,
            ));
        }
        if self.at_word("abstract") && self.peek_at(1).is_word("new") {
            self.bump();
            self.bump();
            let type_parameters = if self.at(TokenKind::Lt) {
                self.parse_type_parameters()?
            } else {
                Vec::new()
            };
            let params = self.parse_type_parameter_likes()?;
            self.expect(TokenKind::Arrow, "Expected '=>' in constructor type")?;
            let return_type = self.parse_type()?;
            let span = self.span_from(start_idx);
            return Ok(TypeNode::new(
                TypeNodeKind::Constructor {
                    params,
                    return_type: Box::new(return_type),
                    type_parameters,
                },
                span,
            ));
        }
        self.parse_postfix_type()
    }

    fn parse_postfix_type(&mut self) -> Result<TypeNode, TranspileError> {
        let start_idx = self.index;
        let mut ty = self.parse_primary_type()?;
        loop {
            if self.at(TokenKind::LBracket) {
                if self.peek_at(1).kind == TokenKind::RBracket {
                    self.bump();
                    self.bump();
                    let span = self.span_from(start_idx);
                    ty = TypeNode::new(
                        TypeNodeKind::Array {
                            element_type: Box::new(ty),
                        },
                        span,
                    );
                } else {
                    self.bump();
                    let index_type = self.parse_type()?;
                    self.expect(TokenKind::RBracket, "Expected ']' in indexed access type")?;
                    let span = self.span_from(start_idx);
                    ty = TypeNode::new(
                        TypeNodeKind::IndexedAccess {
                            object_type: Box::new(ty),
                            index_type: Box::new(index_type),
                        },
                        span,
                    );
                }
            } else {
                break;
            }
        }
        Ok(ty)
    }

    fn looks_like_function_type(&self) -> bool {
        // Current token is '('.
        let mut i = self.index;
        let mut depth = 0i32;
        while i < self.tokens.len() {
            match &self.tokens[i].kind {
                TokenKind::LParen => depth += 1,
                TokenKind::RParen => {
                    depth -= 1;
                    if depth == 0 {
                        i += 1;
                        return self
                            .tokens
                            .get(i)
                            .map(|t| t.kind == TokenKind::Arrow)
                            .unwrap_or(false);
                    }
                }
                TokenKind::Eof => return false,
                _ => {}
            }
            i += 1;
        }
        false
    }

    fn parse_primary_type(&mut self) -> Result<TypeNode, TranspileError> {
        let start_idx = self.index;
        let tok = self.peek().clone();
        if let TokenKind::Identifier(word) = &tok.kind {
            let keyword = match word.as_str() {
                "any" => Some(TsTypeKeyword::Any),
                "unknown" => Some(TsTypeKeyword::Unknown),
                "never" => Some(TsTypeKeyword::Never),
                "void" => Some(TsTypeKeyword::Void),
                "undefined" => Some(TsTypeKeyword::Undefined),
                "null" => Some(TsTypeKeyword::Null),
                "boolean" => Some(TsTypeKeyword::Boolean),
                "number" => Some(TsTypeKeyword::Number),
                "string" => Some(TsTypeKeyword::String),
                "symbol" => Some(TsTypeKeyword::Symbol),
                "bigint" => Some(TsTypeKeyword::BigInt),
                "object" => Some(TsTypeKeyword::Object),
                "this" => Some(TsTypeKeyword::This),
                "intrinsic" => Some(TsTypeKeyword::Intrinsic),
                _ => None,
            };
            if let Some(kw) = keyword {
                self.bump();
                return Ok(TypeNode::new(TypeNodeKind::Keyword(kw), tok.span));
            }
            if word == "true" || word == "false" {
                self.bump();
                return Ok(TypeNode::new(
                    TypeNodeKind::Literal(Literal {
                        value: LiteralValue::Boolean(word == "true"),
                        raw: Some(tok.text),
                        span: tok.span,
                    }),
                    tok.span,
                ));
            }
            if word == "import" {
                self.bump();
                self.expect(TokenKind::LParen, "Expected '(' after import type")?;
                let source = self.expect_string_literal()?;
                let argument = match source.value {
                    LiteralValue::String(s) => s,
                    _ => String::new(),
                };
                self.expect(TokenKind::RParen, "Expected ')' after import type")?;
                let mut qualifier = None;
                if self.eat(TokenKind::Dot) {
                    qualifier = Some(self.expect_identifier_name()?.name);
                }
                let type_arguments = if self.at(TokenKind::Lt) {
                    self.parse_type_arguments()?
                } else {
                    Vec::new()
                };
                let span = self.span_from(start_idx);
                return Ok(TypeNode::new(
                    TypeNodeKind::ImportType {
                        argument,
                        qualifier,
                        type_arguments,
                    },
                    span,
                ));
            }
            if word == "function" {
                self.bump();
                let type_parameters = if self.at(TokenKind::Lt) {
                    self.parse_type_parameters()?
                } else {
                    Vec::new()
                };
                let params = self.parse_type_parameter_likes()?;
                self.expect(TokenKind::Colon, "Expected ':' in function type")?;
                let ret = self.parse_type()?;
                let span = self.span_from(start_idx);
                return Ok(TypeNode::new(
                    TypeNodeKind::Function {
                        params,
                        return_type: Box::new(ret),
                        type_parameters,
                    },
                    span,
                ));
            }
        }

        match tok.kind {
            TokenKind::String(s) => {
                self.bump();
                Ok(TypeNode::new(
                    TypeNodeKind::Literal(Literal {
                        value: LiteralValue::String(s),
                        raw: Some(tok.text),
                        span: tok.span,
                    }),
                    tok.span,
                ))
            }
            TokenKind::Number(n) => {
                self.bump();
                Ok(TypeNode::new(
                    TypeNodeKind::Literal(Literal {
                        value: LiteralValue::Number(n),
                        raw: Some(tok.text),
                        span: tok.span,
                    }),
                    tok.span,
                ))
            }
            TokenKind::Minus => {
                self.bump();
                if let TokenKind::Number(n) = self.peek().kind.clone() {
                    let ntok = self.bump();
                    let span = self.span_from(start_idx);
                    Ok(TypeNode::new(
                        TypeNodeKind::Literal(Literal {
                            value: LiteralValue::Number(-n),
                            raw: Some(format!("-{}", ntok.text)),
                            span,
                        }),
                        span,
                    ))
                } else {
                    Err(self.error_here("Expected number after '-' in type"))
                }
            }
            TokenKind::TemplateNoSub { .. } | TokenKind::TemplateHead { .. } => {
                let expr = self.parse_template_literal()?;
                let span = expr.span;
                match expr.kind {
                    ExpressionKind::Template(t) => Ok(TypeNode::new(
                        TypeNodeKind::TemplateLiteral(t),
                        span,
                    )),
                    _ => Err(self.error_here("Expected template literal type")),
                }
            }
            TokenKind::LBrace => self.parse_object_type(),
            TokenKind::LBracket => self.parse_tuple_type(),
            TokenKind::LParen => {
                if self.looks_like_function_type() {
                    let type_parameters = Vec::new();
                    let params = self.parse_type_parameter_likes()?;
                    self.expect(TokenKind::Arrow, "Expected '=>' in function type")?;
                    let ret = self.parse_type()?;
                    let span = self.span_from(start_idx);
                    Ok(TypeNode::new(
                        TypeNodeKind::Function {
                            params,
                            return_type: Box::new(ret),
                            type_parameters,
                        },
                        span,
                    ))
                } else {
                    self.bump();
                    let inner = self.parse_type()?;
                    self.expect(TokenKind::RParen, "Expected ')' in type")?;
                    let span = self.span_from(start_idx);
                    Ok(TypeNode::new(
                        TypeNodeKind::Parenthesized(Box::new(inner)),
                        span,
                    ))
                }
            }
            TokenKind::Identifier(_) => {
                let mut name = self.expect_identifier_name()?.name;
                while self.eat(TokenKind::Dot) {
                    name.push('.');
                    name.push_str(&self.expect_identifier_name()?.name);
                }
                let type_arguments = if self.at(TokenKind::Lt) {
                    self.parse_type_arguments()?
                } else {
                    Vec::new()
                };
                // Type predicate `x is T`.
                if self.at_word("is") {
                    self.bump();
                    let predicate_ty = self.parse_type()?;
                    let span = self.span_from(start_idx);
                    return Ok(TypeNode::new(
                        TypeNodeKind::TypePredicate {
                            parameter_name: Identifier::new(name, span),
                            asserts: false,
                            type_annotation: Some(Box::new(predicate_ty)),
                        },
                        span,
                    ));
                }
                let span = self.span_from(start_idx);
                Ok(TypeNode::new(
                    TypeNodeKind::Reference {
                        type_name: Identifier::new(name, span),
                        type_arguments,
                    },
                    span,
                ))
            }
            _ => Err(self.error_here(format!(
                "Unexpected token in type: {}",
                self.describe_peek()
            ))),
        }
    }

    fn parse_type_arguments(&mut self) -> Result<Vec<TypeNode>, TranspileError> {
        self.expect(TokenKind::Lt, "Expected '<' before type arguments")?;
        self.parse_type_arguments_after_lt()
    }

    fn parse_type_arguments_after_lt(&mut self) -> Result<Vec<TypeNode>, TranspileError> {
        let mut args = Vec::new();
        if self.at(TokenKind::Gt) {
            self.bump();
            return Ok(args);
        }
        loop {
            args.push(self.parse_type()?);
            if self.eat(TokenKind::Comma) {
                if self.at(TokenKind::Gt) {
                    self.bump();
                    break;
                }
                continue;
            }
            self.eat_type_gt()?;
            break;
        }
        Ok(args)
    }

    fn try_parse_call_type_arguments(&mut self, allow_empty_args: bool) -> Option<Vec<TypeNode>> {
        if !self.at(TokenKind::Lt) {
            return None;
        }
        let save = self.index;
        let log_len = self.split_log.len();
        let mut ok = false;
        let mut args = Vec::new();
        if self.eat(TokenKind::Lt) {
            if let Ok(parsed) = self.parse_type_arguments_after_lt() {
                args = parsed;
                ok = true;
            }
        }
        let follow_ok = if ok {
            self.at(TokenKind::LParen)
                || self.is_template_start()
                || (allow_empty_args && self.at(TokenKind::Semi))
        } else {
            false
        };
        if !follow_ok || args.is_empty() && !self.at(TokenKind::LParen) {
            self.index = save;
            self.rollback_splits(log_len);
            return None;
        }
        Some(args)
    }

    fn eat_type_gt(&mut self) -> Result<(), TranspileError> {
        match self.peek().kind.clone() {
            TokenKind::Gt => {
                self.bump();
                Ok(())
            }
            TokenKind::GtGt => {
                let idx = self.index;
                let original = self.tokens[idx].clone();
                self.split_log.push((idx, original));
                let tok = &mut self.tokens[idx];
                tok.kind = TokenKind::Gt;
                tok.text = ">".to_string();
                tok.span.start += 1;
                tok.span.start_loc.column += 1;
                Ok(())
            }
            TokenKind::GtGtGt => {
                let idx = self.index;
                let original = self.tokens[idx].clone();
                self.split_log.push((idx, original));
                let tok = &mut self.tokens[idx];
                tok.kind = TokenKind::GtGt;
                tok.text = ">>".to_string();
                tok.span.start += 1;
                tok.span.start_loc.column += 1;
                Ok(())
            }
            TokenKind::GtEq => {
                let idx = self.index;
                let original = self.tokens[idx].clone();
                self.split_log.push((idx, original));
                let tok = &mut self.tokens[idx];
                tok.kind = TokenKind::Assign;
                tok.text = "=".to_string();
                tok.span.start += 1;
                tok.span.start_loc.column += 1;
                Ok(())
            }
            _ => Err(self.error_here(format!(
                "Expected '>' to close type arguments, got {}",
                self.describe_peek()
            ))),
        }
    }

    fn rollback_splits(&mut self, log_len: usize) {
        while self.split_log.len() > log_len {
            let (idx, tok) = self.split_log.pop().unwrap();
            self.tokens[idx] = tok;
        }
    }

    fn parse_type_parameters(&mut self) -> Result<Vec<TypeParameter>, TranspileError> {
        self.expect(TokenKind::Lt, "Expected '<' before type parameters")?;
        let mut params = Vec::new();
        while !self.at(TokenKind::Gt) && !self.eof() {
            let start_idx = self.index;
            let mut const_ = false;
            let mut in_ = false;
            let mut out_ = false;
            loop {
                if self.eat_word("const") {
                    const_ = true;
                } else if self.eat_word("in") {
                    in_ = true;
                } else if self.eat_word("out") {
                    out_ = true;
                } else {
                    break;
                }
            }
            let name = self.expect_identifier()?;
            let constraint = if self.eat_word("extends") {
                Some(Box::new(self.parse_type()?))
            } else {
                None
            };
            let default = if self.eat(TokenKind::Assign) {
                Some(Box::new(self.parse_type()?))
            } else {
                None
            };
            params.push(TypeParameter {
                name,
                constraint,
                default,
                in_,
                out_,
                const_,
                span: self.span_from(start_idx),
            });
            if self.eat(TokenKind::Comma) {
                if self.at(TokenKind::Gt) {
                    self.bump();
                    return Ok(params);
                }
                continue;
            }
            self.eat_type_gt()?;
            break;
        }
        if self.at(TokenKind::Gt) {
            self.bump();
        }
        Ok(params)
    }

    fn parse_type_parameter_likes(&mut self) -> Result<Vec<TypeParameterLike>, TranspileError> {
        self.expect(TokenKind::LParen, "Expected '(' in function type")?;
        let mut params = Vec::new();
        while !self.at(TokenKind::RParen) && !self.eof() {
            let mut rest = false;
            let mut optional = false;
            if self.eat(TokenKind::Ellipsis) {
                rest = true;
            }
            // Named parameter `name?: Type` vs anonymous type.
            let is_named = matches!(
                (self.peek().kind.clone(), self.peek_at(1).kind.clone()),
                (TokenKind::Identifier(_), TokenKind::Colon)
            ) || matches!(
                (
                    self.peek().kind.clone(),
                    self.peek_at(1).kind.clone(),
                    self.peek_at(2).kind.clone()
                ),
                (TokenKind::Identifier(_), TokenKind::Question, TokenKind::Colon)
            );
            if is_named {
                let name = self.expect_identifier()?.name;
                if self.eat(TokenKind::Question) {
                    optional = true;
                }
                self.expect(TokenKind::Colon, "Expected ':' in parameter type")?;
                let ty = self.parse_type()?;
                params.push(TypeParameterLike {
                    name,
                    optional,
                    rest,
                    type_annotation: Some(ty),
                });
            } else {
                let ty = self.parse_type()?;
                if self.eat(TokenKind::Question) {
                    optional = true;
                }
                params.push(TypeParameterLike {
                    name: String::new(),
                    optional,
                    rest,
                    type_annotation: Some(ty),
                });
            }
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        self.expect(TokenKind::RParen, "Expected ')' in function type")?;
        Ok(params)
    }

    fn parse_tuple_type(&mut self) -> Result<TypeNode, TranspileError> {
        let start_idx = self.index;
        self.expect(TokenKind::LBracket, "Expected '[' in tuple type")?;
        let mut elements = Vec::new();
        while !self.at(TokenKind::RBracket) && !self.eof() {
            let rest = self.eat(TokenKind::Ellipsis);
            // Named tuple element `label?: Type`.
            let is_named = matches!(self.peek().kind, TokenKind::Identifier(_))
                && (self.peek_at(1).kind == TokenKind::Colon
                    || (self.peek_at(1).kind == TokenKind::Question
                        && self.peek_at(2).kind == TokenKind::Colon));
            if is_named {
                let label = self.expect_identifier()?;
                let optional = self.eat(TokenKind::Question);
                self.expect(TokenKind::Colon, "Expected ':' in tuple element")?;
                let ty = self.parse_type()?;
                elements.push(TupleElement::Named {
                    label,
                    optional,
                    rest,
                    type_annotation: ty,
                });
            } else {
                let ty = self.parse_type()?;
                let _ = self.eat(TokenKind::Question);
                if rest {
                    elements.push(TupleElement::Named {
                        label: Identifier::new("...", ty.span),
                        optional: false,
                        rest: true,
                        type_annotation: ty,
                    });
                } else {
                    elements.push(TupleElement::Type(ty));
                }
            }
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        self.expect(TokenKind::RBracket, "Expected ']' in tuple type")?;
        Ok(TypeNode::new(
            TypeNodeKind::Tuple { elements },
            self.span_from(start_idx),
        ))
    }

    fn parse_object_type(&mut self) -> Result<TypeNode, TranspileError> {
        let start_idx = self.index;
        // Mapped type: `{ [K in keyof T]: ... }`
        if self.peek_at(1).kind == TokenKind::LBracket
            && matches!(self.peek_at(2).kind, TokenKind::Identifier(_))
            && self.peek_at(3).is_word("in")
        {
            self.bump(); // {
            self.bump(); // [
            let param_start = self.index;
            let id = self.expect_identifier()?;
            self.expect_word("in")?;
            let constraint = self.parse_type()?;
            let type_parameter = TypeParameter {
                name: id,
                constraint: Some(Box::new(constraint)),
                default: None,
                in_: false,
                out_: false,
                const_: false,
                span: self.span_from(param_start),
            };
            let name_type = if self.eat_word("as") {
                Some(Box::new(self.parse_type()?))
            } else {
                None
            };
            self.expect(TokenKind::RBracket, "Expected ']' in mapped type")?;
            let optional = if self.eat(TokenKind::Question) {
                Some("?".to_string())
            } else if self.at(TokenKind::Minus) || self.at(TokenKind::Plus) {
                let sign = self.bump().text;
                if self.eat(TokenKind::Question) {
                    Some(format!("{}?", sign))
                } else {
                    None
                }
            } else {
                None
            };
            let type_annotation = if self.eat(TokenKind::Colon) {
                Some(Box::new(self.parse_type()?))
            } else {
                None
            };
            self.expect(TokenKind::RBrace, "Expected '}' in mapped type")?;
            let span = self.span_from(start_idx);
            return Ok(TypeNode::new(
                TypeNodeKind::Mapped {
                    type_parameter,
                    name_type,
                    optional,
                    readonly: None,
                    type_annotation,
                },
                span,
            ));
        }
        let members = self.parse_type_members_block()?;
        let span = self.span_from(start_idx);
        Ok(TypeNode::new(TypeNodeKind::Object { members }, span))
    }

    fn parse_type_members_block(&mut self) -> Result<Vec<TypeMember>, TranspileError> {
        self.expect(TokenKind::LBrace, "Expected '{' in object type")?;
        let mut members = Vec::new();
        while !self.at(TokenKind::RBrace) && !self.eof() {
            if self.eat(TokenKind::Semi) || self.eat(TokenKind::Comma) {
                continue;
            }
            let m_start = self.index;
            let mut readonly = false;
            if self.at_word("readonly")
                && !matches!(
                    self.peek_at(1).kind,
                    TokenKind::Colon | TokenKind::Question | TokenKind::Semi | TokenKind::Comma | TokenKind::RBrace
                )
            {
                self.bump();
                readonly = true;
            }
            if self.at_word("new") {
                self.bump();
                let type_parameters = if self.at(TokenKind::Lt) {
                    self.parse_type_parameters()?
                } else {
                    Vec::new()
                };
                let params = self.parse_type_parameter_likes()?;
                let return_type = if self.eat(TokenKind::Colon) {
                    Some(self.parse_type()?)
                } else {
                    None
                };
                members.push(TypeMember::ConstructSignature {
                    type_parameters,
                    params,
                    return_type,
                    span: self.span_from(m_start),
                });
                let _ = self.eat(TokenKind::Semi) || self.eat(TokenKind::Comma);
                continue;
            }
            if self.at(TokenKind::LParen) || (self.at(TokenKind::Lt) && self.peek_at(1).kind != TokenKind::Gt) {
                // Call signature `<T>(...): R` or `(...): R`
                let type_parameters = if self.at(TokenKind::Lt) {
                    self.parse_type_parameters()?
                } else {
                    Vec::new()
                };
                let params = self.parse_type_parameter_likes()?;
                let return_type = if self.eat(TokenKind::Colon) {
                    Some(self.parse_type()?)
                } else {
                    None
                };
                members.push(TypeMember::CallSignature {
                    type_parameters,
                    params,
                    return_type,
                    span: self.span_from(m_start),
                });
                let _ = self.eat(TokenKind::Semi) || self.eat(TokenKind::Comma);
                continue;
            }
            if self.at(TokenKind::LBracket) {
                self.bump();
                let mut parameters = Vec::new();
                loop {
                    if self.at(TokenKind::RBracket) {
                        break;
                    }
                    let p_start = self.index;
                    let id = self.expect_identifier()?;
                    self.expect(TokenKind::Colon, "Expected ':' in index signature")?;
                    let ty = self.parse_type()?;
                    parameters.push(TypeParameterLike {
                        name: id.name,
                        optional: false,
                        rest: false,
                        type_annotation: Some(ty),
                    });
                    let _ = self.span_from(p_start);
                    if !self.eat(TokenKind::Comma) {
                        break;
                    }
                }
                self.expect(TokenKind::RBracket, "Expected ']' in index signature")?;
                let type_annotation = if self.eat(TokenKind::Colon) {
                    Some(self.parse_type()?)
                } else {
                    None
                };
                members.push(TypeMember::IndexSignature {
                    parameters,
                    type_annotation,
                    readonly,
                    span: self.span_from(m_start),
                });
                let _ = self.eat(TokenKind::Semi) || self.eat(TokenKind::Comma);
                continue;
            }
            let (key, computed) = self.parse_property_key(false)?;
            let mut optional = false;
            if self.eat(TokenKind::Question) {
                optional = true;
            }
            if self.at(TokenKind::LParen) || self.at(TokenKind::Lt) {
                let type_parameters = if self.at(TokenKind::Lt) {
                    self.parse_type_parameters()?
                } else {
                    Vec::new()
                };
                let params = self.parse_type_parameter_likes()?;
                let return_type = if self.eat(TokenKind::Colon) {
                    Some(self.parse_type()?)
                } else {
                    None
                };
                members.push(TypeMember::MethodSignature {
                    key,
                    computed,
                    optional,
                    type_parameters,
                    params,
                    return_type,
                    span: self.span_from(m_start),
                });
            } else {
                let type_annotation = if self.eat(TokenKind::Colon) {
                    Some(self.parse_type()?)
                } else {
                    None
                };
                members.push(TypeMember::PropertySignature {
                    key,
                    computed,
                    optional,
                    readonly,
                    type_annotation,
                    span: self.span_from(m_start),
                });
            }
            let _ = self.eat(TokenKind::Semi) || self.eat(TokenKind::Comma);
            if self.index == m_start {
                // Safety net; should not happen because property key consumes.
                self.bump();
            }
        }
        self.expect(TokenKind::RBrace, "Expected '}' after type members")?;
        Ok(members)
    }
}

fn key_span(key: &PropertyKey) -> Span {
    match key {
        PropertyKey::Identifier(id) => id.span,
        PropertyKey::Literal(lit) => lit.span,
        PropertyKey::PrivateIdentifier(id) => id.span,
        PropertyKey::Expression(e) => e.span,
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_gts() {
        let src = r#"
import { $, DamageType } from "@gi-tcg/core/data";
define status {
  id 106 as Frozen;
  oneDuration;
  tags disableSkill;
  on increaseDamaged {
    when :( ([DamageType.Pyro] as DamageType[]).includes(:e.type) );
    :e.increaseDamage(2);
    :dispose();
  };
};
"#;
        let program = parse(src).unwrap();
        assert_eq!(program.defines().count(), 1);
    }
}
