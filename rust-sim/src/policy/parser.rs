use super::*;
use crate::model::{capitalize, Data};

#[derive(Clone, Debug, PartialEq)]
enum Tok { Ident(String), Str(String), Num(i32), Sym(String) }

struct RuleAst {
    cond: Cond,
    action: PolicyAction,
    goto_name: Option<String>,
    line: usize,
}

struct StageAst { name: String, rules: Vec<RuleAst> }


#[derive(Clone, Copy, PartialEq, Eq)]
enum ExpandCtx { Top, Stage, Mulligan }

fn expand_combine(parent: Option<&str>, child: &str) -> String {
    match parent {
        Some(p) if !p.trim().is_empty() => format!("({}) && ({})", p.trim(), child.trim()),
        _ => child.trim().to_string(),
    }
}

fn parse_if_header(line: &str) -> Result<Option<String>, String> {
    let t = line.trim();
    let low = t.to_lowercase();
    if low.starts_with("if ") && t.ends_with('{') {
        let cond = t[3..t.len()-1].trim();
        if cond.is_empty() { return Err("condizione if vuota".into()); }
        return Ok(Some(cond.to_string()));
    }
    Ok(None)
}

fn combine_stage_rule(line: &str, parent: Option<&str>) -> String {
    let Some(p) = parent else { return line.trim().to_string(); };
    let (head, goto_part) = if let Some((a, b)) = split_top_keyword(line, &["->", " then "]) {
        (a.trim().to_string(), Some(b.trim().to_string()))
    } else { (line.trim().to_string(), None) };
    let (action, cond) = if let Some((a, b)) = split_top_keyword(&head, &[" if ", "\tif "]) {
        (a.trim().to_string(), Some(b.trim().to_string()))
    } else { (head.trim().to_string(), None) };
    let new_cond = match cond {
        Some(c) => format!("({}) && ({})", c.trim(), p.trim()),
        None => p.trim().to_string(),
    };
    let mut out = format!("{} if {}", action, new_cond);
    if let Some(g) = goto_part {
        let g = g.strip_prefix("goto ").unwrap_or(&g).trim();
        out.push_str(" -> ");
        out.push_str(g);
    }
    out
}

fn transform_mulligan_line(line: &str, parent: Option<&str>) -> Result<String, String> {
    let mut t = line.trim().to_string();
    let low = t.to_lowercase();
    if low.starts_with("mulligan ") {
        t = t[9..].trim().to_string();
    }
    let low2 = t.to_lowercase();
    if !low2.starts_with("keep ") {
        return Err(format!("dentro mulligan {{ }} sono supportate solo regole keep: '{}'", line.trim()));
    }
    let rest = t[5..].trim();
    let (head, cond) = if let Some((a, b)) = split_top_keyword(rest, &[" if ", "\tif "]) {
        (a.trim().to_string(), Some(b.trim().to_string()))
    } else { (rest.to_string(), None) };
    let mut out = format!("mulligan keep {}", head);
    if let Some(c) = cond {
        let cc = expand_combine(parent, &c);
        out.push_str(" if ");
        out.push_str(&cc);
    } else if let Some(p) = parent {
        out.push_str(" if ");
        out.push_str(p.trim());
    }
    Ok(out)
}

fn expand_block_contents(
    input: &[(usize, String)], i: &mut usize, parent: Option<&str>, ctx: ExpandCtx,
    stop_on_else: bool, out: &mut Vec<(usize, String)>,
) -> Result<Option<(usize, String)>, String> {
    while *i < input.len() {
        let (ln, line) = input[*i].clone();
        let trim = line.trim();
        let low = trim.to_lowercase();
        if trim == "}" {
            *i += 1;
            return Ok(None);
        }
        if trim == "else {" || trim == "} else {" || low.starts_with("} else") || (low.starts_with("else") && trim.ends_with('{')) {
            if stop_on_else {
                *i += 1;
                return Ok(Some((ln, trim.to_string())));
            }
            return Err(format!("line {ln}: else senza if corrispondente"));
        }
        if let Some(cond) = parse_if_header(trim).map_err(|e| format!("line {ln}: {e}"))? {
            *i += 1;
            let then_parent = expand_combine(parent, &cond);
            let marker = expand_block_contents(input, i, Some(&then_parent), ctx, true, out)?;
            if let Some((eln, eline)) = marker {
                if !(eline == "} else {" || eline == "else {") {
                    return Err(format!("line {eln}: supportato solo '}} else {{' (oppure 'else {{')"));
                }
                let neg = format!("!({})", cond);
                let else_parent = expand_combine(parent, &neg);
                expand_block_contents(input, i, Some(&else_parent), ctx, false, out)?;
            }
            continue;
        }
        match ctx {
            ExpandCtx::Top => out.push((ln, trim.to_string())),
            ExpandCtx::Stage => out.push((ln, combine_stage_rule(trim, parent))),
            ExpandCtx::Mulligan => {
                let ml = transform_mulligan_line(trim, parent).map_err(|e| format!("line {ln}: {e}"))?;
                out.push((ln, ml));
            }
        }
        *i += 1;
    }
    Err("blocco non chiuso (manca '}')".into())
}


struct FuncDef {
    name: String,
    params: Vec<String>,
    body: Vec<(usize, String)>,
}

fn parse_func_header(line: &str, ln: usize) -> Result<Option<(String, Vec<String>)>, String> {
    let low = line.to_lowercase();
    if !low.starts_with("func ") { return Ok(None); }
    let rest = line[5..].trim();
    if !rest.ends_with('{') { return Err(format!("line {ln}: funzione senza '{{'")); }
    let head = rest[..rest.len()-1].trim();
    let Some(lp) = head.find('(') else { return Err(format!("line {ln}: funzione senza parametri '(...)'")); };
    let Some(rp) = head.rfind(')') else { return Err(format!("line {ln}: manca ')' nella funzione")); };
    let name = head[..lp].trim().to_string();
    if name.is_empty() { return Err(format!("line {ln}: nome funzione mancante")); }
    let params_s = head[lp+1..rp].trim();
    let params = if params_s.is_empty() { vec![] } else {
        params_s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
    };
    Ok(Some((name, params)))
}

fn parse_call_line(line: &str, ln: usize) -> Result<Option<(String, Vec<String>, Option<String>)>, String> {
    let t = line.trim();
    if !t.to_lowercase().starts_with("call ") { return Ok(None); }
    let rest = t[5..].trim_start();
    let Some(lp) = rest.find('(') else { return Err(format!("line {ln}: chiamata funzione senza '('")); };
    let name = rest[..lp].trim().to_string();
    if name.is_empty() { return Err(format!("line {ln}: nome funzione mancante")); }
    let after = &rest[lp+1..];
    let Some(rp) = after.find(')') else { return Err(format!("line {ln}: chiamata funzione senza ')'")); };
    let args_s = after[..rp].trim();
    let args = if args_s.is_empty() { vec![] } else {
        args_s.split(',').map(|x| x.trim().to_string()).collect()
    };
    let tail = after[rp+1..].trim();
    let cond = if tail.is_empty() { None } else if tail.to_lowercase().starts_with("if ") {
        Some(tail[3..].trim().to_string())
    } else {
        return Err(format!("line {ln}: testo inatteso dopo chiamata funzione: {tail}"));
    };
    Ok(Some((name, args, cond)))
}

