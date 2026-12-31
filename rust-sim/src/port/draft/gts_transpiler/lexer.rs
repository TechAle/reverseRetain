//! Pure-Rust lexer for GTS (JavaScript/TypeScript superset).
//!
//! This replaces the acorn + `@sveltejs/acorn-typescript` tokenization used by
//! `packages/transpiler/src/parse/index.ts`. It produces tokens with byte spans
//! and line/column locations, keeps comments separately, and tracks
//! newline-before-token for ASI and the `define` statement lookahead rule.
//!
//! Template literals are lexed into `TemplateNoSub` / `TemplateHead` /
//! `TemplateMiddle` / `TemplateTail` tokens using a small context stack so
//! `${ ... }` expressions can contain nested templates and braces.

use crate::port::draft::gts_transpiler::types::{
    Comment, CommentKind, Position, Span, Token, TokenKind, TranspileError,
};

#[derive(Clone, Debug)]
pub struct LexResult {
    pub tokens: Vec<Token>,
    pub comments: Vec<Comment>,
}

pub fn tokenize(source: &str) -> Result<LexResult, TranspileError> {
    Lexer::new(source).run()
}

struct Lexer<'a> {
    source: &'a str,
    pos: usize,
    line: usize,
    column: usize,
    template_braces: Vec<usize>,
    comments: Vec<Comment>,
    tokens: Vec<Token>,
    regex_allowed: bool,
}

