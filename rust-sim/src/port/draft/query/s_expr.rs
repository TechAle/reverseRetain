// Ported from packages/core/src/query/s_expr.ts (piovium/genius-invokation).
//! Parser and stringifiers for the tiny query S-expression language.
#![allow(dead_code, non_snake_case)]

use super::utils::{Expression, QueryError, QueryResult};

struct Parser<'a> {
    chars: Vec<char>,
    i: usize,
    _input: &'a str,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            chars: input.chars().collect(),
            i: 0,
            _input: input,
        }
    }

    fn skip_whitespace(&mut self) {
        while self.i < self.chars.len() {
            let ch = self.chars[self.i];
            if ch.is_whitespace() {
                self.i += 1;
                continue;
            }
            if ch == ';' {
                while self.i < self.chars.len() && self.chars[self.i] != '\n' {
                    self.i += 1;
                }
                continue;
            }
            break;
        }
    }

    fn slice(&self, start: usize, end: usize) -> String {
        self.chars[start..end].iter().collect()
    }

    fn parse_list(&mut self) -> QueryResult<Expression> {
        let open_paren = self.chars[self.i];
        let close_paren = match open_paren {
            '(' => ')',
            '[' => ']',
            '{' => '}',
            _ => return Err(QueryError::message("Invalid list opening bracket.")),
        };
        self.i += 1;

        let mut list = Vec::new();
        loop {
            self.skip_whitespace();
            if self.i >= self.chars.len() {
                return Err(QueryError::message(format!(
                    "Unexpected end of input: unclosed list started with '{open_paren}'."
                )));
            }
            if self.chars[self.i] == close_paren {
                self.i += 1;
                return Ok(Expression::List(list));
            }
            if matches!(self.chars[self.i], ')' | ']' | '}') {
                return Err(QueryError::message(format!(
                    "Unexpected character '{}' at position {}, expected closing bracket for '{}'.",
                    self.chars[self.i], self.i, open_paren
                )));
            }
            list.push(self.parse_value()?);
        }
    }

    fn parse_atom(&mut self) -> QueryResult<Expression> {
        let start = self.i;
        while self.i < self.chars.len() {
            let ch = self.chars[self.i];
            if ch.is_whitespace() || matches!(ch, '(' | ')' | '[' | ']' | '{' | '}' | ';') {
                break;
            }
            self.i += 1;
        }
        let token = self.slice(start, self.i);
        if token.is_empty() {
            return Err(QueryError::message("Unexpected empty token."));
        }

        let parsed_float = js_parse_float(&token);
        let likes_number = !parsed_float.is_nan();
        if likes_number {
            if let Some(number) = js_to_number(&token) {
                if number.is_finite() && !token.trim().is_empty() {
                    return Ok(Expression::Number(number));
                }
            }
            return Err(QueryError::message(format!(
                "Invalid number format '{token}' at position {start}."
            )));
        }
        Ok(Expression::String(token))
    }

    fn parse_string(&mut self) -> QueryResult<Expression> {
        let start = self.i;
        self.i += 1; // skip opening quote
        if self.i <= self.chars.len() {
            while self.i < self.chars.len() {
                if self.chars[self.i] == '"' {
                    let mut backslash_count = 0usize;
                    let mut j = self.i.saturating_sub(1);
                    while j > start && self.chars[j] == '\\' {
                        backslash_count += 1;
                        if j == 0 {
                            break;
                        }
                        j -= 1;
                    }
                    if backslash_count % 2 == 0 {
                        self.i += 1;
                        break;
                    }
                }
                self.i += 1;
            }
        }
        let str_token = self.slice(start, self.i);
        if str_token.len() < 2 || !str_token.ends_with('"') {
            return Err(QueryError::message(
                "Unexpected end of input: unclosed string literal.",
            ));
        }
        let value: String = serde_json::from_str(&str_token)
            .map_err(|e| QueryError::message(format!("Invalid string literal: {e}")))?;
        Ok(Expression::String(value))
    }

    fn parse_value(&mut self) -> QueryResult<Expression> {
        self.skip_whitespace();
        let ch = *self
            .chars
            .get(self.i)
            .ok_or_else(|| QueryError::message("Unexpected end of input."))?;
        if matches!(ch, '(' | '[' | '{') {
            self.parse_list()
        } else if ch == '"' {
            self.parse_string()
        } else {
            self.parse_atom()
        }
    }
}