fn substitute_param(line: &str, name: &str, value: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    let mut quote: Option<char> = None;
    while i < chars.len() {
        let c = chars[i];
        if let Some(q) = quote {
            out.push(c);
            if c == '\\' && i + 1 < chars.len() { out.push(chars[i + 1]); i += 2; continue; }
            if c == q { quote = None; }
            i += 1;
            continue;
        }
        if c == '"' || c == '\'' { quote = Some(c); out.push(c); i += 1; continue; }
        if c.is_alphabetic() || c == '_' {
            let start = i;
            i += 1;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_' || chars[i] == '.') { i += 1; }
            let ident: String = chars[start..i].iter().collect();
            if ident == name { out.push_str(value); } else { out.push_str(&ident); }
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

fn expand_function_calls(
    lines: &[(usize, String)], funcs: &[FuncDef], depth: usize,
) -> Result<Vec<(usize, String)>, String> {
    if depth > 8 { return Err("chiamate funzione troppo profonde/ricorsive".into()); }
    let mut out = Vec::new();
    for (ln, line) in lines {
        if let Some((fname, args, caller_cond)) = parse_call_line(line, *ln)? {
            let Some(f) = funcs.iter().find(|f| f.name.eq_ignore_ascii_case(&fname)) else {
                return Err(format!("line {ln}: funzione sconosciuta '{fname}'"));
            };
            if f.params.len() != args.len() {
                return Err(format!("line {ln}: funzione '{fname}' richiede {} argomenti, ricevuti {}", f.params.len(), args.len()));
            }
            // Prima sostituisci i parametri nel corpo della funzione.
            let mut substituted: Vec<(usize, String)> = Vec::new();
            for (bl, bline) in &f.body {
                let mut l = bline.clone();
                for (param, arg) in f.params.iter().zip(args.iter()) {
                    l = substitute_param(&l, param, arg);
                }
                substituted.push((*bl, l));
            }
            // Espandi eventuali blocchi if/else interni alla funzione.
            substituted.push((*ln, "}".to_string()));
            let mut local_out: Vec<(usize, String)> = Vec::new();
            let mut local_i = 0usize;
            expand_block_contents(&substituted, &mut local_i, None, ExpandCtx::Stage, false, &mut local_out)?;
            // Applica la condizione del chiamante a ogni regola della funzione.
            let mut expanded_body = Vec::new();
            for (bl, l) in local_out {
                let l = if let Some(c) = &caller_cond { combine_stage_rule(&l, Some(c)) } else { l };
                expanded_body.push((bl, l));
            }
            let nested = expand_function_calls(&expanded_body, funcs, depth + 1)?;
            out.extend(nested);
        } else {
            out.push((*ln, line.clone()));
        }
    }
    Ok(out)
}

fn expand_policy_blocks(source: &str) -> Result<Vec<(usize, String)>, String> {
    let mut input_raw: Vec<(usize, String)> = Vec::new();
    for (idx, raw) in source.lines().enumerate() {
        let line = strip_comment(raw).trim().trim_end_matches(';').trim().to_string();
        if !line.is_empty() { input_raw.push((idx + 1, line)); }
    }
    // Estrai le definizioni di funzione top-level prima di processare stage/mulligan.
    let mut funcs: Vec<FuncDef> = Vec::new();
    let mut input: Vec<(usize, String)> = Vec::new();
    let mut fi = 0usize;
    while fi < input_raw.len() {
        let (ln, line) = input_raw[fi].clone();
        if let Some((fname, params)) = parse_func_header(&line, ln)? {
            fi += 1;
            let mut body = Vec::new();
            let mut depth_braces = 1i32;
            let mut closed = false;
            while fi < input_raw.len() {
                let (bl, bline) = input_raw[fi].clone();
                fi += 1;
                let opens = bline.chars().filter(|&c| c == '{').count() as i32;
                let closes = bline.chars().filter(|&c| c == '}').count() as i32;
                if depth_braces + opens - closes <= 0 {
                    closed = true;
                    break;
                }
                body.push((bl, bline));
                depth_braces += opens - closes;
            }
            if !closed { return Err(format!("line {ln}: funzione '{fname}' non chiusa")); }
            funcs.push(FuncDef { name: fname, params, body });
            continue;
        }
        input.push((ln, line));
        fi += 1;
    }
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < input.len() {
        let (ln, line) = input[i].clone();
        let trim = line.trim();
        let low = trim.to_lowercase();
        if low.starts_with("stage ") {
            if trim.ends_with('{') {
                out.push((ln, trim.to_string()));
                i += 1;
                expand_block_contents(&input, &mut i, None, ExpandCtx::Stage, false, &mut out)?;
                out.push((ln, "}".to_string()));
                continue;
            }
            out.push((ln, trim.to_string()));
            i += 1;
            continue;
        }
        if low.starts_with("mulligan") && trim.ends_with('{') && !low.starts_with("mulligan keep") {
            i += 1;
            expand_block_contents(&input, &mut i, None, ExpandCtx::Mulligan, false, &mut out)?;
            continue;
        }
        out.push((ln, trim.to_string()));
        i += 1;
    }
    expand_function_calls(&out, &funcs, 0)
}

pub fn compile_policy(source: &str, data: &Data) -> Result<PolicyProgram, String> {
    STAGE_NAMES.with(|m| m.borrow_mut().clear());
    let mut name = "policy".to_string();
    let mut deck_query = None;
    let mut max_rounds = 2u32;
    let mut max_actions = 60usize;
    let mut reset_flags_each_round = false;
    let mut initial_state = "inizio".to_string();
    let mut mulligan_keep: Option<Vec<String>> = None;
    let mut mulligan_keep_rules: Vec<(String, Cond)> = vec![];
    let mut start_active = TargetSel::Index(0);
    let mut flag_names: Vec<String> = vec![];
    let mut stages_ast: Vec<StageAst> = vec![];
    let mut cur_stage: Option<StageAst> = None;
    let mut in_policy = false;
    let mut seen_policy = false;

    let expanded_lines = expand_policy_blocks(source)?;
    for (lineno, raw_line) in expanded_lines {
        let line = strip_comment(&raw_line).trim().trim_end_matches(';').trim().to_string();
        if line.is_empty() { continue; }
        if line.starts_with("policy ") {
            let toks = lex(&line, lineno)?;
            // policy "Name" {
            if let Some(Tok::Str(n)) = toks.get(1) { name = n.clone(); }
            in_policy = true; seen_policy = true;
            continue;
        }
        if line == "}" {
            if cur_stage.is_some() { stages_ast.push(cur_stage.take().unwrap()); }
            else { in_policy = false; }
            continue;
        }
        if !in_policy {
            if seen_policy { continue; }
            // allow files without outer policy block
            in_policy = true;
        }
        let lower = line.to_lowercase();
        if cur_stage.is_none() {
            if lower.starts_with("deck ") {
                let toks = lex(&line, lineno)?;
                if let Some(Tok::Str(s)) = toks.get(1) { deck_query = Some(s.clone()); }
                continue;
            }
            if lower.starts_with("rounds ") {
                let toks = lex(&line, lineno)?;
                if let Some(Tok::Num(n)) = toks.get(1) { max_rounds = (*n).max(1) as u32; }
                continue;
            }
            if lower.starts_with("max_actions ") {
                let toks = lex(&line, lineno)?;
                if let Some(Tok::Num(n)) = toks.get(1) { max_actions = (*n).max(1) as usize; }
                continue;
            }
            if lower.starts_with("reset_flags") {
                reset_flags_each_round = true;
                continue;
            }
            if lower.starts_with("state ") {
                let toks = lex(&line, lineno)?;
                if let Some(v) = toks.get(1).and_then(token_str) { initial_state = v; }
                continue;
            }
            if lower.starts_with("mulligan") {
                // Single-card conditional/unconditional rule:
                //   mulligan keep "Card" [if <cond>]
                let (head, cond_part) = match split_top_keyword(&line, &[" if "]) {
                    Some((h, c)) => (h.trim().to_string(), Some(c.trim().to_string())),
                    None => (line.clone(), None),
                };
                let toks = lex(&head, lineno)?;
                // mulligan keep all | mulligan keep [ "A", "B" ] | mulligan keep "A" [if cond]
                let mut i = 1;
                if matches!(toks.get(i), Some(Tok::Ident(k)) if k.eq_ignore_ascii_case("keep")) { i += 1; }
                if matches!(toks.get(i), Some(Tok::Ident(k)) if k.eq_ignore_ascii_case("all")) { mulligan_keep = None; continue; }
                let has_bracket = toks.iter().any(|t| matches!(t, Tok::Sym(s) if s == "[" || s == "]"));
                let str_count = toks.iter().filter(|t| matches!(t, Tok::Str(_))).count();
                if !has_bracket && str_count == 1 {
                    let q = match toks.get(i) {
                        Some(Tok::Str(s)) => s.clone(),
                        other => return Err(format!("line {lineno}: mulligan keep singolo richiede una carta tra virgolette (trovato {other:?})")),
                    };
                    let card = resolve_card(data, &q).map_err(|e| format!("line {lineno}: mulligan {q}: {e}"))?;
                    let cond = if let Some(cs) = cond_part {
                        let ctoks = lex(&cs, lineno)?;
                        let mut pos = 0usize;
                        let c = parse_or(&ctoks, &mut pos, data, &mut flag_names, lineno)?;
                        if pos < ctoks.len() { return Err(format!("line {lineno}: token avanzato nella condizione mulligan: {:?}", ctoks[pos])); }
                        c
                    } else { Cond::True };
                    mulligan_keep_rules.push((card.id.clone(), cond));
                    continue;
                }
                if cond_part.is_some() {
                    return Err(format!("line {lineno}: condizione mulligan supportata solo con singola carta"));
                }
                let mut queries = vec![];
                while i < toks.len() {
                    match &toks[i] {
                        Tok::Str(s) => queries.push(s.clone()),
                        Tok::Sym(s) if s == "," || s == "[" || s == "]" => {}
                        Tok::Ident(s) if s.eq_ignore_ascii_case("keep") || s.eq_ignore_ascii_case("or") => {}
                        other => return Err(format!("line {lineno}: token inatteso in mulligan: {other:?}")),
                    }
                    i += 1;
                }
                mulligan_keep = Some(queries);
                continue;
            }
            if lower.starts_with("start ") {
                let toks = lex(&line, lineno)?;
                // start active "Linnea" | start active 0
                let mut i = 1;
                if matches!(toks.get(i), Some(Tok::Ident(k)) if k.eq_ignore_ascii_case("active")) { i += 1; }
                match toks.get(i) {
                    Some(Tok::Str(s)) => start_active = TargetSel::Name(s.clone()),
                    Some(Tok::Num(n)) => start_active = TargetSel::Index(*n as usize),
                    Some(Tok::Ident(s)) => start_active = TargetSel::Name(s.clone()),
                    _ => return Err(format!("line {lineno}: start active non valido")),
                }
                continue;
            }
            if lower.starts_with("stage ") {
                let toks = lex(&line, lineno)?;
                let sname = match toks.get(1) {
                    Some(Tok::Ident(s)) => s.clone(),
                    Some(Tok::Str(s)) => s.clone(),
                    _ => return Err(format!("line {lineno}: nome stage mancante")),
                };
                if !line.ends_with('{') && !toks.iter().any(|t| matches!(t, Tok::Sym(s) if s == "{")) {
                    // allow "stage foo" followed by "{"? we require brace on same line
                }
                cur_stage = Some(StageAst { name: sname, rules: vec![] });
                continue;
            }
            return Err(format!("line {lineno}: istruzione top-level sconosciuta: {line}"));
        }
        // rule line inside stage
        let (action_part, cond_part, goto_name) = split_rule(&line, lineno)?;
        let atoks = lex(action_part.trim(), lineno)?;
        let action = parse_action(&atoks, data, &mut flag_names, lineno)?;
        let cond = if let Some(c) = cond_part {
            let ctoks = lex(c.trim(), lineno)?;
            let mut pos = 0usize;
            let cond = parse_or(&ctoks, &mut pos, data, &mut flag_names, lineno)?;
            if pos < ctoks.len() { return Err(format!("line {lineno}: token avanzato nella condizione: {:?}", ctoks[pos])); }
            cond
        } else { Cond::True };
        cur_stage.as_mut().unwrap().rules.push(RuleAst { cond, action, goto_name, line: lineno });
    }
    if let Some(st) = cur_stage.take() { stages_ast.push(st); }
    if stages_ast.is_empty() { return Err("policy senza stage".into()); }

    // Resolve stage gotos
    let stage_names: Vec<String> = stages_ast.iter().map(|s| s.name.clone()).collect();
    let stage_index = |n: &str| stage_names.iter().position(|sn| sn.eq_ignore_ascii_case(n));
    // Resolve mulligan card IDs
    let mulligan_keep_ids = match mulligan_keep {
        None => None,
        Some(qs) => Some(qs.iter().map(|q| resolve_card(data, q).map(|c| c.id.clone()).map_err(|e| format!("mulligan {q}: {e}"))).collect::<Result<Vec<_>, _>>()?),
    };
    // Resolve goto and action Goto placeholders
    let mut stages = vec![];
    for s in stages_ast {
        let mut rules = vec![];
        for mut r in s.rules {
            let mut goto_idx = if let Some(gn) = &r.goto_name {
                Some(stage_index(gn).ok_or_else(|| format!("line {}: stage sconosciuto '{}'", r.line, gn))?)
            } else { None };
            if let PolicyAction::Goto(_) = r.action {
                // placeholder resolved later below
            }
            if let PolicyAction::Goto(target) = &mut r.action {
                let name = STAGE_NAMES.with(|m| m.borrow().get(*target as usize).cloned()).unwrap_or_default();
                let gi = stage_index(&name).ok_or_else(|| format!("line {}: stage sconosciuto '{}'", r.line, name))?;
                *target = gi;
                goto_idx = Some(gi);
            }
            rules.push(Rule { cond: r.cond, action: r.action, goto: goto_idx, line: r.line });
        }
        stages.push(Stage { name: s.name, rules });
    }
    Ok(PolicyProgram {
        name, deck_query, max_rounds, max_actions_per_turn: max_actions, reset_flags_each_round,
        initial_state, mulligan_keep_ids, mulligan_keep_rules, start_active, flag_names, stages, start_stage: 0,
    })
}

// Goto stage-name resolution helper (stage names aren't known while parsing action; store resolved in compile by name lookup on action token instead).
use std::cell::RefCell;
thread_local! {
    static STAGE_NAMES: RefCell<Vec<String>> = RefCell::new(vec![]);
}

fn resolve_card<'a>(data: &'a Data, query: &str) -> Result<&'a crate::model::CardDef, String> {
    let q = query.trim();
    if let Some(c) = data.card_by_name(q) { return Ok(c); }
    let ql = q.to_lowercase();
    let mut matches: Vec<&crate::model::CardDef> = data.cards.values().filter(|c| c.is_action() && c.name.to_lowercase().contains(&ql)).collect();
    if matches.is_empty() {
        return Err(format!("carta non trovata: '{q}'"));
    }
    matches.sort_by_key(|c| c.name.len());
    Ok(matches[0])
}

fn strip_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let (mut in_s, mut in_d) = (false, false);
    let mut i = 0;
    while i < bytes.len() {
        let ch = bytes[i] as char;
        let prev_esc = i > 0 && bytes[i - 1] == b'\\';
        if ch == '\'' && !in_d && !prev_esc { in_s = !in_s; }
        else if ch == '"' && !in_s && !prev_esc { in_d = !in_d; }
        else if ch == '#' && !in_s && !in_d { return &line[..i]; }
        else if ch == '/' && !in_s && !in_d && i + 1 < bytes.len() && bytes[i + 1] == b'/' { return &line[..i]; }
        i += 1;
    }
    line
}

