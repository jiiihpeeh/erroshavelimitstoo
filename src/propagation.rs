//! Symbolic error propagation built on `symplex`.
//!
//! The old app shelled out to SymPy for this.  Everything here is native:
//! parse the input, differentiate it, assemble the quadrature sum
//! `sqrt(sum((df/dx_i * dx_i)^2))`, simplify it, and keep both the
//! expression (for numeric evaluation) and its LaTeX/Typst renderings.

use std::collections::HashMap;

use symplex::base::assumptions::Assumption;
use symplex::prelude::*;

/// The syntax used for the equation input.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum InputSyntax {
    /// The original app's plain notation: `rho=m_i/V_gamma`, `x**2`, `log(6)`.
    #[default]
    Plain,
    /// LaTeX math, with or without `$...$`, `\[...\]` or an equation environment.
    Latex,
    /// Typst math, with or without surrounding `$...$`.
    Typst,
}

impl InputSyntax {
    /// Every input syntax, in the order shown by the syntax switch.
    pub const ALL: [Self; 3] = [Self::Plain, Self::Latex, Self::Typst];

    pub fn label(self) -> &'static str {
        match self {
            Self::Plain => "Plain",
            Self::Latex => "LaTeX",
            Self::Typst => "Typst",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Plain => "x**2, sqrt(x), log(x), pi",
            Self::Latex => r"\frac{a}{b}, \sqrt{x}, x^2, \rho",
            Self::Typst => "frac(a,b), root(n,x), arcsin(x), x^2",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Plain => 0,
            Self::Latex => 1,
            Self::Typst => 2,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SymbolDef {
    /// Name as typed by the user, e.g. `V_gamma`.
    pub name: String,
    /// Name used in the expression arena, e.g. `zzv1`.
    pub internal: String,
    /// Name used for the uncertainty, e.g. `zzd1`.
    pub error_internal: String,
    /// Pretty LaTeX for the variable, e.g. `V_{\gamma}`.
    pub latex: String,
    /// Pretty LaTeX for the uncertainty, e.g. `\delta V_{\gamma}`.
    pub error_latex: String,
}

#[derive(Clone, Debug)]
pub struct ParsedEquation {
    pub input: String,
    pub syntax: InputSyntax,
    pub prefix_latex: Option<String>,
    pub equation_latex: String,
    pub equation_simplified_latex: Option<String>,
    pub symbols: Vec<SymbolDef>,
    pub diff_parts_latex: Vec<String>,
    pub error_basic_latex: String,
    pub error_simplified_latex: String,
    pub error_construction_latex: String,
    /// Numeric value of the right-hand side.
    pub value_expr: Ex,
    /// Numeric value of the propagated uncertainty.
    pub error_expr: Ex,
}

#[derive(Clone, Copy, Debug)]
pub struct CalcResult {
    pub value: f64,
    pub error: f64,
}

impl ParsedEquation {
    pub fn error_prefix_latex(&self) -> String {
        self.prefix_latex
            .as_ref()
            .map(|p| format!("\\delta {p} = "))
            .unwrap_or_default()
    }

    pub fn result_latex(&self, result: CalcResult) -> String {
        let lhs = self
            .prefix_latex
            .as_ref()
            .cloned()
            .unwrap_or_else(|| self.equation_latex.clone());
        format!(
            "{lhs} \\pm \\delta {lhs} = {} \\pm {}",
            number_latex(result.value),
            number_latex(result.error)
        )
    }

    pub fn calculate(&self, values: &HashMap<String, (f64, f64)>) -> Result<CalcResult, String> {
        let ctx = self.value_expr.context();
        let mut substitutions: Vec<(Ex, f64)> = Vec::with_capacity(self.symbols.len() * 2);
        for symbol in &self.symbols {
            let (value, error) = values
                .get(&symbol.name)
                .copied()
                .ok_or_else(|| format!("missing value for {}", symbol.name))?;
            substitutions.push((ctx.symbol(&symbol.internal), value));
            substitutions.push((ctx.symbol(&symbol.error_internal), error));
        }
        let refs: Vec<(&Ex, f64)> = substitutions.iter().map(|(e, v)| (e, *v)).collect();

        let value = self.value_expr.eval_f64_with(&refs).map_err(|e| {
            let text = e.to_string();
            if text.contains("NaN") {
                "the equation is undefined for these values (check for division by zero)"
                    .to_string()
            } else {
                format!("could not evaluate the equation: {text}")
            }
        })?;
        let error = self.error_expr.eval_f64_with(&refs).map_err(|e| {
            let text = e.to_string();
            if text.contains("NaN") {
                "the uncertainty is undefined for these values (check for division by zero)"
                    .to_string()
            } else {
                format!("could not evaluate the uncertainty: {text}")
            }
        })?;

        if !value.is_finite() {
            return Err(
                "the equation is undefined for these values (check for division by zero)"
                    .to_string(),
            );
        }
        if !error.is_finite() {
            return Err(
                "the uncertainty is undefined for these values (check for division by zero)"
                    .to_string(),
            );
        }
        Ok(CalcResult { value, error })
    }
}

struct SymbolBuilder<'a> {
    ctx: &'a Context,
    defs: Vec<SymbolDef>,
    by_name: HashMap<String, usize>,
}

impl<'a> SymbolBuilder<'a> {
    fn new(ctx: &'a Context) -> Self {
        Self {
            ctx,
            defs: Vec::new(),
            by_name: HashMap::new(),
        }
    }