impl<'a> Lexer<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            pos: 0,
            line: 1,
            column: 0,
            template_braces: Vec::new(),
            comments: Vec::new(),
            tokens: Vec::new(),
            regex_allowed: true,
        }
    }

    fn position(&self) -> Position {
        Position {
            line: self.line,
            column: self.column,
        }
    }

    fn span_from(&self, start: usize, start_loc: Position) -> Span {
        Span::new(start, self.pos, start_loc, self.position())
    }

    fn rest(&self) -> &'a str {
        &self.source[self.pos..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn peek_at(&self, offset_chars: usize) -> Option<char> {
        self.rest().chars().nth(offset_chars)
    }

    fn starts_with(&self, s: &str) -> bool {
        self.rest().starts_with(s)
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        match c {
            '\n' => {
                self.line += 1;
                self.column = 0;
            }
            '\r' => {
                // Treat CRLF as a single line break.
                if self.peek() != Some('\n') {
                    self.line += 1;
                    self.column = 0;
                }
            }
            _ => {
                self.column += 1;
            }
        }
        Some(c)
    }

    fn bump_n(&mut self, n: usize) {
        for _ in 0..n {
            self.bump();
        }
    }

    fn error(&self, message: impl Into<String>, start: usize, start_loc: Position) -> TranspileError {
        TranspileError::new(
            message,
            Some(Span::new(start, self.pos, start_loc, self.position()).loc()),
        )
    }

    /// Skip whitespace and comments. Returns true if a line terminator was seen.
    fn skip_trivia(&mut self) -> Result<bool, TranspileError> {
        let mut saw_newline = false;
        loop {
            match self.peek() {
                Some('\n') | Some('\r') | Some('\u{2028}') | Some('\u{2029}') => {
                    saw_newline = true;
                    self.bump();
                }
                Some(c) if c.is_whitespace() => {
                    self.bump();
                }
                Some('#') if self.pos == 0 && self.starts_with("#!") => {
                    let start = self.pos;
                    let start_loc = self.position();
                    self.bump_n(2);
                    while let Some(c) = self.peek() {
                        if c == '\n' || c == '\r' {
                            break;
                        }
                        self.bump();
                    }
                    self.comments.push(Comment {
                        kind: CommentKind::Line,
                        value: self.source[start..self.pos].to_string(),
                        span: self.span_from(start, start_loc),
                    });
                }
                Some('/') if self.starts_with("//") => {
                    let start = self.pos;
                    let start_loc = self.position();
                    self.bump_n(2);
                    while let Some(c) = self.peek() {
                        if c == '\n' || c == '\r' || c == '\u{2028}' || c == '\u{2029}' {
                            break;
                        }
                        self.bump();
                    }
                    let value = self.source[start + 2..self.pos].to_string();
                    self.comments.push(Comment {
                        kind: CommentKind::Line,
                        value,
                        span: self.span_from(start, start_loc),
                    });
                }
                Some('/') if self.starts_with("/*") => {
                    let start = self.pos;
                    let start_loc = self.position();
                    self.bump_n(2);
                    let mut closed = false;
                    while let Some(c) = self.peek() {
                        if c == '*' && self.peek_at(1) == Some('/') {
                            self.bump_n(2);
                            closed = true;
                            break;
                        }
                        if c == '\n' || c == '\r' || c == '\u{2028}' || c == '\u{2029}' {
                            saw_newline = true;
                        }
                        self.bump();
                    }
                    if !closed {
                        return Err(self.error(
                            "Unterminated block comment",
                            start,
                            start_loc,
                        ));
                    }
                    let value = self.source[start + 2..self.pos - 2].to_string();
                    self.comments.push(Comment {
                        kind: CommentKind::Block,
                        value,
                        span: self.span_from(start, start_loc),
                    });
                }
                _ => break,
            }
        }
        Ok(saw_newline)
    }

    fn run(mut self) -> Result<LexResult, TranspileError> {
        loop {
            let had_newline = self.skip_trivia()?;
            let start = self.pos;
            let start_loc = self.position();
            if self.pos >= self.source.len() {
                self.tokens.push(Token {
                    kind: TokenKind::Eof,
                    text: String::new(),
                    span: Span::new(start, start, start_loc, start_loc),
                    had_newline_before: had_newline,
                });
                break;
            }

            let c = self.peek().unwrap();

            // Template tail/middle resume when `}` closes `${...}`.
            if c == '}' {
                if let Some(depth) = self.template_braces.last_mut() {
                    if *depth == 0 {
                        self.template_braces.pop();
                        self.bump();
                        let tok = self.scan_template_chunk(false, start, start_loc)?;
                        self.push_token(tok, had_newline);
                        continue;
                    } else {
                        *depth -= 1;
                    }
                }
            }

            let token = match c {
                '\'' | '"' => self.scan_string(c, start, start_loc)?,
                '`' => {
                    self.bump();
                    self.scan_template_chunk(true, start, start_loc)?
                }
                '0'..='9' => self.scan_number(start, start_loc)?,
                '.' if self.peek_at(1).map(|c| c.is_ascii_digit()).unwrap_or(false) => {
                    self.scan_number(start, start_loc)?
                }
                '#' if self
                    .peek_at(1)
                    .map(|c| is_ident_start(c))
                    .unwrap_or(false) =>
                {
                    self.bump();
                    let mut name = String::new();
                    while let Some(ch) = self.peek() {
                        if is_ident_continue(ch) {
                            name.push(ch);
                            self.bump();
                        } else {
                            break;
                        }
                    }
                    Token {
                        kind: TokenKind::PrivateIdentifier(name),
                        text: self.source[start..self.pos].to_string(),
                        span: self.span_from(start, start_loc),
                        had_newline_before: false,
                    }
                }
                c if is_ident_start(c) => self.scan_identifier(start, start_loc)?,
                '/' if self.regex_allowed && !self.starts_with("//") && !self.starts_with("/*") => {
                    self.scan_regex(start, start_loc)?
                }
                _ => self.scan_punctuation(start, start_loc)?,
            };

            if matches!(token.kind, TokenKind::LBrace) {
                if let Some(depth) = self.template_braces.last_mut() {
                    *depth += 1;
                }
            }

            self.push_token(token, had_newline);
        }

        Ok(LexResult {
            tokens: self.tokens,
            comments: self.comments,
        })
    }

    fn push_token(&mut self, mut token: Token, had_newline: bool) {
        token.had_newline_before = had_newline;
        self.regex_allowed = token_allows_regex_after(&token);
        self.tokens.push(token);
    }

    fn scan_identifier(&mut self, start: usize, start_loc: Position) -> Result<Token, TranspileError> {
        let mut name = String::new();
        while let Some(c) = self.peek() {
            if is_ident_continue(c) {
                name.push(c);
                self.bump();
            } else {
                break;
            }
        }
        Ok(Token {
            kind: TokenKind::Identifier(name),
            text: self.source[start..self.pos].to_string(),
            span: self.span_from(start, start_loc),
            had_newline_before: false,
        })
    }

    fn scan_number(&mut self, start: usize, start_loc: Position) -> Result<Token, TranspileError> {
        if self.peek() == Some('0') {
            match self.peek_at(1) {
                Some('x') | Some('X') => {
                    self.bump_n(2);
                    while let Some(c) = self.peek() {
                        if c.is_ascii_hexdigit() || c == '_' {
                            self.bump();
                        } else {
                            break;
                        }
                    }
                    return self.finish_number(start, start_loc);
                }
                Some('b') | Some('B') => {
                    self.bump_n(2);
                    while let Some(c) = self.peek() {
                        if c == '0' || c == '1' || c == '_' {
                            self.bump();
                        } else {
                            break;
                        }
                    }
                    return self.finish_number(start, start_loc);
                }
                Some('o') | Some('O') => {
                    self.bump_n(2);
                    while let Some(c) = self.peek() {
                        if ('0'..='7').contains(&c) || c == '_' {
                            self.bump();
                        } else {
                            break;
                        }
                    }
                    return self.finish_number(start, start_loc);
                }
                _ => {}
            }
        }
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() || c == '_' {
                self.bump();
            } else {
                break;
            }
        }
        if self.peek() == Some('.') {
            self.bump();
            while let Some(c) = self.peek() {
                if c.is_ascii_digit() || c == '_' {
                    self.bump();
                } else {
                    break;
                }
            }
        }
        if matches!(self.peek(), Some('e') | Some('E')) {
            self.bump();
            if matches!(self.peek(), Some('+') | Some('-')) {
                self.bump();
            }
            let digit_start = self.pos;
            while let Some(c) = self.peek() {
                if c.is_ascii_digit() || c == '_' {
                    self.bump();
                } else {
                    break;
                }
            }
            if self.pos == digit_start {
                return Err(self.error("Invalid numeric exponent", start, start_loc));
            }
        }
        self.finish_number(start, start_loc)
    }

    fn finish_number(&mut self, start: usize, start_loc: Position) -> Result<Token, TranspileError> {
        if self.peek() == Some('n') {
            self.bump();
            let raw = self.source[start..self.pos].to_string();
            return Ok(Token {
                kind: TokenKind::BigInt(raw.trim_end_matches('n').to_string()),
                text: raw,
                span: self.span_from(start, start_loc),
                had_newline_before: false,
            });
        }
        let raw = self.source[start..self.pos].to_string();
        let cleaned: String = raw.chars().filter(|c| *c != '_').collect();
        let value = if let Some(hex) = cleaned.strip_prefix("0x").or_else(|| cleaned.strip_prefix("0X")) {
            u128::from_str_radix(hex, 16).map(|v| v as f64).ok()
        } else if let Some(bin) = cleaned.strip_prefix("0b").or_else(|| cleaned.strip_prefix("0B")) {
            u128::from_str_radix(bin, 2).map(|v| v as f64).ok()
        } else if let Some(oct) = cleaned.strip_prefix("0o").or_else(|| cleaned.strip_prefix("0O")) {
            u128::from_str_radix(oct, 8).map(|v| v as f64).ok()
        } else {
            cleaned.parse::<f64>().ok()
        };
        let value = value.ok_or_else(|| self.error("Invalid number literal", start, start_loc))?;
        Ok(Token {
            kind: TokenKind::Number(value),
            text: raw,
            span: self.span_from(start, start_loc),
            had_newline_before: false,
        })
    }

    /// Read an escape sequence after the backslash has been consumed.
    fn read_escape(&mut self) -> Option<char> {
        let c = self.bump()?;
        let out = match c {
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'b' => '\u{0008}',
            'f' => '\u{000c}',
            'v' => '\u{000b}',
            '0' => '\0',
            'x' => {
                let mut v = 0u32;
                for _ in 0..2 {
                    let h = self.bump()?;
                    v = v * 16 + h.to_digit(16).unwrap_or(0);
                }
                char::from_u32(v).unwrap_or('\0')
            }
            'u' => {
                if self.peek() == Some('{') {
                    self.bump();
                    let mut v = 0u32;
                    while let Some(ch) = self.peek() {
                        if ch == '}' {
                            self.bump();
                            break;
                        }
                        v = v * 16 + ch.to_digit(16).unwrap_or(0);
                        self.bump();
                    }
                    char::from_u32(v).unwrap_or('\0')
                } else {
                    let mut v = 0u32;
                    for _ in 0..4 {
                        let h = self.bump()?;
                        v = v * 16 + h.to_digit(16).unwrap_or(0);
                    }
                    char::from_u32(v).unwrap_or('\0')
                }
            }
            '\n' => '\0', // line continuation: represented as NUL then filtered below
            '\r' => {
                if self.peek() == Some('\n') {
                    self.bump();
                }
                '\0'
            }
            other => other,
        };
        Some(out)
    }

    fn scan_string(
        &mut self,
        quote: char,
        start: usize,
        start_loc: Position,
    ) -> Result<Token, TranspileError> {
        self.bump(); // opening quote
        let mut cooked = String::new();
        loop {
            match self.peek() {
                None => return Err(self.error("Unterminated string literal", start, start_loc)),
                Some(c) if c == quote => {
                    self.bump();
                    break;
                }
                Some('\n') | Some('\r') => {
                    return Err(self.error("Unterminated string literal", start, start_loc));
                }
                Some('\\') => {
                    self.bump();
                    if let Some(ch) = self.read_escape() {
                        if ch != '\0' {
                            cooked.push(ch);
                        }
                    }
                }
                Some(c) => {
                    cooked.push(c);
                    self.bump();
                }
            }
        }
        Ok(Token {
            kind: TokenKind::String(cooked),
            text: self.source[start..self.pos].to_string(),
            span: self.span_from(start, start_loc),
            had_newline_before: false,
        })
    }

    /// Scan a template chunk. `start` points at the opening backtick (when
    /// `is_head`) or at the `}` that closed `${...}`. The current position is
    /// just after that marker. Emits a template token ending before the next
    /// backtick / `${`.
    fn scan_template_chunk(
        &mut self,
        is_head: bool,
        start: usize,
        start_loc: Position,
    ) -> Result<Token, TranspileError> {
        let mut raw = String::new();
        let mut cooked = String::new();
        loop {
            match self.peek() {
                None => {
                    return Err(self.error("Unterminated template literal", start, start_loc))
                }
                Some('`') => {
                    self.bump();
                    let raw_text = raw.clone();
                    let kind = if is_head {
                        TokenKind::TemplateNoSub {
                            raw: raw_text,
                            cooked,
                        }
                    } else {
                        TokenKind::TemplateTail {
                            raw: raw_text,
                            cooked,
                        }
                    };
                    return Ok(Token {
                        kind,
                        text: self.source[start..self.pos].to_string(),
                        span: self.span_from(start, start_loc),
                        had_newline_before: false,
                    });
                }
                Some('$') if self.peek_at(1) == Some('{') => {
                    self.bump_n(2);
                    self.template_braces.push(0);
                    let raw_text = raw.clone();
                    let kind = if is_head {
                        TokenKind::TemplateHead {
                            raw: raw_text,
                            cooked,
                        }
                    } else {
                        TokenKind::TemplateMiddle {
                            raw: raw_text,
                            cooked,
                        }
                    };
                    return Ok(Token {
                        kind,
                        text: self.source[start..self.pos].to_string(),
                        span: self.span_from(start, start_loc),
                        had_newline_before: false,
                    });
                }
                Some('\\') => {
                    let esc_start = self.pos;
                    self.bump();
                    raw.push('\\');
                    let c = self.bump().unwrap_or('\\');
                    raw.push(c);
                    if c == '\r' && self.peek() == Some('\n') {
                        raw.push('\n');
                        self.bump();
                    }
                    // Re-decode the escape from raw slice for the cooked value.
                    let raw_esc = &self.source[esc_start..self.pos];
                    self.decode_template_escape(raw_esc, &mut cooked);
                }
                Some(c) => {
                    raw.push(c);
                    cooked.push(c);
                    self.bump();
                }
            }
        }
    }

    fn decode_template_escape(&self, raw_esc: &str, cooked: &mut String) {
        let mut chars = raw_esc.chars();
        chars.next(); // backslash
        match chars.next() {
            Some('n') => cooked.push('\n'),
            Some('r') => cooked.push('\r'),
            Some('t') => cooked.push('\t'),
            Some('b') => cooked.push('\u{0008}'),
            Some('f') => cooked.push('\u{000c}'),
            Some('v') => cooked.push('\u{000b}'),
            Some('0') => cooked.push('\0'),
            Some('\n') => {}
            Some('\r') => {}
            Some('x') => {
                let hex: String = chars.collect();
                let v = u32::from_str_radix(&hex[..hex.len().min(2)], 16).unwrap_or(0);
                if let Some(c) = char::from_u32(v) {
                    cooked.push(c);
                }
            }
            Some('u') => {
                let rest: String = chars.collect();
                if let Some(inner) = rest.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
                    if let Ok(v) = u32::from_str_radix(inner, 16) {
                        if let Some(c) = char::from_u32(v) {
                            cooked.push(c);
                        }
                    }
                } else if rest.len() >= 4 {
                    if let Ok(v) = u32::from_str_radix(&rest[..4], 16) {
                        if let Some(c) = char::from_u32(v) {
                            cooked.push(c);
                        }
                    }
                }
            }
            Some(other) => cooked.push(other),
            None => {}
        }
    }

    fn scan_regex(&mut self, start: usize, start_loc: Position) -> Result<Token, TranspileError> {
        self.bump(); // '/'
        let mut pattern = String::new();
        let mut in_class = false;
        let mut closed = false;
        while let Some(c) = self.peek() {
            match c {
                '\n' | '\r' => {
                    return Err(self.error("Unterminated regular expression", start, start_loc))
                }
                '\\' => {
                    pattern.push(c);
                    self.bump();
                    if let Some(next) = self.bump() {
                        pattern.push(next);
                    }
                }
                '[' => {
                    in_class = true;
                    pattern.push(c);
                    self.bump();
                }
                ']' => {
                    in_class = false;
                    pattern.push(c);
                    self.bump();
                }
                '/' if !in_class => {
                    self.bump();
                    closed = true;
                    break;
                }
                _ => {
                    pattern.push(c);
                    self.bump();
                }
            }
        }
        if !closed {
            return Err(self.error("Unterminated regular expression", start, start_loc));
        }
        let mut flags = String::new();
        while let Some(c) = self.peek() {
            if c.is_ascii_alphabetic() {
                flags.push(c);
                self.bump();
            } else {
                break;
            }
        }
        Ok(Token {
            kind: TokenKind::RegExp { pattern, flags },
            text: self.source[start..self.pos].to_string(),
            span: self.span_from(start, start_loc),
            had_newline_before: false,
        })
    }

    fn scan_punctuation(
        &mut self,
        start: usize,
        start_loc: Position,
    ) -> Result<Token, TranspileError> {
        // Longest-match operator table.
        let table: &[(&str, TokenKind)] = &[
            (">>>=", TokenKind::GtGtGtAssign),
            ("===", TokenKind::EqEqEq),
            ("!==", TokenKind::NotEqEq),
            (">>>", TokenKind::GtGtGt),
            ("**=", TokenKind::StarStarAssign),
            ("<<=", TokenKind::LtLtAssign),
            (">>=", TokenKind::GtGtAssign),
            ("&&=", TokenKind::AmpAmpAssign),
            ("||=", TokenKind::PipePipeAssign),
            ("??=", TokenKind::QuestionQuestionAssign),
            ("...", TokenKind::Ellipsis),
            ("=>", TokenKind::Arrow),
            ("==", TokenKind::EqEq),
            ("!=", TokenKind::NotEq),
            ("<=", TokenKind::LtEq),
            (">=", TokenKind::GtEq),
            ("<<", TokenKind::LtLt),
            (">>", TokenKind::GtGt),
            ("++", TokenKind::PlusPlus),
            ("--", TokenKind::MinusMinus),
            ("&&", TokenKind::AmpAmp),
            ("||", TokenKind::PipePipe),
            ("??", TokenKind::QuestionQuestion),
            ("**", TokenKind::StarStar),
            ("+=", TokenKind::PlusAssign),
            ("-=", TokenKind::MinusAssign),
            ("*=", TokenKind::StarAssign),
            ("/=", TokenKind::SlashAssign),
            ("%=", TokenKind::PercentAssign),
            ("&=", TokenKind::AmpAssign),
            ("|=", TokenKind::PipeAssign),
            ("^=", TokenKind::CaretAssign),
            ("?.", TokenKind::QuestionDot),
            ("(", TokenKind::LParen),
            (")", TokenKind::RParen),
            ("{", TokenKind::LBrace),
            ("}", TokenKind::RBrace),
            ("[", TokenKind::LBracket),
            ("]", TokenKind::RBracket),
            (";", TokenKind::Semi),
            (",", TokenKind::Comma),
            (":", TokenKind::Colon),
            (".", TokenKind::Dot),
            ("?", TokenKind::Question),
            ("=", TokenKind::Assign),
            ("+", TokenKind::Plus),
            ("-", TokenKind::Minus),
            ("*", TokenKind::Star),
            ("/", TokenKind::Slash),
            ("%", TokenKind::Percent),
            ("!", TokenKind::Bang),
            ("~", TokenKind::Tilde),
            ("&", TokenKind::Amp),
            ("|", TokenKind::Pipe),
            ("^", TokenKind::Caret),
            ("<", TokenKind::Lt),
            (">", TokenKind::Gt),
            ("@", TokenKind::At),
        ];

        // `?.` followed by a decimal digit is `?` + `.number`.
        let mut chosen: Option<(&str, TokenKind)> = None;
        for (text, kind) in table {
            if *text == "?." && self.peek_at(2).map(|c| c.is_ascii_digit()).unwrap_or(false) {
                continue;
            }
            if self.starts_with(text) {
                chosen = Some((text, kind.clone()));
                break;
            }
        }
        let (text, kind) = match chosen {
            Some(v) => v,
            None => {
                let c = self.peek().unwrap();
                return Err(self.error(
                    format!("Unexpected character '{}'", c),
                    start,
                    start_loc,
                ));
            }
        };
        self.bump_n(text.chars().count());
        Ok(Token {
            kind,
            text: self.source[start..self.pos].to_string(),
            span: self.span_from(start, start_loc),
            had_newline_before: false,
        })
    }
}