/// Split a rule line into action part, optional condition part, optional goto stage.
fn split_rule(line: &str, lineno: usize) -> Result<(String, Option<String>, Option<String>), String> {
    // find top-level " -> " or " then "
    let (head, goto_name) = if let Some((a, b)) = split_top_keyword(line, &["->", " then "]) {
        let b = b.trim();
        let b = b.strip_prefix("goto ").or_else(|| b.strip_prefix("goto\t")).unwrap_or(b).trim().trim_matches('{').trim().to_string();
        (a.trim().to_string(), if b.is_empty() { None } else { Some(b) })
    } else { (line.to_string(), None) };
    let (action_part, cond_part) = if let Some((a, b)) = split_top_keyword(&head, &[" if ", "\tif "]) {
        (a.trim().to_string(), Some(b.trim().to_string()))
    } else { (head, None) };
    if action_part.is_empty() { return Err(format!("line {lineno}: azione vuota")); }
    Ok((action_part, cond_part, goto_name))
}

/// Split on first keyword outside strings/parens; returns slices.
fn split_top_keyword<'a>(line: &'a str, kws: &[&str]) -> Option<(&'a str, &'a str)> {
    let bytes = line.as_bytes();
    let (mut in_s, mut in_d) = (false, false);
    let mut depth = 0i32;
    let mut i = 0;
    while i < bytes.len() {
        let ch = bytes[i] as char;
        let prev_esc = i > 0 && bytes[i - 1] == b'\\';
        if ch == '\'' && !in_d && !prev_esc { in_s = !in_s; i += 1; continue; }
        if ch == '"' && !in_s && !prev_esc { in_d = !in_d; i += 1; continue; }
        if !in_s && !in_d {
            if ch == '(' || ch == '[' { depth += 1; }
            else if ch == ')' || ch == ']' { depth -= 1; }
            else if depth == 0 {
                for kw in kws {
                    if line[i..].to_lowercase().starts_with(kw) {
                        // for "if" keyword require word boundaries handled by included spaces
                        let end = i + kw.len();
                        return Some((&line[..i], &line[end..]));
                    }
                }
            }
        }
        i += 1;
    }
    None
}