    fn intern(&mut self, name: &str) -> Result<usize, String> {
        if let Some(&index) = self.by_name.get(name) {
            return Ok(index);
        }
        let index = self.defs.len();
        let internal = format!("zzv{index}");
        let error_internal = format!("zzd{index}");
        let assumptions = [Assumption::Positive, Assumption::Real];
        self.ctx
            .symbol_with(&internal, &assumptions)
            .map_err(|e| format!("could not declare {name}: {e}"))?;
        self.ctx
            .symbol_with(&error_internal, &assumptions)
            .map_err(|e| format!("could not declare the uncertainty of {name}: {e}"))?;
        self.defs.push(SymbolDef {
            name: name.to_string(),
            internal,
            error_internal,
            latex: symbol_latex(name),
            error_latex: format!("\\delta {}", symbol_latex(name)),
        });
        self.by_name.insert(name.to_string(), index);
        Ok(index)
    }
}

/// Parse an equation and compute its propagated uncertainty.
pub fn parse(input: &str, syntax: InputSyntax) -> Result<ParsedEquation, String> {
    let raw = input.trim();
    if raw.is_empty() {
        return Err("enter an equation first".to_string());
    }

    // Recognize pasted LaTeX and Typst even when the switch is on another
    // syntax, so paste-and-go works.
    let looks_latex = has_latex_command(raw);
    let looks_typst =
        !looks_latex && (raw.starts_with('$') || raw.contains("frac(") || raw.contains("sqrt["));
    let syntax = if looks_latex {
        InputSyntax::Latex
    } else if looks_typst {
        InputSyntax::Typst
    } else {
        syntax
    };

    let (prefix_source, rhs_source) = split_equation(raw, syntax)?;
    let ctx = Context::new();
    let mut builder = SymbolBuilder::new(&ctx);

    let prefix = match prefix_source {
        Some(source) => Some(
            ctx.parse(&preprocess(&source, syntax, &mut builder)?)
                .map_err(|e| format!("could not parse the left-hand side: {e}"))?,
        ),
        None => None,
    };
    let value_expr = ctx
        .parse(&preprocess(&rhs_source, syntax, &mut builder)?)
        .map_err(|e| format!("could not parse the equation: {e}"))?;

    // Keep only variables that actually occur on the right-hand side.  The
    // prefix is a label for the result, not part of the differentiated
    // expression, but it still needs its symbol substitutions for LaTeX.
    let all_defs = builder.defs.clone();
    let free: Vec<String> = value_expr
        .free_symbols()
        .iter()
        .map(|s| s.to_string())
        .collect();
    builder
        .defs
        .retain(|d| free.iter().any(|f| f == &d.internal));
    builder.defs.sort_by(|a, b| a.name.cmp(&b.name));

    let value_latex = rewrite_latex(value_expr.to_latex(), &all_defs);
    let prefix_latex = prefix
        .as_ref()
        .map(|p| rewrite_latex(p.to_latex(), &all_defs));

    let simplified = value_expr.simplify();
    let simplified_latex = rewrite_latex(simplified.to_latex(), &all_defs);
    let equation_latex = match &prefix_latex {
        Some(prefix) => format!("{prefix} = {value_latex}"),
        None => value_latex.clone(),
    };
    let equation_simplified_latex = (simplified_latex != value_latex).then_some(simplified_latex);

    let mut error_sum = ctx.zero();
    let mut parts = Vec::with_capacity(builder.defs.len());
    let mut construction_terms = Vec::with_capacity(builder.defs.len());
    for symbol in &builder.defs {
        let variable = ctx.symbol(&symbol.internal);
        let uncertainty = ctx.symbol(&symbol.error_internal);
        let derivative = value_expr.diff(&variable);
        let derivative_latex = rewrite_latex(derivative.to_latex(), &all_defs);
        error_sum += (&derivative * &uncertainty).powi(2);
        parts.push(format!("{derivative_latex} \\, {}", symbol.error_latex));
        construction_terms.push(format!(
            "\\left( \\frac{{\\partial {}}}{{\\partial {}}} {} \\right)^2",
            prefix_latex.as_ref().unwrap_or(&value_latex),
            symbol.latex,
            symbol.error_latex
        ));
    }

    let error_expr = error_sum.sqrt();
    let error_basic_latex = rewrite_latex(error_expr.to_latex(), &all_defs);
    let error_simplified_latex = rewrite_latex(error_expr.simplify().to_latex(), &all_defs);
    let error_construction_latex = format!("\\sqrt{{{}}}", construction_terms.join(" + "));

    Ok(ParsedEquation {
        input: input.to_string(),
        syntax,
        prefix_latex,
        equation_latex,
        equation_simplified_latex,
        symbols: builder.defs,
        diff_parts_latex: parts,
        error_basic_latex,
        error_simplified_latex,
        error_construction_latex,
        value_expr,
        error_expr,
    })
}

fn split_equation(input: &str, syntax: InputSyntax) -> Result<(Option<String>, String), String> {
    let input = match syntax {
        InputSyntax::Plain => input.to_string(),
        InputSyntax::Latex => latex_extract_math(input),
        InputSyntax::Typst => typst_extract_math(input),
    };
    match input.split_once('=') {
        Some((left, right)) => {
            let left = left.trim();
            let right = right.trim();
            if right.is_empty() {
                return Err("the equation has nothing on the right-hand side of '='".to_string());
            }
            Ok((
                (!left.is_empty()).then(|| left.to_string()),
                right.to_string(),
            ))
        }
        None => Ok((None, input.trim().to_string())),
    }
}

/// True when the text contains a LaTeX command such as `\frac` or `\rho`.
fn has_latex_command(input: &str) -> bool {
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i + 1 < chars.len() {
        if chars[i] == '\\' {
            let next = chars[i + 1];
            if next.is_ascii_alphabetic() || matches!(next, '[' | '(') {
                return true;
            }
            i += 2;
        } else {
            i += 1;
        }
    }
    false
}

/// Extract the math from `$...$`, `$$...$$`, `\[...\]`, `\(...\)` or an
/// `equation`-style environment.
fn latex_extract_math(input: &str) -> String {
    let trimmed = input.trim();
    let inner = strip_pair(trimmed, "$$", "$$")
        .or_else(|| strip_pair(trimmed, r"\[", r"\]"))
        .or_else(|| strip_pair(trimmed, r"\(", r"\)"))
        .or_else(|| strip_pair(trimmed, "$", "$"))
        .unwrap_or(trimmed);
    let inner = strip_latex_environment(inner.trim());
    strip_latex_decorations(&inner)
}

fn strip_pair<'a>(input: &'a str, open: &str, close: &str) -> Option<&'a str> {
    input.strip_prefix(open)?.strip_suffix(close)
}