/// Parses a string containing a single S-expression into a nested structure.
pub fn parseSExpr(input: &str) -> QueryResult<Expression> {
    if input.trim().is_empty() {
        return Err(QueryError::message(
            "Input is empty or contains only whitespace.",
        ));
    }
    let mut parser = Parser::new(input);
    let result = parser.parse_value()?;
    parser.skip_whitespace();
    if parser.i < parser.chars.len() {
        let rest: String = parser.chars[parser.i..].iter().collect();
        return Err(QueryError::message(format!(
            "Unexpected token at end of input: \"{rest}\""
        )));
    }
    Ok(result)
}

pub fn parse_sexpr(input: &str) -> QueryResult<Expression> {
    parseSExpr(input)
}

fn format_js_number(n: f64) -> String {
    if n.is_nan() {
        return "NaN".to_string();
    }
    if n == f64::INFINITY {
        return "Infinity".to_string();
    }
    if n == f64::NEG_INFINITY {
        return "-Infinity".to_string();
    }
    if n == 0.0 {
        // JS String(-0) === "0"
        return "0".to_string();
    }
    format!("{n}")
}

pub fn stringifySExpr(expr: &Expression) -> String {
    match expr {
        Expression::String(s) => serde_json::to_string(s).unwrap_or_else(|_| "\"\"".to_string()),
        Expression::Number(n) => format_js_number(*n),
        Expression::List(items) => {
            let inner = items
                .iter()
                .map(stringifySExpr)
                .collect::<Vec<_>>()
                .join(" ");
            format!("({inner})")
        }
    }
}

pub fn stringify_sexpr(expr: &Expression) -> String {
    stringifySExpr(expr)
}

fn can_be_bare_sexpr_string(value: &str) -> bool {
    if value.is_empty() {
        return false;
    }
    if value.starts_with('"') || value.starts_with('\'') {
        return false;
    }
    if value.chars().any(|ch| {
        ch.is_whitespace() || matches!(ch, '(' | ')' | '[' | ']' | '{' | '}' | ';' | '"' | '\\')
    }) {
        return false;
    }
    js_parse_float(value).is_nan()
}

fn stringify_sexpr_atom(expr: &Expression) -> String {
    match expr {
        Expression::Number(n) => format_js_number(*n),
        Expression::String(s) => {
            if can_be_bare_sexpr_string(s) {
                s.clone()
            } else {
                serde_json::to_string(s).unwrap_or_else(|_| "\"\"".to_string())
            }
        }
        Expression::List(_) => stringifySExpr(expr),
    }
}