fn lex(s: &str, lineno: usize) -> Result<Vec<Tok>, String> {
    let chars: Vec<char> = s.chars().collect();
    let mut out = vec![];
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if ch.is_whitespace() { i += 1; continue; }
        if ch == '"' || ch == '\'' {
            let quote = ch; i += 1;
            let mut val = String::new();
            while i < chars.len() && chars[i] != quote {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    i += 1;
                    match chars[i] { 'n' => val.push('\n'), 't' => val.push('\t'), c => val.push(c) }
                } else { val.push(chars[i]); }
                i += 1;
            }
            if i >= chars.len() { return Err(format!("line {lineno}: stringa non chiusa")); }
            i += 1;
            out.push(Tok::Str(val));
            continue;
        }
        if ch.is_ascii_digit() || (ch == '-' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit()) {
            let mut num = String::new();
            if ch == '-' { num.push('-'); i += 1; }
            while i < chars.len() && chars[i].is_ascii_digit() { num.push(chars[i]); i += 1; }
            out.push(Tok::Num(num.parse().map_err(|_| format!("line {lineno}: numero non valido"))?));
            continue;
        }
        if ch.is_alphabetic() || ch == '_' {
            let mut id = String::new();
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_' || chars[i] == '.') { id.push(chars[i]); i += 1; }
            out.push(Tok::Ident(id));
            continue;
        }
        // multi-char symbols
        let two: String = chars[i..(i + 2).min(chars.len())].iter().collect();
        if ["->", ">=", "<=", "==", "!=", "&&", "||"].contains(&two.as_str()) {
            out.push(Tok::Sym(two)); i += 2; continue;
        }
        if "{}[](),:;!><+-=*/".contains(ch) {
            out.push(Tok::Sym(ch.to_string())); i += 1; continue;
        }
        return Err(format!("line {lineno}: carattere non riconosciuto '{ch}'"));
    }
    Ok(out)
}