fn strip_latex_environment(input: &str) -> String {
    let Some(rest) = input.strip_prefix("\\begin{") else {
        return input.to_string();
    };
    let Some(name_end) = rest.find('}') else {
        return input.to_string();
    };
    let env = &rest[..name_end];
    let end_marker = format!("\\end{{{env}}}");
    let Some(end) = input.rfind(&end_marker) else {
        return input.to_string();
    };
    input["\\begin{".len() + env.len() + 1..end]
        .trim()
        .to_string()
}

/// Turn LaTeX into the plain notation understood by `symplex`.
fn latex_to_plain(source: &str) -> Result<String, String> {
    let source = normalize_latex(source);
    let typst = crate::export::latex_to_typst(&source)?;
    let typst = typst.replace("\\/", "/");
    typst_to_plain(&typst)
}

/// Remove wrappers that only affect LaTeX presentation, so the converter sees
/// the same identifiers the symbolic engine will use.
fn normalize_latex(input: &str) -> String {
    let input = unwrap_latex_formatting(input);
    strip_latex_decorations(&input)
}

fn unwrap_latex_formatting(input: &str) -> String {
    const COMMANDS: &[&str] = &[
        "mathrm",
        "text",
        "operatorname",
        "mathit",
        "mathbf",
        "mathsf",
        "mathtt",
    ];
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '\\' {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        let start = i;
        let mut j = i + 1;
        while j < chars.len() && chars[j].is_ascii_alphabetic() {
            j += 1;
        }
        let name: String = chars[start + 1..j].iter().collect();
        if COMMANDS.contains(&name.as_str()) {
            let mut k = j;
            while k < chars.len() && chars[k].is_whitespace() {
                k += 1;
            }
            if k < chars.len() && chars[k] == '{' {
                if let Some(end) = matching_delimiter(&chars, k, '{', '}') {
                    out.extend(&chars[k + 1..end]);
                    i = end + 1;
                    continue;
                }
            }
        }
        out.extend(&chars[start..j]);
        i = j;
    }
    out
}