pub fn prettyStringifySExpr(expr: &Expression) -> String {
    fn format(current: &Expression, column: usize) -> String {
        match current {
            Expression::String(_) | Expression::Number(_) => stringify_sexpr_atom(current),
            Expression::List(items) => {
                if items.is_empty() {
                    return "()".to_string();
                }
                if items.iter().all(|item| !item.is_list()) {
                    let inner = items
                        .iter()
                        .map(|item| format(item, column + 1))
                        .collect::<Vec<_>>()
                        .join(" ");
                    return format!("({inner})");
                }
                let head = &items[0];
                if head.is_string() || head.is_number() {
                    let head_text = stringify_sexpr_atom(head);
                    if items.len() == 1 {
                        return format!("({head_text})");
                    }
                    let continuation_column =
                        column + 1 + head_text.chars().count() + 1;
                    let continuation_indent = " ".repeat(continuation_column);
                    let first_arg = format(&items[1], continuation_column);
                    let rest_text = items[2..]
                        .iter()
                        .map(|item| {
                            format!(
                                "\n{}{}",
                                continuation_indent,
                                format(item, continuation_column)
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("");
                    format!("({head_text} {first_arg}{rest_text})")
                } else {
                    let continuation_column = column + 1;
                    let current_indent = " ".repeat(continuation_column);
                    let lines = items
                        .iter()
                        .map(|item| format(item, continuation_column))
                        .collect::<Vec<_>>();
                    format!("[{}]", lines.join(&format!("\n{current_indent}")))
                }
            }
        }
    }
    format(expr, 0)
}

pub fn pretty_stringify_sexpr(expr: &Expression) -> String {
    prettyStringifySExpr(expr)
}

fn normalize_decimal(slice: &str) -> Option<f64> {
    let mut s: String = slice.to_string();
    if let Some(rest) = s.strip_prefix('+') {
        s = rest.to_string();
    }
    if s.starts_with('.') {
        s = format!("0{s}");
    } else if s.starts_with("-.") {
        s = format!("-0{}", &s[1..]);
    }
    if s.ends_with('.') {
        s.push('0');
    }
    s.parse::<f64>().ok()
}

/// JS `parseFloat` (prefix parsing). Returns NaN when no numeric prefix exists.
fn js_parse_float(input: &str) -> f64 {
    let chars: Vec<char> = input.chars().collect();
    let len = chars.len();
    let mut i = 0usize;
    while i < len && chars[i].is_whitespace() {
        i += 1;
    }
    let start = i;
    let mut negative = false;
    if i < len && (chars[i] == '+' || chars[i] == '-') {
        negative = chars[i] == '-';
        i += 1;
    }
    if i + 8 <= len && chars[i..i + 8].iter().collect::<String>() == "Infinity" {
        return if negative {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }

    let mut had_digits = false;
    while i < len && chars[i].is_ascii_digit() {
        had_digits = true;
        i += 1;
    }
    if i < len && chars[i] == '.' {
        i += 1;
        while i < len && chars[i].is_ascii_digit() {
            had_digits = true;
            i += 1;
        }
    }
    if !had_digits {
        return f64::NAN;
    }
    let mantissa_end = i;
    if i < len && (chars[i] == 'e' || chars[i] == 'E') {
        let save = i;
        i += 1;
        if i < len && (chars[i] == '+' || chars[i] == '-') {
            i += 1;
        }
        let exp_digits_start = i;
        while i < len && chars[i].is_ascii_digit() {
            i += 1;
        }
        if i == exp_digits_start {
            i = save;
        }
    }
    let _ = mantissa_end;
    let slice: String = chars[start..i].iter().collect();
    normalize_decimal(&slice).unwrap_or(f64::NAN)
}

/// JS `Number(token)` conversion for the tokens accepted by the S-expr parser.
/// Returns `None` for `NaN`.
fn js_to_number(input: &str) -> Option<f64> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Some(0.0);
    }
    match trimmed {
        "Infinity" | "+Infinity" => return Some(f64::INFINITY),
        "-Infinity" => return Some(f64::NEG_INFINITY),
        _ => {}
    }
    if trimmed.starts_with("0x") || trimmed.starts_with("0X") {
        return u128::from_str_radix(&trimmed[2..], 16)
            .ok()
            .map(|v| v as f64);
    }
    if trimmed.starts_with("0b") || trimmed.starts_with("0B") {
        return u128::from_str_radix(&trimmed[2..], 2)
            .ok()
            .map(|v| v as f64);
    }
    if trimmed.starts_with("0o") || trimmed.starts_with("0O") {
        return u128::from_str_radix(&trimmed[2..], 8)
            .ok()
            .map(|v| v as f64);
    }

    // Validate that the whole string is a decimal number.
    let chars: Vec<char> = trimmed.chars().collect();
    let len = chars.len();
    let mut i = 0usize;
    if i < len && (chars[i] == '+' || chars[i] == '-') {
        i += 1;
    }
    let mut had_digits = false;
    while i < len && chars[i].is_ascii_digit() {
        had_digits = true;
        i += 1;
    }
    if i < len && chars[i] == '.' {
        i += 1;
        while i < len && chars[i].is_ascii_digit() {
            had_digits = true;
            i += 1;
        }
    }
    if !had_digits {
        return None;
    }
    if i < len && (chars[i] == 'e' || chars[i] == 'E') {
        i += 1;
        if i < len && (chars[i] == '+' || chars[i] == '-') {
            i += 1;
        }
        let exp_start = i;
        while i < len && chars[i].is_ascii_digit() {
            i += 1;
        }
        if i == exp_start {
            return None;
        }
    }
    if i != len {
        return None;
    }
    normalize_decimal(trimmed)
}