fn intern_flag(flags: &mut Vec<String>, name: &str) -> usize {
    if let Some(i) = flags.iter().position(|f| f.eq_ignore_ascii_case(name)) { return i; }
    flags.push(name.to_string());
    flags.len() - 1
}

fn token_str(t: &Tok) -> Option<String> {
    match t { Tok::Str(s) => Some(s.clone()), Tok::Ident(s) => Some(s.clone()), Tok::Num(n) => Some(n.to_string()), _ => None }
}

fn parse_target(toks: &[Tok], pos: usize, lineno: usize) -> Result<(TargetSel, usize), String> {
    match toks.get(pos) {
        Some(Tok::Ident(s)) if s.eq_ignore_ascii_case("active") => Ok((TargetSel::Active, pos + 1)),
        Some(Tok::Ident(s)) if s.eq_ignore_ascii_case("best") || s.eq_ignore_ascii_case("valid") => Ok((TargetSel::Best, pos + 1)),
        Some(Tok::Ident(s)) if s.eq_ignore_ascii_case("index") => {
            if let Some(Tok::Num(n)) = toks.get(pos + 1) { Ok((TargetSel::Index(*n as usize), pos + 2)) }
            else { Err(format!("line {lineno}: indice mancante dopo 'index'")) }
        }
        Some(Tok::Str(s)) => Ok((TargetSel::Name(s.clone()), pos + 1)),
        Some(Tok::Ident(s)) => Ok((TargetSel::Name(s.clone()), pos + 1)),
        Some(Tok::Num(n)) => Ok((TargetSel::Index(*n as usize), pos + 1)),
        _ => Err(format!("line {lineno}: target mancante")),
    }
}

fn parse_action(toks: &[Tok], data: &Data, flags: &mut Vec<String>, lineno: usize) -> Result<PolicyAction, String> {
    let Some(Tok::Ident(kw)) = toks.get(0) else { return Err(format!("line {lineno}: azione mancante")); };
    let kwl = kw.to_lowercase();
    match kwl.as_str() {
        "try" | "else" => parse_action(&toks[1..], data, flags, lineno),
        "play" | "equip" => {
            let Some(Tok::Str(query)) = toks.get(1) else { return Err(format!("line {lineno}: play richiede il nome carta tra virgolette")); };
            let card = resolve_card(data, query).map_err(|e| format!("line {lineno}: {e}"))?;
            let mut target = if kwl == "equip" { TargetSel::Best } else { TargetSel::Best };
            let mut i = 2;
            while i < toks.len() {
                match &toks[i] {
                    Tok::Ident(x) if x.eq_ignore_ascii_case("on") || x.eq_ignore_ascii_case("target") => {
                        let (t, ni) = parse_target(toks, i + 1, lineno)?; target = t; i = ni;
                    }
                    Tok::Ident(x) if x.eq_ignore_ascii_case("equip") => { i += 1; }
                    _ => return Err(format!("line {lineno}: token inatteso dopo play: {:?}", toks[i])),
                }
            }
            Ok(PolicyAction::Play { card_id: card.id.clone(), card_query: query.clone(), target })
        }
        "playcardtune" | "play_card_tune" | "playcard_tune" => {
            let Some(Tok::Str(query)) = toks.get(1) else { return Err(format!("line {lineno}: playCardTune richiede il nome carta tra virgolette")); };
            let card = resolve_card(data, query).map_err(|e| format!("line {lineno}: {e}"))?;
            let mut target = TargetSel::Best;
            let mut avoid: Vec<String> = Vec::new();
            let mut i = 2;
            while i < toks.len() {
                match &toks[i] {
                    Tok::Ident(x) if x.eq_ignore_ascii_case("on") || x.eq_ignore_ascii_case("target") => {
                        let (t, ni) = parse_target(toks, i + 1, lineno)?; target = t; i = ni;
                    }
                    Tok::Ident(x) if x.eq_ignore_ascii_case("avoid") || x.eq_ignore_ascii_case("blacklist") => {
                        i += 1;
                        while i < toks.len() {
                            match &toks[i] {
                                Tok::Sym(sm) if sm == "," => { i += 1; }
                                Tok::Str(q) => {
                                    let c = resolve_card(data, q).map_err(|e| format!("line {lineno}: {e}"))?;
                                    avoid.push(c.id.clone()); i += 1;
                                }
                                Tok::Ident(x2) if x2.eq_ignore_ascii_case("on") || x2.eq_ignore_ascii_case("target") => break,
                                _ => return Err(format!("line {lineno}: token inatteso in blacklist playCardTune: {:?}", toks[i])),
                            }
                        }
                    }
                    _ => return Err(format!("line {lineno}: token inatteso dopo playCardTune: {:?}", toks[i])),
                }
            }
            Ok(PolicyAction::PlayCardTune { card_id: card.id.clone(), card_query: query.clone(), target, avoid })
        }
        "skill" => {
            match toks.get(1) {
                Some(Tok::Str(q)) => Ok(PolicyAction::Skill { query: q.clone(), index: None }),
                Some(Tok::Num(n)) => Ok(PolicyAction::Skill { query: String::new(), index: Some(*n as usize) }),
                Some(Tok::Ident(q)) => Ok(PolicyAction::Skill { query: q.clone(), index: None }),
                _ => Err(format!("line {lineno}: skill richiede nome o indice")),
            }
        }
        "switch" => {
            let (t, _) = parse_target(toks, 1, lineno)?;
            Ok(PolicyAction::Switch { target: t })
        }
        "tune" => {
            let mut card_q: Option<String> = None;
            let mut die = DieSel::Worst;
            let mut i = 1;
            while i < toks.len() {
                match &toks[i] {
                    Tok::Ident(x) if ["with", "die", "using", "on"].contains(&x.to_lowercase().as_str()) => { i += 1; }
                    Tok::Ident(x) if x.eq_ignore_ascii_case("worst") || x.eq_ignore_ascii_case("auto") => { die = DieSel::Worst; i += 1; }
                    Tok::Ident(x) if x.eq_ignore_ascii_case("any") => { die = DieSel::Any; i += 1; }
                    Tok::Ident(x) if crate::model::ELEMENTS.iter().any(|e| e.eq_ignore_ascii_case(x)) => { die = DieSel::Element(capitalize(x)); i += 1; }
                    Tok::Str(s) => {
                        if card_q.is_none() && !crate::model::ELEMENTS.iter().any(|e| e.eq_ignore_ascii_case(s)) {
                            if s.eq_ignore_ascii_case("worst") || s.eq_ignore_ascii_case("any") { die = if s.eq_ignore_ascii_case("any") { DieSel::Any } else { DieSel::Worst }; }
                            else if crate::model::ELEMENTS.iter().any(|e| e.eq_ignore_ascii_case(s)) { die = DieSel::Element(capitalize(s)); }
                            else { card_q = Some(s.clone()); }
                        } else if crate::model::ELEMENTS.iter().any(|e| e.eq_ignore_ascii_case(s)) {
                            die = DieSel::Element(capitalize(s));
                        } else if card_q.is_none() { card_q = Some(s.clone()); }
                        i += 1;
                    }
                    Tok::Num(n) => { die = DieSel::Index(*n as usize); i += 1; }
                    _ => return Err(format!("line {lineno}: token inatteso in tune: {:?}", toks[i])),
                }
            }
            Ok(PolicyAction::Tune { card: card_q, die })
        }
        "tryplaysafe" | "try_play_safe" | "tryplay" | "try_play" | "tryplaysafecard" => {
            let safe = kwl.contains("safe");
            let Some(Tok::Str(query)) = toks.get(1) else { return Err(format!("line {lineno}: tryPlay/TryPlaySafe richiede il nome carta tra virgolette")); };
            let card = resolve_card(data, query).map_err(|e| format!("line {lineno}: {e}"))?;
            Ok(PolicyAction::TryPlay { card_id: card.id.clone(), card_query: query.clone(), safe })
        }
        "end" | "end_round" | "endturn" => Ok(PolicyAction::EndRound),
        "goto" => {
            if let Some(t) = toks.get(1) { STAGE_NAMES.with(|m| m.borrow_mut().push(token_str(t).unwrap_or_default())); }
            let idx = STAGE_NAMES.with(|m| m.borrow().len().saturating_sub(1));
            Ok(PolicyAction::Goto(idx))
        }
        "state" | "stato" => {
            // stato = "valore"
            if matches!(toks.get(1), Some(Tok::Sym(s)) if s == "=" || s == "==") {
                let v = toks.get(2).and_then(token_str).ok_or_else(|| format!("line {lineno}: valore stato mancante"))?;
                return Ok(PolicyAction::SetState(v));
            }
            Err(format!("line {lineno}: sintassi stato: usa `state = \"valore\"` oppure `set stato \"valore\"`"))
        }
        "set" | "clear" => {
            if kwl == "set" && matches!(toks.get(1), Some(Tok::Ident(x)) if x.eq_ignore_ascii_case("stato") || x.eq_ignore_ascii_case("state")) {
                let v = toks.get(2).and_then(token_str).ok_or_else(|| format!("line {lineno}: valore stato mancante"))?;
                return Ok(PolicyAction::SetState(v));
            }
            // set flag name | clear flag name
            let val = kwl == "set";
            let name = if let Some(Tok::Ident(x)) = toks.get(1) {
                if x.eq_ignore_ascii_case("flag") { toks.get(2).and_then(token_str) } else { token_str(&toks[1]) }
            } else { toks.get(2).and_then(token_str) };
            let name = name.ok_or_else(|| format!("line {lineno}: nome flag mancante"))?;
            let idx = intern_flag(flags, &name);
            Ok(PolicyAction::SetFlag(idx, val))
        }
        "stop" => Ok(PolicyAction::Stop),
        _ => Err(format!("line {lineno}: azione sconosciuta '{kw}'")),
    }
}