fn strip_latex_decorations(input: &str) -> String {
    const COMMANDS: &[&str] = &[
        "displaystyle",
        "textstyle",
        "scriptstyle",
        "scriptscriptstyle",
        "limits",
        "nolimits",
    ];
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '\\' {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        let start = i;
        let mut j = i + 1;
        while j < chars.len() && chars[j].is_ascii_alphabetic() {
            j += 1;
        }
        let name: String = chars[start + 1..j].iter().collect();
        if COMMANDS.contains(&name.as_str()) {
            i = j;
            continue;
        }
        if matches!(name.as_str(), "label" | "tag") {
            let mut k = j;
            while k < chars.len() && chars[k].is_whitespace() {
                k += 1;
            }
            if k < chars.len() && chars[k] == '{' {
                if let Some(end) = matching_delimiter(&chars, k, '{', '}') {
                    i = end + 1;
                    continue;
                }
            }
        }
        out.extend(&chars[start..j]);
        i = j;
    }
    out
}

/// Pull the first `$...$` block out of a Typst snippet and drop comments.
fn typst_extract_math(input: &str) -> String {
    let mut input = input.trim();
    if let Some(start) = input.find('$') {
        if let Some(len) = input[start + 1..].find('$') {
            input = &input[start + 1..start + 1 + len];
        } else {
            input = &input[start + 1..];
        }
    }
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// Turn Typst math into the plain notation understood by `symplex`, and then
/// replace user identifiers with collision-free internal names.
fn preprocess(
    source: &str,
    syntax: InputSyntax,
    builder: &mut SymbolBuilder<'_>,
) -> Result<String, String> {
    let source = match syntax {
        InputSyntax::Plain => source.to_string(),
        InputSyntax::Latex => latex_to_plain(source)?,
        InputSyntax::Typst => typst_to_plain(source)?,
    };

    let chars: Vec<char> = source.chars().collect();
    let mut out = String::with_capacity(source.len() + 8);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];

        if c.is_ascii_digit() || (c == '.' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit())
        {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
                let mut j = i + 1;
                if j < chars.len() && (chars[j] == '+' || chars[j] == '-') {
                    j += 1;
                }
                if j < chars.len() && chars[j].is_ascii_digit() {
                    i = j;
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        i += 1;
                    }
                }
            }
            out.extend(&chars[start..i]);
            continue;
        }

        if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let ident: String = chars[start..i].iter().collect();
            let mut j = i;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            let is_call = j < chars.len() && chars[j] == '(';
            if is_call {
                out.push_str(match ident.as_str() {
                    "log" => "ln",
                    "arcsin" => "asin",
                    "arccos" => "acos",
                    "arctan" => "atan",
                    other => other,
                });
            } else if matches!(ident.as_str(), "pi" | "e" | "inf") {
                out.push_str(&ident);
            } else {
                let index = builder.intern(&ident)?;
                out.push_str(&builder.defs[index].internal);
            }
            continue;
        }

        if c == '*' && i + 1 < chars.len() && chars[i + 1] == '*' {
            out.push('^');
            i += 2;
            continue;
        }
        match c {
            '×' | '·' => out.push('*'),
            '−' => out.push('-'),
            '&' => out.push(' '),
            _ => out.push(c),
        }
        i += 1;
    }
    Ok(out)
}