fn is_ident_start(c: char) -> bool {
    c == '_' || c == '$' || c.is_alphabetic() || (c as u32) > 0x7f && !c.is_whitespace()
}

fn is_ident_continue(c: char) -> bool {
    is_ident_start(c) || c.is_alphanumeric() || c == '\u{200c}' || c == '\u{200d}'
}

fn token_allows_regex_after(token: &Token) -> bool {
    match &token.kind {
        TokenKind::Identifier(word) => matches!(
            word.as_str(),
            "return"
                | "throw"
                | "case"
                | "delete"
                | "void"
                | "typeof"
                | "instanceof"
                | "in"
                | "of"
                | "new"
                | "yield"
                | "await"
                | "else"
                | "do"
                | "export"
                | "default"
        ),
        TokenKind::Number(_)
        | TokenKind::String(_)
        | TokenKind::BigInt(_)
        | TokenKind::RegExp { .. }
        | TokenKind::TemplateNoSub { .. }
        | TokenKind::TemplateTail { .. }
        | TokenKind::RParen
        | TokenKind::RBracket
        | TokenKind::RBrace
        | TokenKind::PlusPlus
        | TokenKind::MinusMinus => false,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenizes_gts_snippet() {
        let src = r#"
define status {
  id 106 as Frozen;
  on increaseDamaged {
    when :( ([DamageType.Pyro] as DamageType[]).includes(:e.type) );
    :e.increaseDamage(2);
  };
};
"#;
        let res = tokenize(src).unwrap();
        assert!(res.tokens.iter().any(|t| t.is_word("define")));
        assert!(res.tokens.iter().any(|t| t.is_word("Frozen")));
        assert!(res.tokens.last().unwrap().is_eof());
    }
}