// ---------- conditions ----------
fn parse_or(toks: &[Tok], pos: &mut usize, data: &Data, flags: &mut Vec<String>, lineno: usize) -> Result<Cond, String> {
    let mut left = parse_and(toks, pos, data, flags, lineno)?;
    loop {
        let is_or = match toks.get(*pos) {
            Some(Tok::Ident(s)) if s.eq_ignore_ascii_case("or") => true,
            Some(Tok::Sym(s)) if s == "||" => true,
            _ => false,
        };
        if !is_or { break; }
        *pos += 1;
        let right = parse_and(toks, pos, data, flags, lineno)?;
        left = Cond::Or(Box::new(left), Box::new(right));
    }
    Ok(left)
}
fn parse_and(toks: &[Tok], pos: &mut usize, data: &Data, flags: &mut Vec<String>, lineno: usize) -> Result<Cond, String> {
    let mut left = parse_not(toks, pos, data, flags, lineno)?;
    loop {
        let is_and = match toks.get(*pos) {
            Some(Tok::Ident(s)) if s.eq_ignore_ascii_case("and") => true,
            Some(Tok::Sym(s)) if s == "&&" => true,
            _ => false,
        };
        if !is_and { break; }
        *pos += 1;
        let right = parse_not(toks, pos, data, flags, lineno)?;
        left = Cond::And(Box::new(left), Box::new(right));
    }
    Ok(left)
}
fn parse_not(toks: &[Tok], pos: &mut usize, data: &Data, flags: &mut Vec<String>, lineno: usize) -> Result<Cond, String> {
    let is_not = match toks.get(*pos) {
        Some(Tok::Ident(s)) if s.eq_ignore_ascii_case("not") => true,
        Some(Tok::Sym(s)) if s == "!" => true,
        _ => false,
    };
    if is_not { *pos += 1; let inner = parse_not(toks, pos, data, flags, lineno)?; return Ok(Cond::Not(Box::new(inner))); }
    parse_primary_cond(toks, pos, data, flags, lineno)
}
fn simple_metric(lower: &str) -> Option<Metric> {
    match lower {
        "round" => Some(Metric::Round),
        "hand_size" => Some(Metric::HandSize),
        "deck_size" => Some(Metric::DeckSize),
        "discard_size" => Some(Metric::DiscardSize),
        "total_dice" => Some(Metric::TotalDice),
        "summon_count" => Some(Metric::SummonCount),
        "enemy_summon_count" => Some(Metric::EnemySummonCount),
        "support_count" => Some(Metric::SupportCount),
        "enemy_support_count" => Some(Metric::EnemySupportCount),
        "active_energy" => Some(Metric::ActiveEnergy),
        "active_hp" => Some(Metric::ActiveHp),
        "enemy_hp" => Some(Metric::EnemyHp),
        "fighting_spirit" => Some(Metric::FightingSpirit),
        "boar_omni" => Some(Metric::BoarOmni),
        "active_dice" => Some(Metric::ActiveDice),
        "ally_total_hp" => Some(Metric::AllyTotalHp),
        "ally_lowest_hp" => Some(Metric::AllyLowestHp),
        "ally_alive" => Some(Metric::AllyAlive),
        "enemy_total_hp" => Some(Metric::EnemyTotalHp),
        "enemy_lowest_hp" => Some(Metric::EnemyLowestHp),
        "enemy_alive" => Some(Metric::EnemyAlive),
        "linnea_talents_found" => Some(Metric::LinneaTalentsFound),
        _ => None,
    }
}