/// Convert the common Typst math spellings into notation the expression
/// parser understands.  This is intentionally a syntax translation, not a
/// Typst evaluator: `#let`, `cases`, sums and integrals are rejected by the
/// symbolic parser with a normal parse error.
fn typst_to_plain(source: &str) -> Result<String, String> {
    let mut s = source.trim().to_string();
    if s.contains("#let") || s.contains("#show") || s.contains("#set") {
        return Err(
            "Typst code blocks are not supported in an equation; paste the math itself".to_string(),
        );
    }

    // `E_"rel"` / `v_"max"` -> `E_rel` / `v_max`.
    let mut unquoted = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '"' {
            i += 1;
            while i < chars.len() && chars[i] != '"' {
                let ch = chars[i];
                if ch.is_alphanumeric() {
                    unquoted.push(ch);
                } else if !unquoted.ends_with('_') {
                    unquoted.push('_');
                }
                i += 1;
            }
            i += 1; // closing quote
        } else {
            unquoted.push(chars[i]);
            i += 1;
        }
    }
    s = unquoted;

    // Typst operators and constants. `tex2typst` spells `\cdot` as `dot.op`
    // to distinguish it from the accent, so fold that spelling first.
    s = s.replace("dot.op", "dot");
    s = replace_word(&s, "dot", "*");
    s = replace_word(&s, "times", "*");
    s = replace_word(&s, "ast", "*");
    s = replace_word(&s, "div", "/");
    s = replace_word(&s, "infinity", "inf");
    s = s
        .replace("\\,", " ")
        .replace("\\;", " ")
        .replace("\\ ", " ");
    s = compact_decimal_points(&s);

    // `frac(a, b)`, `root(n, x)`, and the inverse-trig spellings.
    s = rewrite_typst_calls(&s)?;

    // Typst allows `x_(i+1)`; the background parser requires a simple name.
    // `tex2typst` also writes multi-letter subscripts as `_(r e l)`, so
    // compact spaces before checking whether the subscript is a simple name.
    while let Some(pos) = s.find("_(") {
        let mut depth = 0usize;
        let mut end = None;
        for (offset, ch) in s[pos + 1..].char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(pos + 1 + offset);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(end) = end else {
            return Err("unclosed Typst subscript; use a simple name such as x_i".to_string());
        };
        let inside: String = s[pos + 2..end]
            .chars()
            .filter(|ch| !ch.is_whitespace())
            .collect();
        if !inside.is_empty() && inside.chars().all(|c| c.is_alphanumeric() || c == '_') {
            s.replace_range(pos..=end, &format!("_{inside}"));
        } else {
            return Err(
                "Typst subscripts with expressions are not supported; use a simple name such as x_i"
                    .to_string(),
            );
        }
    }

    Ok(s)
}

/// `tex2typst` writes decimals as `8 . 09`; remove whitespace around the dot
/// when it sits between digits.
fn compact_decimal_points(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_ascii_digit() {
            out.push(chars[i]);
            i += 1;
            continue;
        }

        out.push(chars[i]);
        i += 1;
        let spaces_start = i;
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        if i < chars.len() && chars[i] == '.' {
            let mut next = i + 1;
            while next < chars.len() && chars[next].is_whitespace() {
                next += 1;
            }
            if next < chars.len() && chars[next].is_ascii_digit() {
                out.push('.');
                i = next;
                continue;
            }
        }
        out.extend(&chars[spaces_start..i]);
    }
    out
}

