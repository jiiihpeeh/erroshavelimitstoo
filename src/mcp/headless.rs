//! GUI-free calculator state used by `--mcp-headless`.

use std::collections::HashMap;

use serde_json::{json, Value};
use tokio::sync::Mutex;

use crate::app::{default_input, example_catalog, example_source, parse_mcp_syntax, parse_number};
use crate::export;
use crate::preview::Preview;
use crate::propagation::{self, CalcResult, InputSyntax, ParsedEquation};

use super::{Controller, McpCommand};

struct Row {
    name: String,
    value: String,
    uncertainty: String,
}

struct HeadlessState {
    input: String,
    syntax: InputSyntax,
    parsed: Option<ParsedEquation>,
    parse_error: Option<String>,
    rows: Vec<Row>,
    calc: Option<CalcResult>,
    calc_error: Option<String>,
    tab: &'static str,
    dark: bool,
}

impl HeadlessState {
    fn new() -> Self {
        let mut state = Self {
            input: default_input(InputSyntax::Plain).to_string(),
            syntax: InputSyntax::Plain,
            parsed: None,
            parse_error: None,
            rows: Vec::new(),
            calc: None,
            calc_error: None,
            tab: "Basic",
            dark: true,
        };
        state.parse();
        state
    }

    fn parse(&mut self) {
        match propagation::parse(&self.input, self.syntax) {
            Ok(parsed) => {
                let previous = std::mem::take(&mut self.rows);
                self.rows = parsed
                    .symbols
                    .iter()
                    .map(|symbol| {
                        let old = previous.iter().find(|row| row.name == symbol.name);
                        Row {
                            name: symbol.name.clone(),
                            value: old
                                .map(|row| row.value.clone())
                                .unwrap_or_else(|| "1".into()),
                            uncertainty: old
                                .map(|row| row.uncertainty.clone())
                                .unwrap_or_else(|| "0.1".into()),
                        }
                    })
                    .collect();
                self.syntax = parsed.syntax;
                self.parsed = Some(parsed);
                self.parse_error = None;
                self.calc = None;
                self.calc_error = None;
                self.tab = "Basic";
            }
            Err(error) => {
                self.parsed = None;
                self.rows.clear();
                self.calc = None;
                self.calc_error = None;
                self.parse_error = Some(error);
            }
        }
    }

    fn calculate(&mut self) {
        let Some(parsed) = &self.parsed else {
            return;
        };
        let mut values = HashMap::new();
        for row in &self.rows {
            let value = match parse_number(&row.value) {
                Some(value) if value >= 0.0 => value,
                _ => {
                    self.calc = None;
                    self.calc_error = Some(format!(
                        "the value of `{}` must be zero or positive",
                        row.name
                    ));
                    return;
                }
            };
            let error = match parse_number(&row.uncertainty) {
                Some(error) if error >= 0.0 => error,
                _ => {
                    self.calc = None;
                    self.calc_error = Some(format!(
                        "the uncertainty of `{}` must be zero or positive",
                        row.name
                    ));
                    return;
                }
            };
            values.insert(row.name.clone(), (value, error));
        }
        match parsed.calculate(&values) {
            Ok(result) => {
                self.calc = Some(result);
                self.calc_error = None;
            }
            Err(error) => {
                self.calc = None;
                self.calc_error = Some(error);
            }
        }
    }

    fn handle(&mut self, command: McpCommand) -> Result<Value, String> {
        match command {
            McpCommand::GetState => {}
            McpCommand::SetEquation { equation, syntax } => {
                self.input = equation;
                if let Some(syntax) = syntax {
                    self.syntax = parse_mcp_syntax(&syntax)?;
                }
                self.parse();
            }
            McpCommand::SetSymbol {
                name,
                value,
                uncertainty,
            } => {
                if value.is_none() && uncertainty.is_none() {
                    return Err("provide a value, an uncertainty, or both".to_string());
                }
                let row = self
                    .rows
                    .iter_mut()
                    .find(|row| row.name == name)
                    .ok_or_else(|| {
                        format!(
                            "unknown symbol `{name}`; call get_state to list the current symbols"
                        )
                    })?;
                if let Some(value) = value {
                    row.value = value;
                }
                if let Some(uncertainty) = uncertainty {
                    row.uncertainty = uncertainty;
                }
            }
            McpCommand::Parse => self.parse(),
            McpCommand::Calculate => self.calculate(),
            McpCommand::SetTab { tab } => self.tab = normalize_tab(&tab)?,
            McpCommand::SetTheme { dark } => self.dark = dark,
            McpCommand::ListExamples => {
                let examples = example_catalog()
                    .map(|(index, plain, latex, typst)| {
                        json!({
                            "index": index,
                            "plain": plain,
                            "latex": latex,
                            "typst": typst,
                        })
                    })
                    .collect::<Vec<_>>();
                return Ok(json!({ "examples": examples }));
            }
            McpCommand::LoadExample { index } => {
                self.input = example_source(index, self.syntax)
                    .ok_or_else(|| {
                        format!(
                            "unknown example index {index}; call list_examples for valid indices"
                        )
                    })?
                    .to_string();
                self.parse();
            }
            McpCommand::Export { format } => return self.export(&format),
        }

        Ok(self.state())
    }