fn parse_expr_atom(toks: &[Tok], pos: &mut usize, lineno: usize) -> Result<Expr, String> {
    match toks.get(*pos).cloned() {
        Some(Tok::Num(n)) => { *pos += 1; Ok(Expr::Const(n)) }
        Some(Tok::Ident(name)) => {
            let lower = name.to_lowercase();
            if let Some(m) = simple_metric(&lower) {
                *pos += 1; Ok(Expr::Metric(m))
            } else {
                Err(format!("line {lineno}: metrica non valida nell'espressione '{name}'"))
            }
        }
        Some(Tok::Sym(sym)) if sym == "(" => {
            *pos += 1;
            let e = parse_expr(toks, pos, lineno)?;
            if !matches!(toks.get(*pos), Some(Tok::Sym(x)) if x == ")") {
                return Err(format!("line {lineno}: manca ')' nell'espressione"));
            }
            *pos += 1;
            Ok(e)
        }
        other => Err(format!("line {lineno}: espressione numerica non valida: {other:?}")),
    }
}

fn parse_expr(toks: &[Tok], pos: &mut usize, lineno: usize) -> Result<Expr, String> {
    let mut left = parse_expr_atom(toks, pos, lineno)?;
    loop {
        match toks.get(*pos) {
            Some(Tok::Sym(s)) if s == "+" => {
                *pos += 1;
                let right = parse_expr_atom(toks, pos, lineno)?;
                left = Expr::Add(Box::new(left), Box::new(right));
            }
            Some(Tok::Sym(s)) if s == "-" => {
                *pos += 1;
                let right = parse_expr_atom(toks, pos, lineno)?;
                left = Expr::Sub(Box::new(left), Box::new(right));
            }
            _ => break,
        }
    }
    Ok(left)
}