fn replace_word(input: &str, word: &str, replacement: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_alphabetic() || chars[i] == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let ident: String = chars[start..i].iter().collect();
            if ident == word {
                out.push_str(replacement);
            } else {
                out.push_str(&ident);
            }
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

fn rewrite_typst_calls(input: &str) -> Result<String, String> {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_alphabetic() || chars[i] == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let ident: String = chars[start..i].iter().collect();
            let mut j = i;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if j < chars.len()
                && chars[j] == '('
                && matches!(
                    ident.as_str(),
                    "frac" | "root" | "abs" | "norm" | "floor" | "ceil"
                )
            {
                let end =
                    matching_paren(&chars, j).ok_or_else(|| format!("unclosed {ident}(...)"))?;
                let inside: String = chars[j + 1..end].iter().collect();
                let args: Vec<String> = split_args(&inside)
                    .into_iter()
                    .map(|arg| rewrite_typst_calls(&arg))
                    .collect::<Result<_, _>>()?;
                let converted = match ident.as_str() {
                    "frac" if args.len() == 2 => format!("(({}))/(({}))", args[0], args[1]),
                    "root" if args.len() == 2 => format!("(({}))^(1/(({})))", args[1], args[0]),
                    "abs" | "norm" if args.len() == 1 => format!("abs({})", args[0]),
                    "floor" if args.len() == 1 => format!("floor({})", args[0]),
                    "ceil" if args.len() == 1 => format!("ceil({})", args[0]),
                    "log" if args.len() == 1 => format!("(ln({})/ln(10))", args[0]),
                    "log" if args.len() == 2 => format!("(ln({})/ln({}))", args[0], args[1]),
                    _ => return Err(format!("unsupported arguments to Typst function `{ident}`")),
                };
                out.push_str(&converted);
                i = end + 1;
            } else {
                out.push_str(&ident);
            }
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    Ok(out)
}

fn matching_paren(chars: &[char], open: usize) -> Option<usize> {
    matching_delimiter(chars, open, '(', ')')
}

fn matching_delimiter(
    chars: &[char],
    open: usize,
    open_char: char,
    close_char: char,
) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, ch) in chars[open..].iter().enumerate() {
        if *ch == open_char {
            depth += 1;
        } else if *ch == close_char {
            depth -= 1;
            if depth == 0 {
                return Some(open + offset);
            }
        }
    }
    None
}

fn split_args(inside: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;
    for ch in inside.chars() {
        match ch {
            '(' | '[' | '{' => {
                depth += 1;
                current.push(ch);
            }
            ')' | ']' | '}' => {
                depth = depth.saturating_sub(1);
                current.push(ch);
            }
            ',' if depth == 0 => {
                args.push(current.trim().to_string());
                current.clear();
            }
            _ => current.push(ch),
        }
    }
    args.push(current.trim().to_string());
    args
}

fn rewrite_latex(mut latex: String, symbols: &[SymbolDef]) -> String {
    let mut replacements: Vec<(String, String)> = symbols
        .iter()
        .flat_map(|s| {
            [
                (s.internal.clone(), s.latex.clone()),
                (s.error_internal.clone(), s.error_latex.clone()),
            ]
        })
        .collect();
    replacements.sort_by_key(|a| std::cmp::Reverse(a.0.len()));
    for (needle, value) in replacements {
        latex = latex.replace(&needle, &value);
    }
    latex
}

/// LaTeX for a user identifier.  `V_gamma` becomes `V_{\gamma}` rather than
/// the literal `V_{gamma}`.
pub fn symbol_latex(name: &str) -> String {
    if let Some((base, subscript)) = name.split_once('_') {
        format!("{}_{{{}}}", greek_or(base), subscript_latex(subscript))
    } else {
        greek_or(name)
    }
}

fn subscript_latex(subscript: &str) -> String {
    if let Some(greek) = greek_name(subscript) {
        greek
    } else {
        subscript.replace('_', "\\_")
    }
}

fn greek_or(name: &str) -> String {
    greek_name(name).unwrap_or_else(|| name.to_string())
}

fn greek_name(name: &str) -> Option<String> {
    const GREEK: &[&str] = &[
        "alpha",
        "beta",
        "gamma",
        "delta",
        "epsilon",
        "varepsilon",
        "zeta",
        "eta",
        "theta",
        "vartheta",
        "iota",
        "kappa",
        "lambda",
        "mu",
        "nu",
        "xi",
        "omicron",
        "pi",
        "rho",
        "varrho",
        "sigma",
        "varsigma",
        "tau",
        "upsilon",
        "phi",
        "varphi",
        "chi",
        "psi",
        "omega",
        "Gamma",
        "Delta",
        "Theta",
        "Lambda",
        "Xi",
        "Pi",
        "Sigma",
        "Upsilon",
        "Phi",
        "Psi",
        "Omega",
    ];
    GREEK.iter().find(|g| **g == name).map(|g| format!("\\{g}"))
}

