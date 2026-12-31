//! Rust port of `packages/transpiler/src/types.ts` plus the ESTree/TypeScript
//! AST subset needed to represent GTS files.
//!
//! Design notes
//! ------------
//! * The original TypeScript model extends `estree` nodes with GTS-specific
//!   nodes (`GTSDefineStatement`, `GTSNamedAttributeDefinition`,
//!   `GTSAttributeBody`, `GTSPositionalAttributeList`,
//!   `GTSNamedAttributeBlock`, `GTSDirectFunction`,
//!   `GTSShortcutFunctionExpression`, `GTSShortcutArgumentExpression`).
//!   All of them are present here with the same field names (snake_case).
//! * Every node carries a [`Span`] (byte offsets plus 1-based line / 0-based
//!   column `Position`s). This replaces ESTree `loc` + `range`.
//! * Expressions, statements, patterns and type nodes are wrapped in a struct
//!   with `kind` + `span`; the `kind` enums mirror the ESTree node variants.
//! * The parser is pure Rust; see `lexer.rs` and `parser.rs`. Volar / TypeScript
//!   language-service integration is intentionally not ported (documented in
//!   `mod.rs`).

#![allow(clippy::large_enum_variant)]

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Positions / spans / tokens / comments
// ---------------------------------------------------------------------------

/// ESTree `Position`: 1-based line, 0-based column (in Unicode scalar values).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceLocation {
    pub start: Position,
    pub end: Position,
}

/// Byte range plus line/column locations. Equivalent to ESTree `range` + `loc`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub start_loc: Position,
    pub end_loc: Position,
}