fn parse_primary_cond(toks: &[Tok], pos: &mut usize, data: &Data, flags: &mut Vec<String>, lineno: usize) -> Result<Cond, String> {
    let Some(t) = toks.get(*pos).cloned() else { return Err(format!("line {lineno}: condizione incompleta")); };
    if let Tok::Sym(s) = &t {
        if s == "(" {
            *pos += 1;
            let c = parse_or(toks, pos, data, flags, lineno)?;
            if !matches!(toks.get(*pos), Some(Tok::Sym(x)) if x == ")") { return Err(format!("line {lineno}: manca ')'")); }
            *pos += 1;
            return Ok(c);
        }
    }
    let Tok::Ident(name) = t else { return Err(format!("line {lineno}: condizione non valida: {t:?}")); };
    let lower = name.to_lowercase();
    if lower == "true" { *pos += 1; return Ok(Cond::True); }
    if lower == "false" { *pos += 1; return Ok(Cond::False); }
    if lower == "stato" || lower == "state" {
        *pos += 1;
        let eq = match toks.get(*pos) {
            Some(Tok::Sym(op)) if op == "==" || op == "=" => true,
            Some(Tok::Sym(op)) if op == "!=" => false,
            other => return Err(format!("line {lineno}: operatore stato non valido: {other:?}")),
        };
        *pos += 1;
        let val = toks.get(*pos).and_then(token_str).ok_or_else(|| format!("line {lineno}: valore stato mancante"))?;
        *pos += 1;
        let c = Cond::StateEq(val);
        return Ok(if eq { c } else { Cond::Not(Box::new(c)) });
    }
    // function call arguments
    let mut args_toks: Vec<Tok> = vec![];
    let mut consumed_paren = false;
    if matches!(toks.get(*pos + 1), Some(Tok::Sym(s)) if s == "(") {
        consumed_paren = true;
        let mut j = *pos + 2;
        let mut depth = 1;
        let start = j;
        while j < toks.len() {
            match &toks[j] {
                Tok::Sym(s) if s == "(" => depth += 1,
                Tok::Sym(s) if s == ")" => { depth -= 1; if depth == 0 { break; } }
                _ => {}
            }
            j += 1;
        }
        if depth != 0 || j >= toks.len() { return Err(format!("line {lineno}: parentesi non chiuse")); }
        args_toks = toks[start..j].to_vec();
        *pos = j + 1;
    } else {
        // allow bare args for some predicates: `has_summon "Silver"`, `flag x`, `can_skill "Capture"`
        if ["flag", "has_summon", "enemy_has_summon", "has_support", "can_skill", "active_is", "enemy_aura_is", "enemy_aura"].contains(&lower.as_str()) {
            match toks.get(*pos + 1) {
                Some(Tok::Ident(s)) if !["and", "or"].contains(&s.to_lowercase().as_str()) => { args_toks.push(toks[*pos + 1].clone()); *pos += 2; }
                Some(Tok::Str(_)) => { args_toks.push(toks[*pos + 1].clone()); *pos += 2; }
                _ => { *pos += 1; }
            }
        } else { *pos += 1; }
    }
    let args: Vec<Tok> = args_toks.into_iter().filter(|t| !matches!(t, Tok::Sym(s) if s == ",")).collect();
    let arg_str = |i: usize| -> Option<String> { args.get(i).and_then(token_str) };
    // Comparison? If not a call/boolean predicate, or even if call returns metric (dice) check next token.
    let is_cmp_next = matches!(toks.get(*pos), Some(Tok::Sym(s)) if [">", "<", ">=", "<=", "==", "!="].contains(&s.as_str()));
    if is_cmp_next || matches!(lower.as_str(), "round"|"hand_size"|"deck_size"|"discard_size"|"total_dice"|"summon_count"|"enemy_summon_count"|"support_count"|"enemy_support_count"|"active_energy"|"active_hp"|"enemy_hp"|"fighting_spirit"|"boar_omni"|"active_dice"|"char_hp"|"char_energy"|"ally_total_hp"|"ally_lowest_hp"|"ally_alive"|"enemy_total_hp"|"enemy_lowest_hp"|"enemy_alive"|"summon_usage"|"hand_count"|"linnea_talents_found") {
        let metric = match lower.as_str() {
            "round" => Metric::Round, "hand_size" => Metric::HandSize, "deck_size" => Metric::DeckSize,
            "discard_size" => Metric::DiscardSize, "total_dice" => Metric::TotalDice,
            "summon_count" => Metric::SummonCount, "enemy_summon_count" => Metric::EnemySummonCount,
            "support_count" => Metric::SupportCount, "enemy_support_count" => Metric::EnemySupportCount,
            "active_energy" => Metric::ActiveEnergy, "active_hp" => Metric::ActiveHp, "enemy_hp" => Metric::EnemyHp, "fighting_spirit" => Metric::FightingSpirit, "boar_omni" => Metric::BoarOmni, "active_dice" => Metric::ActiveDice,
            "char_hp" => Metric::CharHp(arg_str(0).unwrap_or_default()),
            "char_energy" => Metric::CharEnergy(arg_str(0).unwrap_or_default()),
            "ally_total_hp" => Metric::AllyTotalHp, "ally_lowest_hp" => Metric::AllyLowestHp, "ally_alive" => Metric::AllyAlive, "enemy_total_hp" => Metric::EnemyTotalHp, "enemy_lowest_hp" => Metric::EnemyLowestHp, "enemy_alive" => Metric::EnemyAlive,
            "summon_usage" => Metric::SummonUsage(arg_str(0).unwrap_or_default()),
            "linnea_talents_found" => Metric::LinneaTalentsFound,
            "hand_count" => {
                let q = arg_str(0).unwrap_or_default();
                let c = resolve_card(data, &q).map_err(|e| format!("line {lineno}: {e}"))?;
                Metric::HandCount(c.id.clone())
            }
            "dice" => Metric::DiceElement(capitalize(&arg_str(0).unwrap_or_else(|| "Omni".into()))),
            _ => return Err(format!("line {lineno}: metrica sconosciuta '{name}'")),
        };
        let Some(Tok::Sym(op)) = toks.get(*pos).cloned() else {
            // bare metric without comparison: truthy (round etc) — mostly error unless dice? treat as >0
            return Ok(Cond::Cmp(metric, CmpOp::Gt, Expr::Const(0)));
        };
        let op = match op.as_str() { "<" => CmpOp::Lt, "<=" => CmpOp::Le, ">" => CmpOp::Gt, ">=" => CmpOp::Ge, "==" => CmpOp::Eq, "!=" => CmpOp::Ne, _ => return Err(format!("line {lineno}: operatore non valido {op}")) };
        *pos += 1;
        let rhs = parse_expr(toks, pos, lineno).map_err(|_| format!("line {lineno}: valore numerico mancante"))?;
        return Ok(Cond::Cmp(metric, op, rhs));
    }
    let _ = consumed_paren;
    let pred = match lower.as_str() {
        "hand_has" => {
            let q = arg_str(0).ok_or_else(|| format!("line {lineno}: hand_has richiede carta"))?;
            let c = resolve_card(data, &q).map_err(|e| format!("line {lineno}: {e}"))?;
            Pred::HandHas(c.id.clone())
        }
        "can_play" => {
            let q = arg_str(0).ok_or_else(|| format!("line {lineno}: can_play richiede carta"))?;
            let c = resolve_card(data, &q).map_err(|e| format!("line {lineno}: {e}"))?;
            Pred::CanPlay(c.id.clone())
        }
        "can_play_keep_switch" => {
            let q = arg_str(0).ok_or_else(|| format!("line {lineno}: can_play_keep_switch richiede carta"))?;
            let c = resolve_card(data, &q).map_err(|e| format!("line {lineno}: {e}"))?;
            Pred::CanPlayKeepSwitch(c.id.clone())
        }
        "can_skill" => Pred::CanSkill(arg_str(0).ok_or_else(|| format!("line {lineno}: can_skill richiede skill"))?),
        "can_skill_keep_switch" => Pred::CanSkillKeepSwitch(arg_str(0).ok_or_else(|| format!("line {lineno}: can_skill_keep_switch richiede skill"))?),
        "can_skill_for" => {
            let ch = arg_str(0).ok_or_else(|| format!("line {lineno}: can_skill_for richiede personaggio"))?;
            let sk = arg_str(1).ok_or_else(|| format!("line {lineno}: can_skill_for richiede skill"))?;
            Pred::CanSkillFor(ch, sk)
        }
        "can_switch_and_cast_tuned" => {
            let ch = arg_str(0).ok_or_else(|| format!("line {lineno}: can_switch_and_cast_tuned richiede personaggio"))?;
            let sk = arg_str(1).ok_or_else(|| format!("line {lineno}: can_switch_and_cast_tuned richiede skill"))?;
            Pred::CanSwitchCastTuned(ch, sk)
        }
        "active_is" => Pred::ActiveIs(arg_str(0).ok_or_else(|| format!("line {lineno}: active_is richiede nome"))?),
        "ma_equipped" => Pred::MaEquipped,
        "ma_discount_available" => Pred::MaDiscountAvailable,
        "has_summon" => Pred::HasSummon(arg_str(0)),
        "enemy_has_summon" => Pred::EnemyHasSummon(arg_str(0)),
        "has_support" => Pred::HasSupport(arg_str(0).unwrap_or_default()),
        "can_tune" => Pred::CanTune,
        "can_tune_useful" => Pred::CanTuneUseful,
        "arcane_used" => Pred::ArcaneUsed,
        "linnea_has_rings" => Pred::LinneaHasRings,
        "linnea_has_artifact" => Pred::LinneaHasArtifact,
        "any_artifact" => Pred::AnyArtifactEquipped,
        "any_weapon_equipped" => Pred::AnyWeaponEquipped,
        "shadow_equipped" => Pred::ShadowEquipped,
        "has_artifact" | "active_artifact" => Pred::HasArtifact(arg_str(0).ok_or_else(|| format!("line {lineno}: has_artifact richiede nome"))?),
        "active_status" => Pred::ActiveStatus(arg_str(0).ok_or_else(|| format!("line {lineno}: active_status richiede nome"))?),
        "hp_ge" => Pred::HpGe(arg_str(0).unwrap_or_default(), arg_str(1).unwrap_or_default()),
        "hp_ge_active" => Pred::HpGeActive(arg_str(0).unwrap_or_default()),
        "hand_has_cr" => Pred::HandHasCr,
        "hand_has_emp" => Pred::HandHasEmp,
        "hand_has_costly" => Pred::HandHasCostly,
        "lyney_has_gladiator" => Pred::LyneyHasGladiator,
        "dice_same_offcolor" => Pred::DiceSameOffColor,
        "can_switch" => Pred::CanSwitch,
        "free_switch" => Pred::FreeSwitch,
        "lyresong_discount" => Pred::LyresongDiscount,
        "enemy_aura_is" | "enemy_aura" => Pred::EnemyAura(arg_str(0).unwrap_or_default()),
        "fell_summon_lethal" => Pred::FellSummonLethal,
        "fell_damage_ge_4" => Pred::FellDamageGe4,
        "fell_friendly_lethal" => Pred::FellFriendlyLethal,
        "fierce_summon_lethal" => Pred::FierceSummonLethal,
        "fierce_friendly_lethal" => Pred::FierceFriendlyLethal,
        "normal_attack_lethal" => Pred::NormalAttackLethal,
        "flag" => {
            let n = arg_str(0).ok_or_else(|| format!("line {lineno}: flag richiede nome"))?;
            Pred::Flag(intern_flag(flags, &n))
        }
        _ => return Err(format!("line {lineno}: funzione/predicato sconosciuto '{name}'")),
    };
    Ok(Cond::Pred(pred))
}