/// Format a number for display math, using scientific notation when it is more
/// readable.  The output is LaTeX; `to_typst` can convert it later.
pub fn number_latex(value: f64) -> String {
    if value == 0.0 {
        return "0".to_string();
    }
    let abs = value.abs();
    if !(1e-4..1e6).contains(&abs) {
        let exponent = abs.log10().floor() as i32;
        let mantissa = value / 10f64.powi(exponent);
        let mantissa = trim_float(mantissa, 8);
        format!("{mantissa} \\cdot 10^{{{exponent}}}")
    } else {
        trim_float(value, 12)
    }
}

fn trim_float(value: f64, decimals: usize) -> String {
    let mut s = format!("{value:.decimals$}");
    if s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screenshot_example_matches() {
        let parsed = parse("rho=m_i/V_gamma", InputSyntax::Plain).unwrap();
        assert_eq!(parsed.prefix_latex.as_deref(), Some("\\rho"));
        assert_eq!(parsed.symbols.len(), 2);
        let name = &parsed.symbols[0].name;
        assert!(name == "V_gamma" || name == "m_i");
        assert!(parsed.equation_latex.contains("V_{\\gamma}"));
        assert!(parsed.error_basic_latex.contains("\\delta"));
        assert!(parsed.diff_parts_latex.len() == 2);

        let values = HashMap::from([
            ("m_i".to_string(), (20.0, 0.1)),
            ("V_gamma".to_string(), (1e-3, 5e-5)),
        ]);
        let result = parsed.calculate(&values).unwrap();
        assert!((result.value - 20000.0).abs() < 1e-9);
        assert!((result.error - 1_004.987_562_117_208_8).abs() < 1e-6);
    }

    #[test]
    fn single_variable_error_collapses() {
        let parsed = parse("y=2*x", InputSyntax::Plain).unwrap();
        assert_eq!(parsed.error_simplified_latex, "2\\delta x");
    }

    #[test]
    fn typst_delimiters_and_frac() {
        let parsed = parse("$ rho = frac(m_i, V_gamma) $", InputSyntax::Typst).unwrap();
        assert_eq!(parsed.syntax, InputSyntax::Typst);
        assert!(parsed.equation_latex.contains("m_{i}"));
        assert!(parsed.error_basic_latex.contains("V_{\\gamma}"));
    }

    #[test]
    fn typst_string_subscript() {
        let parsed = parse(
            "$ E_\"rel\" = sqrt((m_0 c^2)^2 + (p c)^2) $",
            InputSyntax::Typst,
        )
        .unwrap();
        assert_eq!(parsed.prefix_latex.as_deref(), Some("E_{rel}"));
    }

    #[test]
    fn latex_delimiters_and_frac() {
        let parsed = parse(r"\rho = \frac{m_i}{V_\gamma}", InputSyntax::Latex).unwrap();
        assert_eq!(parsed.syntax, InputSyntax::Latex);
        assert_eq!(parsed.prefix_latex.as_deref(), Some("\\rho"));
        assert!(parsed.equation_latex.contains("V_{\\gamma}"));
        assert!(parsed.symbols.iter().any(|s| s.name == "m_i"));
        assert!(parsed.symbols.iter().any(|s| s.name == "V_gamma"));
    }

    #[test]
    fn latex_is_detected_automatically() {
        let parsed = parse(r"$\rho = \frac{m_i}{V_\gamma}$", InputSyntax::Plain).unwrap();
        assert_eq!(parsed.syntax, InputSyntax::Latex);
        assert_eq!(parsed.prefix_latex.as_deref(), Some("\\rho"));

        let parsed = parse(
            "\\begin{equation}\n\\rho = \\frac{m_i}{V_\\gamma}\n\\end{equation}",
            InputSyntax::Plain,
        )
        .unwrap();
        assert_eq!(parsed.syntax, InputSyntax::Latex);
        assert!(parsed.equation_latex.contains("V_{\\gamma}"));
    }

    #[test]
    fn latex_scientific_notation_and_functions() {
        let parsed = parse(
            r"s = \frac{\sqrt{k_\lambda} + \exp(-p) + \ln(6)}{\pi} + 8.09 \cdot 10^{32}",
            InputSyntax::Latex,
        )
        .unwrap();
        assert_eq!(parsed.syntax, InputSyntax::Latex);
        assert!(parsed.symbols.iter().any(|s| s.name == "k_lambda"));
        assert!(parsed.symbols.iter().any(|s| s.name == "p"));
    }

    #[test]
    fn automatic_detection_keeps_plain_and_typst() {
        let plain = parse("rho=m_i/V_gamma", InputSyntax::Plain).unwrap();
        assert_eq!(plain.syntax, InputSyntax::Plain);

        let typst = parse("$ rho = frac(m_i, V_gamma) $", InputSyntax::Plain).unwrap();
        assert_eq!(typst.syntax, InputSyntax::Typst);
    }

    #[test]
    fn latex_mathrm_and_sqrt() {
        let parsed = parse(
            r"E_{\mathrm{rel}} = \sqrt{(m_0 c^2)^2 + (p c)^2}",
            InputSyntax::Latex,
        )
        .unwrap();
        assert_eq!(parsed.prefix_latex.as_deref(), Some("E_{rel}"));
        assert!(parsed.symbols.iter().any(|s| s.name == "m_0"));
        assert!(parsed.symbols.iter().any(|s| s.name == "p"));
    }

    #[test]
    fn pi_is_a_constant() {
        let parsed = parse("T=2*pi*sqrt(l/g)", InputSyntax::Plain).unwrap();
        assert!(parsed.symbols.iter().all(|s| s.name != "pi"));
        assert!(parsed.symbols.iter().any(|s| s.name == "l"));
        assert!(parsed.symbols.iter().any(|s| s.name == "g"));
    }

    #[test]
    fn all_examples_render_natively() {
        let cases = [
            ("rho=m_i/V_gamma", InputSyntax::Plain),
            ("y=x**2+l_mu", InputSyntax::Plain),
            ("E_rel=sqrt((m_0 *c**2)**2+(p*c)**2)", InputSyntax::Plain),
            ("nu=beta/(m_alpha -r)", InputSyntax::Plain),
            (
                "s=(sqrt(k_lambda) +exp(-p)+log(6))/(pi) + 8.09e32",
                InputSyntax::Plain,
            ),
            (r"\rho = \frac{m_i}{V_\gamma}", InputSyntax::Latex),
            (
                r"E_{\mathrm{rel}} = \sqrt{(m_0 c^2)^2 + (p c)^2}",
                InputSyntax::Latex,
            ),
            ("$ rho = m_i / V_gamma $", InputSyntax::Typst),
            (
                "$ E_\"rel\" = sqrt((m_0 c^2)^2 + (p c)^2) $",
                InputSyntax::Typst,
            ),
        ];
        let mut view = crate::typstview::TypstMathView::new();
        for (input, syntax) in cases {
            let parsed = parse(input, syntax).unwrap_or_else(|e| panic!("{input}: {e}"));
            let mut formulas = vec![
                parsed.equation_latex.clone(),
                format!(
                    "{}{}",
                    parsed.error_prefix_latex(),
                    parsed.error_basic_latex
                ),
                format!(
                    "{}{}",
                    parsed.error_prefix_latex(),
                    parsed.error_simplified_latex
                ),
                format!(
                    "{}{}",
                    parsed.error_prefix_latex(),
                    parsed.error_construction_latex
                ),
            ];
            formulas.extend(
                parsed
                    .diff_parts_latex
                    .iter()
                    .map(|part| format!("\\Delta_1 = {part}")),
            );
            for formula in formulas {
                view.render(&formula, 24, true)
                    .unwrap_or_else(|e| panic!("{input}: {e}\n{formula}"));
            }
        }
    }

    #[test]
    fn scientific_notation_is_accepted() {
        let parsed = parse(
            "s=(sqrt(k_lambda)+exp(-p)+log(6))/(pi)+8.09e32",
            InputSyntax::Plain,
        );
        assert!(parsed.is_ok(), "{parsed:?}");
    }
}
