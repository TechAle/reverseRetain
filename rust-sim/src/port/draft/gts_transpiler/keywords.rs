// Port of `packages/transpiler/src/keywords.ts`.
//
// `SPECIAL_IDENTIFIERS` contains JavaScript / TypeScript reserved words and
// contextual keywords that terminate the "named attribute definition" grammar
// and start a direct shortcut function (`GTSDirectFunction`) inside a named
// attribute block. It is also used by the lexer/parser helpers below.

pub const SPECIAL_IDENTIFIERS: &[&str] = &[
    // Always Reserved Words
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "import",
    "in",
    "instanceof",
    "new",
    "null",
    "return",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
    // Strict Mode Reserved Words
    "let",
    "static",
    "yield",
    "await",
    // Future Reserved Words
    "enum",
    "implements",
    "interface",
    "package",
    "private",
    "protected",
    "public",
    // Contextual Keywords (Identifier with special meaning in specific context)
    "as",
    "async",
    "from",
    "get",
    "of",
    "set",
    // TypeScript Keywords (Only taken from https://github.com/tc39/proposal-type-annotations)
    "type",
    // Our DSL Keywords
    "define",
];

pub fn is_special_identifier(word: &str) -> bool {
    SPECIAL_IDENTIFIERS.contains(&word)
}

/// Keywords that cannot be used as plain identifiers in expression position.
/// The lexer keeps all words as `Identifier` tokens (like loose acorn parsing),
/// and the parser decides from context whether a word is reserved. This helper
/// is used where a binding/identifier is expected.
pub fn is_reserved_word(word: &str) -> bool {
    matches!(
        word,
        "break"
            | "case"
            | "catch"
            | "class"
            | "const"
            | "continue"
            | "debugger"
            | "default"
            | "delete"
            | "do"
            | "else"
            | "export"
            | "extends"
            | "false"
            | "finally"
            | "for"
            | "function"
            | "if"
            | "import"
            | "in"
            | "instanceof"
            | "new"
            | "null"
            | "return"
            | "super"
            | "switch"
            | "this"
            | "throw"
            | "true"
            | "try"
            | "typeof"
            | "var"
            | "void"
            | "while"
            | "with"
            | "enum"
            | "implements"
            | "interface"
            | "package"
            | "private"
            | "protected"
            | "public"
            | "static"
            | "yield"
            | "let"
    )
}

/// Keywords that may appear as property names (`obj.default`, `{ class: 1 }`).
pub fn is_word_identifier(word: &str) -> bool {
    !word.is_empty()
        && word
            .chars()
            .next()
            .map(|c| c == '_' || c == '$' || c.is_alphabetic())
            .unwrap_or(false)
        && word
            .chars()
            .all(|c| c == '_' || c == '$' || c.is_alphanumeric())
}