impl Span {
    pub fn new(start: usize, end: usize, start_loc: Position, end_loc: Position) -> Self {
        Self {
            start,
            end,
            start_loc,
            end_loc,
        }
    }
    pub fn merge(self, other: Span) -> Span {
        Span {
            start: self.start,
            end: other.end,
            start_loc: self.start_loc,
            end_loc: other.end_loc,
        }
    }
    pub fn loc(&self) -> SourceLocation {
        SourceLocation {
            start: self.start_loc,
            end: self.end_loc,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum TokenKind {
    Eof,

    // Literals & names
    Identifier(String),
    PrivateIdentifier(String),
    Number(f64),
    String(String),
    BigInt(String),
    RegExp { pattern: String, flags: String },

    // Template literal pieces. A template with substitutions starts with
    // `TemplateHead`, continues with zero or more `TemplateMiddle` and ends
    // with `TemplateTail`. A template without substitutions is `TemplateNoSub`.
    TemplateNoSub { raw: String, cooked: String },
    TemplateHead { raw: String, cooked: String },
    TemplateMiddle { raw: String, cooked: String },
    TemplateTail { raw: String, cooked: String },

    // Punctuation
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Semi,
    Comma,
    Colon,
    Dot,
    Ellipsis,
    Question,
    QuestionDot,
    Arrow,
    At,

    // Operators
    Assign,
    PlusAssign,
    MinusAssign,
    StarAssign,
    SlashAssign,
    PercentAssign,
    StarStarAssign,
    LtLtAssign,
    GtGtAssign,
    GtGtGtAssign,
    AmpAssign,
    PipeAssign,
    CaretAssign,
    AmpAmpAssign,
    PipePipeAssign,
    QuestionQuestionAssign,

    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    StarStar,
    Bang,
    Tilde,
    Amp,
    Pipe,
    Caret,
    AmpAmp,
    PipePipe,
    QuestionQuestion,
    EqEq,
    NotEq,
    EqEqEq,
    NotEqEq,
    Lt,
    Gt,
    LtEq,
    GtEq,
    LtLt,
    GtGt,
    GtGtGt,
    PlusPlus,
    MinusMinus,
}

impl TokenKind {
    pub fn punct_label(&self) -> &'static str {
        match self {
            TokenKind::LParen => "(",
            TokenKind::RParen => ")",
            TokenKind::LBrace => "{",
            TokenKind::RBrace => "}",
            TokenKind::LBracket => "[",
            TokenKind::RBracket => "]",
            TokenKind::Semi => ";",
            TokenKind::Comma => ",",
            TokenKind::Colon => ":",
            TokenKind::Dot => ".",
            TokenKind::Ellipsis => "...",
            TokenKind::Question => "?",
            TokenKind::QuestionDot => "?.",
            TokenKind::Arrow => "=>",
            TokenKind::At => "@",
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
            TokenKind::Plus => "+",
            TokenKind::Minus => "-",
            TokenKind::Star => "*",
            TokenKind::Slash => "/",
            TokenKind::Percent => "%",
            TokenKind::StarStar => "**",
            TokenKind::Bang => "!",
            TokenKind::Tilde => "~",
            TokenKind::Amp => "&",
            TokenKind::Pipe => "|",
            TokenKind::Caret => "^",
            TokenKind::AmpAmp => "&&",
            TokenKind::PipePipe => "||",
            TokenKind::QuestionQuestion => "??",
            TokenKind::EqEq => "==",
            TokenKind::NotEq => "!=",
            TokenKind::EqEqEq => "===",
            TokenKind::NotEqEq => "!==",
            TokenKind::Lt => "<",
            TokenKind::Gt => ">",
            TokenKind::LtEq => "<=",
            TokenKind::GtEq => ">=",
            TokenKind::LtLt => "<<",
            TokenKind::GtGt => ">>",
            TokenKind::GtGtGt => ">>>",
            TokenKind::PlusPlus => "++",
            TokenKind::MinusMinus => "--",
            TokenKind::Eof => "<eof>",
            _ => "<token>",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Token {
    pub kind: TokenKind,
    /// Raw source text of the token.
    pub text: String,
    pub span: Span,
    /// True when at least one line terminator or comment-containing newline
    /// appeared since the previous token (acorn ASI / `define` lookahead).
    pub had_newline_before: bool,
}

impl Token {
    pub fn word(&self) -> Option<&str> {
        match &self.kind {
            TokenKind::Identifier(s) => Some(s.as_str()),
            _ => None,
        }
    }
    pub fn is_word(&self, w: &str) -> bool {
        self.word() == Some(w)
    }
    pub fn is_punct(&self, p: &TokenKind) -> bool {
        std::mem::discriminant(&self.kind) == std::mem::discriminant(p)
    }
    pub fn is_eof(&self) -> bool {
        matches!(self.kind, TokenKind::Eof)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CommentKind {
    Line,
    Block,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Comment {
    pub kind: CommentKind,
    pub value: String,
    pub span: Span,
}

// ---------------------------------------------------------------------------
// Errors (port of error.ts)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TranspileError {
    pub message: String,
    pub position: Option<SourceLocation>,
    pub filename: Option<String>,
}

impl TranspileError {
    pub fn new(message: impl Into<String>, position: Option<SourceLocation>) -> Self {
        Self {
            message: message.into(),
            position,
            filename: None,
        }
    }
    pub fn at(message: impl Into<String>, span: Span) -> Self {
        Self::new(message, Some(span.loc()))
    }
    pub fn with_filename(mut self, filename: impl Into<String>) -> Self {
        self.filename = Some(filename.into());
        self
    }
}

impl std::fmt::Display for TranspileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let (Some(file), Some(pos)) = (&self.filename, &self.position) {
            write!(
                f,
                "GtsTranspilerError: {} ({}:{}:{})",
                self.message, file, pos.start.line, pos.start.column
            )
        } else if let Some(pos) = &self.position {
            write!(
                f,
                "GtsTranspilerError: {} ({}:{})",
                self.message, pos.start.line, pos.start.column
            )
        } else {
            write!(f, "GtsTranspilerError: {}", self.message)
        }
    }
}

impl std::error::Error for TranspileError {}

// ---------------------------------------------------------------------------
// Program & module statements
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Program {
    pub body: Vec<Statement>,
    pub comments: Vec<Comment>,
    pub span: Span,
    pub source_type: String, // always "module" for GTS
}

impl Program {
    pub fn defines(&self) -> impl Iterator<Item = &GtsDefineStatement> {
        self.body.iter().filter_map(|s| match &s.kind {
            StatementKind::Define(d) => Some(d),
            _ => None,
        })
    }
}

// ---------------------------------------------------------------------------
// Statements
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Statement {
    pub kind: StatementKind,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VarKind {
    Const,
    Let,
    Var,
    Using,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum StatementKind {
    Empty,
    Expression(Expression),
    Block(BlockStatement),
    VariableDeclaration {
        kind: VarKind,
        declarations: Vec<VariableDeclarator>,
        declare: bool,
    },
    FunctionDeclaration(Function),
    ClassDeclaration(Class),
    If {
        test: Expression,
        consequent: Box<Statement>,
        alternate: Option<Box<Statement>>,
    },
    For {
        init: Option<ForInit>,
        test: Option<Expression>,
        update: Option<Expression>,
        body: Box<Statement>,
    },
    ForIn {
        left: ForInit,
        right: Expression,
        body: Box<Statement>,
    },
    ForOf {
        left: ForInit,
        right: Expression,
        body: Box<Statement>,
        is_await: bool,
    },
    While {
        test: Expression,
        body: Box<Statement>,
    },
    DoWhile {
        body: Box<Statement>,
        test: Expression,
    },
    Switch {
        discriminant: Expression,
        cases: Vec<SwitchCase>,
    },
    Return(Option<Expression>),
    Throw(Expression),
    Try {
        block: BlockStatement,
        handler: Option<CatchClause>,
        finalizer: Option<BlockStatement>,
    },
    Break(Option<Identifier>),
    Continue(Option<Identifier>),
    Labeled {
        label: Identifier,
        body: Box<Statement>,
    },
    Debugger,
    With {
        object: Expression,
        body: Box<Statement>,
    },
    Import(ImportDeclaration),
    ExportNamed(ExportNamedDeclaration),
    ExportDefault(ExportDefaultDeclaration),
    ExportAll(ExportAllDeclaration),
    Define(GtsDefineStatement),
    TsTypeAlias(TsTypeAliasDeclaration),
    TsInterface(TsInterfaceDeclaration),
    TsEnum(TsEnumDeclaration),
    TsModule(TsModuleDeclaration),
    TsDeclareFunction(Function),
    /// Recovery node used by `parse_loose` (and by `parse` only when explicitly
    /// allowed): the original tokens of a statement that could not be parsed.
    Raw {
        tokens: Vec<Token>,
        error: Option<String>,
        recovered: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BlockStatement {
    pub body: Vec<Statement>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ForInit {
    VariableDeclaration {
        kind: VarKind,
        declarations: Vec<VariableDeclarator>,
        declare: bool,
    },
    Expression(Expression),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VariableDeclarator {
    pub id: Pattern,
    pub init: Option<Expression>,
    pub definite: bool,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SwitchCase {
    pub test: Option<Expression>,
    pub consequent: Vec<Statement>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CatchClause {
    pub param: Option<Pattern>,
    pub body: BlockStatement,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Identifier {
    pub name: String,
    pub is_dummy: bool,
    pub span: Span,
}

impl Identifier {
    pub fn new(name: impl Into<String>, span: Span) -> Self {
        Self {
            name: name.into(),
            is_dummy: false,
            span,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Function {
    /// Present for declarations and named function expressions.
    pub id: Option<Identifier>,
    pub params: Vec<Pattern>,
    pub body: Option<BlockStatement>,
    pub generator: bool,
    pub is_async: bool,
    pub return_type: Option<TypeAnnotation>,
    pub type_parameters: Vec<TypeParameter>,
    pub decorators: Vec<Expression>,
    pub declare: bool,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Class {
    pub id: Option<Identifier>,
    pub super_class: Option<Box<Expression>>,
    pub implements: Vec<TypeNode>,
    pub super_type_arguments: Vec<TypeNode>,
    pub type_parameters: Vec<TypeParameter>,
    pub body: Vec<ClassMember>,
    pub decorators: Vec<Expression>,
    pub declare: bool,
    pub abstract_: bool,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Accessibility {
    Public,
    Protected,
    Private,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum PropertyKey {
    Identifier(Identifier),
    Literal(Literal),
    PrivateIdentifier(Identifier),
    /// Computed key `[expr]`.
    Expression(Box<Expression>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MethodKind {
    Constructor,
    Method,
    Get,
    Set,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ClassMember {
    Method {
        key: PropertyKey,
        kind: MethodKind,
        computed: bool,
        static_: bool,
        is_async: bool,
        value: Function,
        decorators: Vec<Expression>,
        accessibility: Option<Accessibility>,
        abstract_: bool,
        override_: bool,
        optional: bool,
        span: Span,
    },
    Property {
        key: PropertyKey,
        computed: bool,
        static_: bool,
        value: Option<Expression>,
        type_annotation: Option<TypeAnnotation>,
        decorators: Vec<Expression>,
        declare: bool,
        accessibility: Option<Accessibility>,
        readonly: bool,
        override_: bool,
        optional: bool,
        definite: bool,
        accessor: bool,
        span: Span,
    },
    StaticBlock(BlockStatement),
    Empty,
}

// ---------------------------------------------------------------------------
// Modules (imports / exports)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImportKind {
    Value,
    Type,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ImportSpecifier {
    Default {
        local: Identifier,
        import_kind: ImportKind,
        span: Span,
    },
    Namespace {
        local: Identifier,
        import_kind: ImportKind,
        span: Span,
    },
    Named {
        imported: Identifier,
        local: Option<Identifier>,
        import_kind: ImportKind,
        span: Span,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImportDeclaration {
    pub specifiers: Vec<ImportSpecifier>,
    pub source: Literal,
    pub import_kind: ImportKind,
    /// `with { type: "..." }` / `assert { ... }` attributes (raw key/value).
    pub attributes: Vec<(String, Literal)>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExportSpecifier {
    pub local: Identifier,
    pub exported: Identifier,
    pub export_kind: ImportKind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExportNamedDeclaration {
    pub declaration: Option<Box<Statement>>,
    pub specifiers: Vec<ExportSpecifier>,
    pub source: Option<Literal>,
    pub export_kind: ImportKind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ExportDefaultDeclarationKind {
    Declaration(Box<Statement>),
    Expression(Expression),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExportDefaultDeclaration {
    pub declaration: ExportDefaultDeclarationKind,
    pub export_kind: ImportKind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExportAllDeclaration {
    pub exported: Option<Identifier>,
    pub source: Literal,
    pub export_kind: ImportKind,
    pub span: Span,
}

// ---------------------------------------------------------------------------
// GTS nodes (port of `declare module "estree"` in types.ts)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BindingAccessModifier {
    Public,
    Protected,
    Private,
}

impl BindingAccessModifier {
    pub fn as_str(&self) -> &'static str {
        match self {
            BindingAccessModifier::Public => "public",
            BindingAccessModifier::Protected => "protected",
            BindingAccessModifier::Private => "private",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum GtsAttributeName {
    Identifier(Identifier),
    Literal(Literal),
}

impl GtsAttributeName {
    pub fn string_value(&self) -> String {
        match self {
            GtsAttributeName::Identifier(id) => id.name.clone(),
            GtsAttributeName::Literal(lit) => match &lit.value {
                LiteralValue::String(s) => s.clone(),
                _ => lit.raw.clone().unwrap_or_default(),
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GtsDefineStatement {
    pub body: GtsNamedAttributeDefinition,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GtsNamedAttributeDefinition {
    pub name: GtsAttributeName,
    pub body: GtsAttributeBody,
    pub binding_access_modifier: Option<BindingAccessModifier>,
    pub binding_name: Option<Identifier>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GtsAttributeBody {
    pub positional_attributes: GtsPositionalAttributeList,
    pub named_attributes: Option<GtsNamedAttributeBlock>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GtsPositionalAttributeList {
    pub attributes: Vec<Expression>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GtsNamedAttributeBlock {
    pub attributes: Vec<GtsNamedAttributeDefinition>,
    pub direct_action: Option<GtsDirectFunction>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GtsDirectFunction {
    pub body: Vec<Statement>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GtsShortcutArgumentExpression {
    pub property: Identifier,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ShortcutBody {
    Block(BlockStatement),
    Expression(Box<Expression>),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GtsShortcutFunctionExpression {
    pub body: ShortcutBody,
    pub expression: bool,
    pub return_type: Option<TypeAnnotation>,
    pub span: Span,
}

// ---------------------------------------------------------------------------
// Expressions
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Expression {
    pub kind: ExpressionKind,
    pub span: Span,
}

impl Expression {
    pub fn new(kind: ExpressionKind, span: Span) -> Self {
        Self { kind, span }
    }
    pub fn identifier(name: impl Into<String>, span: Span) -> Self {
        Expression::new(
            ExpressionKind::Identifier(Identifier::new(name, span)),
            span,
        )
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum LiteralValue {
    String(String),
    Number(f64),
    Boolean(bool),
    Null,
    RegExp { pattern: String, flags: String },
    BigInt(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Literal {
    pub value: LiteralValue,
    pub raw: Option<String>,
    pub span: Span,
}

impl Literal {
    pub fn string(s: impl Into<String>, span: Span) -> Self {
        Self {
            value: LiteralValue::String(s.into()),
            raw: None,
            span,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ExpressionKind {
    Identifier(Identifier),
    Literal(Literal),
    This,
    Super,
    Array(ArrayExpression),
    Object(ObjectExpression),
    Function(Function),
    Arrow(ArrowFunctionExpression),
    Class(Class),
    Sequence(SequenceExpression),
    Unary(UnaryExpression),
    Update(UpdateExpression),
    Binary(BinaryExpression),
    Logical(LogicalExpression),
    Assignment(AssignmentExpression),
    Conditional(ConditionalExpression),
    Member(MemberExpression),
    Call(CallExpression),
    New(NewExpression),
    Template(TemplateLiteral),
    TaggedTemplate(TaggedTemplateExpression),
    Await(Box<Expression>),
    Yield(YieldExpression),
    Import(ImportExpression),
    MetaProperty {
        meta: Identifier,
        property: Identifier,
    },
    Chain(Box<Expression>),
    // GTS-specific expression nodes:
    GtsShortcutFunction(GtsShortcutFunctionExpression),
    GtsShortcutArgument(GtsShortcutArgumentExpression),
    // TypeScript expression nodes (erased by `erase_ts`):
    TsAs {
        expression: Box<Expression>,
        type_annotation: TypeNode,
    },
    TsSatisfies {
        expression: Box<Expression>,
        type_annotation: TypeNode,
    },
    TsNonNull(Box<Expression>),
    TsTypeAssertion {
        type_annotation: TypeNode,
        expression: Box<Expression>,
    },
    TsInstantiation {
        expression: Box<Expression>,
        type_arguments: Vec<TypeNode>,
    },
    /// Loose-parser recovery expression.
    Raw {
        tokens: Vec<Token>,
        error: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArrayExpression {
    pub elements: Vec<Option<ArrayElement>>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ArrayElement {
    Expression(Expression),
    Spread(SpreadElement),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpreadElement {
    pub argument: Box<Expression>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObjectExpression {
    pub properties: Vec<ObjectProperty>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ObjectProperty {
    Property {
        key: PropertyKey,
        value: Expression,
        computed: bool,
        shorthand: bool,
        method: bool,
        kind: ObjectPropertyKind,
        span: Span,
    },
    Spread(SpreadElement),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObjectPropertyKind {
    Init,
    Get,
    Set,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArrowFunctionExpression {
    pub params: Vec<Pattern>,
    pub body: ArrowBody,
    pub expression: bool,
    pub is_async: bool,
    pub return_type: Option<TypeAnnotation>,
    pub type_parameters: Vec<TypeParameter>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ArrowBody {
    Block(BlockStatement),
    Expression(Box<Expression>),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SequenceExpression {
    pub expressions: Vec<Expression>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UnaryExpression {
    pub operator: String,
    pub prefix: bool,
    pub argument: Box<Expression>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UpdateExpression {
    pub operator: String,
    pub prefix: bool,
    pub argument: Box<Expression>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BinaryExpression {
    pub operator: String,
    pub left: Box<Expression>,
    pub right: Box<Expression>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LogicalExpression {
    pub operator: String,
    pub left: Box<Expression>,
    pub right: Box<Expression>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AssignmentExpression {
    pub operator: String,
    pub left: Box<Expression>,
    pub right: Box<Expression>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConditionalExpression {
    pub test: Box<Expression>,
    pub consequent: Box<Expression>,
    pub alternate: Box<Expression>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MemberExpression {
    pub object: Box<Expression>,
    pub property: Box<Expression>,
    pub computed: bool,
    pub optional: bool,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CallExpression {
    pub callee: Box<Expression>,
    pub arguments: Vec<CallArgument>,
    pub optional: bool,
    pub type_arguments: Vec<TypeNode>,
    /// Recorded left parenthesis range (port of `record_call_lparen_plugin.ts`).
    pub l_paren_range: Option<(usize, usize)>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CallArgument {
    Expression(Expression),
    Spread(SpreadElement),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NewExpression {
    pub callee: Box<Expression>,
    pub arguments: Vec<CallArgument>,
    pub type_arguments: Vec<TypeNode>,
    pub l_paren_range: Option<(usize, usize)>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TemplateLiteral {
    pub quasis: Vec<TemplateElement>,
    pub expressions: Vec<Expression>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TemplateElement {
    pub raw: String,
    pub cooked: String,
    pub tail: bool,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TaggedTemplateExpression {
    pub tag: Box<Expression>,
    pub quasi: TemplateLiteral,
    pub type_arguments: Vec<TypeNode>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct YieldExpression {
    pub argument: Option<Box<Expression>>,
    pub delegate: bool,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImportExpression {
    pub source: Box<Expression>,
    pub options: Option<Box<Expression>>,
    pub span: Span,
}

// ---------------------------------------------------------------------------
// Patterns (bindings / destructuring / assignment targets)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pattern {
    pub kind: PatternKind,
    pub type_annotation: Option<TypeAnnotation>,
    pub optional: bool,
    pub span: Span,
}

impl Pattern {
    pub fn new(kind: PatternKind, span: Span) -> Self {
        Self {
            kind,
            type_annotation: None,
            optional: false,
            span,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum PatternKind {
    Identifier(Identifier),
    Object(ObjectPattern),
    Array(ArrayPattern),
    Assignment(AssignmentPattern),
    Rest(RestElement),
    /// Used for assignment targets (`[a, b] = ...`, `obj.x = ...`).
    Member(Box<Expression>),
    Raw {
        tokens: Vec<Token>,
        error: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObjectPattern {
    pub properties: Vec<PatternProperty>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum PatternProperty {
    Property {
        key: PropertyKey,
        value: Pattern,
        shorthand: bool,
        computed: bool,
        span: Span,
    },
    Rest(RestElement),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArrayPattern {
    pub elements: Vec<Option<Pattern>>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AssignmentPattern {
    pub left: Box<Pattern>,
    pub right: Box<Expression>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RestElement {
    pub argument: Box<Pattern>,
    pub span: Span,
}

// ---------------------------------------------------------------------------
// TypeScript type nodes
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TypeNode {
    pub kind: TypeNodeKind,
    pub span: Span,
}

impl TypeNode {
    pub fn new(kind: TypeNodeKind, span: Span) -> Self {
        Self { kind, span }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TsTypeKeyword {
    Any,
    Unknown,
    Never,
    Void,
    Undefined,
    Null,
    Boolean,
    Number,
    String,
    Symbol,
    BigInt,
    Object,
    This,
    Intrinsic,
}

impl TsTypeKeyword {
    pub fn as_str(&self) -> &'static str {
        match self {
            TsTypeKeyword::Any => "any",
            TsTypeKeyword::Unknown => "unknown",
            TsTypeKeyword::Never => "never",
            TsTypeKeyword::Void => "void",
            TsTypeKeyword::Undefined => "undefined",
            TsTypeKeyword::Null => "null",
            TsTypeKeyword::Boolean => "boolean",
            TsTypeKeyword::Number => "number",
            TsTypeKeyword::String => "string",
            TsTypeKeyword::Symbol => "symbol",
            TsTypeKeyword::BigInt => "bigint",
            TsTypeKeyword::Object => "object",
            TsTypeKeyword::This => "this",
            TsTypeKeyword::Intrinsic => "intrinsic",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum TypeNodeKind {
    Keyword(TsTypeKeyword),
    Reference {
        type_name: Identifier,
        type_arguments: Vec<TypeNode>,
    },
    Array {
        element_type: Box<TypeNode>,
    },
    Tuple {
        elements: Vec<TupleElement>,
    },
    Union(Vec<TypeNode>),
    Intersection(Vec<TypeNode>),
    Literal(Literal),
    TemplateLiteral(TemplateLiteral),
    Function {
        params: Vec<TypeParameterLike>,
        return_type: Box<TypeNode>,
        type_parameters: Vec<TypeParameter>,
    },
    Constructor {
        params: Vec<TypeParameterLike>,
        return_type: Box<TypeNode>,
        type_parameters: Vec<TypeParameter>,
    },
    Object {
        members: Vec<TypeMember>,
    },
    TypeQuery {
        expr_name: String,
        type_arguments: Vec<TypeNode>,
    },
    IndexedAccess {
        object_type: Box<TypeNode>,
        index_type: Box<TypeNode>,
    },
    Conditional {
        check_type: Box<TypeNode>,
        extends_type: Box<TypeNode>,
        true_type: Box<TypeNode>,
        false_type: Box<TypeNode>,
    },
    Mapped {
        type_parameter: TypeParameter,
        name_type: Option<Box<TypeNode>>,
        optional: Option<String>,
        readonly: Option<String>,
        type_annotation: Option<Box<TypeNode>>,
    },
    Operator {
        operator: String,
        type_annotation: Box<TypeNode>,
    },
    Parenthesized(Box<TypeNode>),
    TypePredicate {
        parameter_name: Identifier,
        asserts: bool,
        type_annotation: Option<Box<TypeNode>>,
    },
    ImportType {
        argument: String,
        qualifier: Option<String>,
        type_arguments: Vec<TypeNode>,
    },
    /// Recovery node capturing a raw type slice when the pragmatic parser
    /// encounters a TypeScript type construct outside the supported subset.
    Raw {
        tokens: Vec<Token>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum TupleElement {
    Type(TypeNode),
    Named {
        label: Identifier,
        optional: bool,
        rest: bool,
        type_annotation: TypeNode,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TypeParameterLike {
    pub name: String,
    pub optional: bool,
    pub rest: bool,
    pub type_annotation: Option<TypeNode>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TypeParameter {
    pub name: Identifier,
    pub constraint: Option<Box<TypeNode>>,
    pub default: Option<Box<TypeNode>>,
    pub in_: bool,
    pub out_: bool,
    pub const_: bool,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum TypeMember {
    PropertySignature {
        key: PropertyKey,
        computed: bool,
        optional: bool,
        readonly: bool,
        type_annotation: Option<TypeNode>,
        span: Span,
    },
    MethodSignature {
        key: PropertyKey,
        computed: bool,
        optional: bool,
        type_parameters: Vec<TypeParameter>,
        params: Vec<TypeParameterLike>,
        return_type: Option<TypeNode>,
        span: Span,
    },
    IndexSignature {
        parameters: Vec<TypeParameterLike>,
        type_annotation: Option<TypeNode>,
        readonly: bool,
        span: Span,
    },
    CallSignature {
        type_parameters: Vec<TypeParameter>,
        params: Vec<TypeParameterLike>,
        return_type: Option<TypeNode>,
        span: Span,
    },
    ConstructSignature {
        type_parameters: Vec<TypeParameter>,
        params: Vec<TypeParameterLike>,
        return_type: Option<TypeNode>,
        span: Span,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TypeAnnotation {
    pub type_annotation: Box<TypeNode>,
    pub span: Span,
}

// ---------------------------------------------------------------------------
// TypeScript declarations (preserved in AST; erased by transform/erase_ts)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TsTypeAliasDeclaration {
    pub id: Identifier,
    pub type_parameters: Vec<TypeParameter>,
    pub type_annotation: TypeNode,
    pub declare: bool,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TsInterfaceDeclaration {
    pub id: Identifier,
    pub type_parameters: Vec<TypeParameter>,
    pub extends: Vec<TypeNode>,
    pub body: Vec<TypeMember>,
    pub declare: bool,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TsEnumMember {
    pub id: Identifier,
    pub initializer: Option<Expression>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TsEnumDeclaration {
    pub id: Identifier,
    pub members: Vec<TsEnumMember>,
    pub const_: bool,
    pub declare: bool,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TsModuleDeclaration {
    pub id: Identifier,
    pub body: Vec<Statement>,
    pub declare: bool,
    pub span: Span,
}

// ---------------------------------------------------------------------------
// Transformed / intermediate IR (see transform/gts.rs)
// ---------------------------------------------------------------------------

/// Which runtime binding access a GTS attribute carries (`as [private] Name`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BindingAccess {
    Public,
    Private,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExternalizedBinding {
    pub binding_name: Identifier,
    pub export: bool,
}

/// Intermediate representation of a GTS attribute tree, closely matching the
/// `{ name, positionals: () => [...], named: { attributes: [...] } | null }`
/// object literals emitted by `transform/gts.ts` and consumed by
/// `createDefine(rootVM, node)`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TransformedAttribute {
    pub name: String,
    pub positionals: Vec<Expression>,
    pub named: Option<Vec<TransformedAttribute>>,
    pub binding: Option<BindingAccess>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum TransformedItem {
    Statement(Statement),
    Define {
        id: usize,
        root: TransformedAttribute,
        bindings: Vec<ExternalizedBinding>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TransformedProgram {
    pub runtime_import_source: String,
    pub provider_import_source: String,
    pub bindings: Vec<ExternalizedBinding>,
    pub items: Vec<TransformedItem>,
    pub define_count: usize,
}

impl TransformedProgram {
    pub fn defines(&self) -> impl Iterator<Item = (usize, &TransformedAttribute, &[ExternalizedBinding])> {
        self.items.iter().filter_map(|item| match item {
            TransformedItem::Define {
                id,
                root,
                bindings,
            } => Some((*id, root, bindings.as_slice())),
            _ => None,
        })
    }
}