    fn state(&self) -> Value {
        let formulas = self.parsed.as_ref().map(|parsed| {
            json!({
                "equation_latex": parsed.equation_latex.clone(),
                "simplified_latex": parsed.equation_simplified_latex.clone(),
                "error_basic_latex": parsed.error_basic_latex.clone(),
                "error_simplified_latex": parsed.error_simplified_latex.clone(),
                "error_construction_latex": parsed.error_construction_latex.clone(),
                "parts_latex": parsed.diff_parts_latex.clone(),
            })
        });
        let active_formula_latex = self.parsed.as_ref().map(|parsed| match self.tab {
            "Simplified" => parsed.error_simplified_latex.clone(),
            "Construction" => parsed.error_construction_latex.clone(),
            _ => parsed.error_basic_latex.clone(),
        });
        let symbols = self
            .rows
            .iter()
            .map(|row| {
                json!({
                    "name": row.name,
                    "value": row.value,
                    "uncertainty": row.uncertainty,
                })
            })
            .collect::<Vec<_>>();
        let result = self.calc.map(|calc| {
            json!({
                "value": calc.value,
                "uncertainty": calc.error,
            })
        });

        json!({
            "equation": self.input,
            "syntax": self.syntax.label(),
            "tab": self.tab,
            "theme": if self.dark { "dark" } else { "light" },
            "parsed": self.parsed.is_some(),
            "parse_error": self.parse_error,
            "symbols": symbols,
            "result": result,
            "calc_error": self.calc_error,
            "formulas": formulas,
            "active_formula_latex": active_formula_latex,
        })
    }

    fn export(&self, format: &str) -> Result<Value, String> {
        let parsed = self
            .parsed
            .clone()
            .ok_or_else(|| "no parsed equation; call parse first".to_string())?;
        let format = format.trim().to_ascii_lowercase();
        match format.as_str() {
            "latex" | "tex" => Ok(json!({
                "format": "latex",
                "content": export::latex_document(&parsed, self.calc),
            })),
            "typst" => Ok(json!({
                "format": "typst",
                "content": export::typst_document(&parsed, self.calc)?,
            })),
            "svg" => {
                // The Typst renderer produces geometry and SVG without a
                // window; create it only when this export is requested.
                let mut math = Preview::new();
                Ok(json!({
                    "format": "svg",
                    "content": math.svg(&parsed.equation_latex, 24, true)?,
                }))
            }
            other => Err(format!(
                "unknown export format `{other}`; use latex, typst, or svg"
            )),
        }
    }
}

fn normalize_tab(value: &str) -> Result<&'static str, String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "basic" => Ok("Basic"),
        "simplified" => Ok("Simplified"),
        "parts" => Ok("Parts"),
        "construction" => Ok("Construction"),
        other => Err(format!(
            "unknown tab `{other}`; use basic, simplified, parts, or construction"
        )),
    }
}

pub(super) struct HeadlessController {
    state: Mutex<HeadlessState>,
}

impl HeadlessController {
    pub(super) fn new() -> Self {
        Self {
            state: Mutex::new(HeadlessState::new()),
        }
    }
}

#[async_trait::async_trait]
impl Controller for HeadlessController {
    async fn execute(&self, command: McpCommand) -> Result<Value, String> {
        let mut state = self.state.lock().await;
        state.handle(command)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculates_the_classic_example_without_a_gui() {
        let mut state = HeadlessState::new();
        state
            .handle(McpCommand::SetEquation {
                equation: "rho=m_i/V_gamma".to_string(),
                syntax: Some("plain".to_string()),
            })
            .unwrap();
        state
            .handle(McpCommand::SetSymbol {
                name: "m_i".to_string(),
                value: Some("20".to_string()),
                uncertainty: Some("0.1".to_string()),
            })
            .unwrap();
        state
            .handle(McpCommand::SetSymbol {
                name: "V_gamma".to_string(),
                value: Some("1e-3".to_string()),
                uncertainty: Some("5e-5".to_string()),
            })
            .unwrap();
        state.handle(McpCommand::Calculate).unwrap();

        let calc = state.calc.expect("result");
        assert!((calc.value - 20_000.0).abs() < 1e-9);
        assert!((calc.error - 1004.987_562_112_089).abs() < 1e-9);
        assert!(state.calc_error.is_none());
    }

    #[test]
    fn parses_latex_and_exports_svg_without_a_window() {
        let mut state = HeadlessState::new();
        state
            .handle(McpCommand::SetEquation {
                equation: r"\rho = \frac{m_i}{V_\gamma}".to_string(),
                syntax: Some("latex".to_string()),
            })
            .unwrap();
        let exported = state
            .handle(McpCommand::Export {
                format: "svg".to_string(),
            })
            .unwrap();
        assert!(exported["content"].as_str().unwrap().contains("<svg"));
    }
}
