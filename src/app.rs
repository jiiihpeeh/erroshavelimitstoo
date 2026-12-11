//! The egui front end, styled after the original Chakra/Tauri app.

use std::collections::HashMap;
use std::time::Duration;

use web_time::Instant;

use eframe::egui::{
    self, Align, Color32, Key, Layout, Margin, Response, RichText, ScrollArea, Stroke, TextEdit,
    Vec2,
};

use crate::export;
use crate::preview::Preview;
use crate::propagation::{self, CalcResult, InputSyntax, ParsedEquation, SymbolDef};

const THEME_ANIMATION_SECS: f32 = 0.45;
const COMPACT_WIDTH: f32 = 720.0;

const GITHUB_REPO_URL: &str = "https://github.com/jiiihpeeh/erroshavelimitstoo";
const GITHUB_ICON_EDGE: usize = 96;
// Alpha mask of the GitHub mark from Simple Icons (CC0-1.0).  RGB is filled
// with white at runtime so the mark can be tinted for either theme.
const GITHUB_ICON_ALPHA: &[u8] = include_bytes!("assets/github-alpha.raw");

#[derive(Clone, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Settings {
    dark: bool,
    syntax: InputSyntax,
    input: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            dark: true,
            syntax: InputSyntax::Plain,
            input: default_input(InputSyntax::Plain).to_string(),
        }
    }
}

pub(crate) fn default_input(syntax: InputSyntax) -> &'static str {
    match syntax {
        InputSyntax::Plain => "rho=m_i/V_gamma",
        InputSyntax::Latex => r"\rho = \frac{m_i}{V_\gamma}",
        InputSyntax::Typst => "rho = m_i / V_gamma",
    }
}

struct Example {
    plain: &'static str,
    latex: &'static str,
    typst: &'static str,
}

impl Example {
    fn source(&self, syntax: InputSyntax) -> &'static str {
        match syntax {
            InputSyntax::Plain => self.plain,
            InputSyntax::Latex => self.latex,
            InputSyntax::Typst => self.typst,
        }
    }
}

const EXAMPLES: &[Example] = &[
    Example {
        plain: "rho=m_i/V_gamma",
        latex: r"\rho = \frac{m_i}{V_\gamma}",
        typst: "rho = m_i / V_gamma",
    },
    Example {
        plain: "y=x**2+l_mu",
        latex: r"y = x^2 + l_\mu",
        typst: "y = x^2 + l_mu",
    },
    Example {
        plain: "E_rel=sqrt((m_0 *c**2)**2+(p*c)**2)",
        latex: r"E_{\mathrm{rel}} = \sqrt{(m_0 c^2)^2 + (p c)^2}",
        typst: r#"E_"rel" = sqrt((m_0 c^2)^2 + (p c)^2)"#,
    },
    Example {
        plain: "nu=beta/(m_alpha -r)",
        latex: r"\nu = \frac{\beta}{m_\alpha - r}",
        typst: "nu = beta / (m_alpha - r)",
    },
    Example {
        plain: "s=(sqrt(k_lambda) +exp(-p)+log(6))/(pi) + 8.09e32",
        latex: r"s = \frac{\sqrt{k_\lambda} + \exp(-p) + \ln(6)}{\pi} + 8.09 \cdot 10^{32}",
        typst: "s = (sqrt(k_lambda) + exp(-p) + log(6)) / pi + 8.09e32",
    },
];

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn example_catalog(
) -> impl Iterator<Item = (usize, &'static str, &'static str, &'static str)> {
    EXAMPLES
        .iter()
        .enumerate()
        .map(|(index, example)| (index, example.plain, example.latex, example.typst))
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn example_source(index: usize, syntax: InputSyntax) -> Option<&'static str> {
    EXAMPLES.get(index).map(|example| example.source(syntax))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Tab {
    Basic,
    Simplified,
    Parts,
    Construction,
}

impl Tab {
    const ALL: [Tab; 4] = [Tab::Basic, Tab::Simplified, Tab::Parts, Tab::Construction];

    fn label(self) -> &'static str {
        match self {
            Tab::Basic => "Basic",
            Tab::Simplified => "Simplified",
            Tab::Parts => "Parts",
            Tab::Construction => "Construction",
        }
    }
}

#[derive(Clone)]
struct SymbolRow {
    name: String,
    value: String,
    error: String,
}

struct Status {
    message: String,
    error: bool,
    at: Instant,
}

#[allow(dead_code)]
#[derive(Clone, Copy)]
enum Action {
    CopyLatex,
    CopyTypst,
    CopyPng,
    SaveLatex,
    SaveTypst,
    SaveSvg,
    SavePng,
    SavePdf,
}

struct Palette {
    panel: Color32,
    card: Color32,
    border: Color32,
    text: Color32,
    muted: Color32,
    accent: Color32,
    button: Color32,
    button_hover: Color32,
    parse: Color32,
    parse_hover: Color32,
    clear: Color32,
    clear_hover: Color32,
    clear_text: Color32,
    examples: Color32,
    examples_hover: Color32,
    examples_text: Color32,
    input_panel: Color32,
    input_bg: Color32,
    row_even: Color32,
    result_bg: Color32,
    result_border: Color32,
    result_text: Color32,
    ok: Color32,
    error: Color32,
}

impl Palette {
    fn for_theme(dark: bool) -> Self {
        if dark {
            Self {
                panel: Color32::from_rgb(23, 25, 35),
                card: Color32::from_rgb(26, 32, 44),
                border: Color32::from_rgb(45, 55, 72),
                text: Color32::from_rgb(247, 250, 252),
                muted: Color32::from_rgb(160, 174, 192),
                accent: Color32::from_rgb(99, 179, 237),
                button: Color32::from_rgb(45, 55, 72),
                button_hover: Color32::from_rgb(74, 85, 104),
                parse: Color32::from_rgb(47, 133, 90),
                parse_hover: Color32::from_rgb(56, 161, 105),
                clear: Color32::from_rgb(155, 44, 44),
                clear_hover: Color32::from_rgb(197, 48, 48),
                clear_text: Color32::from_rgb(255, 245, 245),
                examples: Color32::from_rgb(183, 121, 31),
                examples_hover: Color32::from_rgb(214, 158, 46),
                examples_text: Color32::from_rgb(255, 255, 240),
                input_panel: Color32::from_rgb(26, 39, 51),
                input_bg: Color32::from_rgb(23, 25, 35),
                row_even: Color32::from_rgb(30, 37, 48),
                result_bg: Color32::from_rgb(28, 69, 50),
                result_border: Color32::from_rgb(47, 133, 90),
                result_text: Color32::from_rgb(198, 246, 213),
                ok: Color32::from_rgb(104, 211, 145),
                error: Color32::from_rgb(252, 129, 129),
            }
        } else {
            Self {
                panel: Color32::from_rgb(247, 250, 252),
                card: Color32::WHITE,
                border: Color32::from_rgb(226, 232, 240),
                text: Color32::from_rgb(26, 32, 44),
                muted: Color32::from_rgb(113, 128, 150),
                accent: Color32::from_rgb(49, 130, 206),
                button: Color32::from_rgb(237, 242, 247),
                button_hover: Color32::from_rgb(226, 232, 240),
                parse: Color32::from_rgb(72, 187, 120),
                parse_hover: Color32::from_rgb(56, 161, 105),
                clear: Color32::from_rgb(254, 215, 215),
                clear_hover: Color32::from_rgb(254, 178, 178),
                clear_text: Color32::from_rgb(130, 39, 39),
                examples: Color32::from_rgb(250, 240, 137),
                examples_hover: Color32::from_rgb(246, 224, 94),
                examples_text: Color32::from_rgb(116, 66, 16),
                input_panel: Color32::from_rgb(235, 248, 255),
                input_bg: Color32::WHITE,
                row_even: Color32::from_rgb(247, 250, 252),
                result_bg: Color32::from_rgb(230, 255, 250),
                result_border: Color32::from_rgb(129, 230, 217),
                result_text: Color32::from_rgb(35, 78, 82),
                ok: Color32::from_rgb(47, 133, 90),
                error: Color32::from_rgb(197, 48, 48),
            }
        }
    }

    fn for_theme_mix(mix: f32) -> Self {
        let light = Self::for_theme(false);
        let dark = Self::for_theme(true);
        let blend = |a: Color32, b: Color32| a.lerp_to_gamma(b, mix);
        Self {
            panel: blend(light.panel, dark.panel),
            card: blend(light.card, dark.card),
            border: blend(light.border, dark.border),
            text: blend(light.text, dark.text),
            muted: blend(light.muted, dark.muted),
            accent: blend(light.accent, dark.accent),
            button: blend(light.button, dark.button),
            button_hover: blend(light.button_hover, dark.button_hover),
            parse: blend(light.parse, dark.parse),
            parse_hover: blend(light.parse_hover, dark.parse_hover),
            clear: blend(light.clear, dark.clear),
            clear_hover: blend(light.clear_hover, dark.clear_hover),
            clear_text: blend(light.clear_text, dark.clear_text),
            examples: blend(light.examples, dark.examples),
            examples_hover: blend(light.examples_hover, dark.examples_hover),
            examples_text: blend(light.examples_text, dark.examples_text),
            input_panel: blend(light.input_panel, dark.input_panel),
            input_bg: blend(light.input_bg, dark.input_bg),
            row_even: blend(light.row_even, dark.row_even),
            result_bg: blend(light.result_bg, dark.result_bg),
            result_border: blend(light.result_border, dark.result_border),
            result_text: blend(light.result_text, dark.result_text),
            ok: blend(light.ok, dark.ok),
            error: blend(light.error, dark.error),
        }
    }
}

pub struct ErrorApp {
    input: String,
    syntax: InputSyntax,
    parsed: Option<ParsedEquation>,
    parse_error: Option<String>,
    rows: Vec<SymbolRow>,
    calc: Option<CalcResult>,
    calc_error: Option<String>,
    tab: Tab,
    dark: bool,
    theme_mix: f32,
    saved_settings: Settings,
    math: Preview,
    #[cfg(not(target_arch = "wasm32"))]
    clipboard: Option<arboard::Clipboard>,
    #[cfg(not(target_arch = "wasm32"))]
    mcp: Option<crate::mcp::McpUi>,
    status: Option<Status>,
    export_bar_width: f32,
    github_icon: Option<egui::TextureHandle>,
    compact: bool,
    content_width: f32,
    mobile_editor: bool,
    active_editor: Option<String>,
    active_editor_seen: bool,
    #[cfg(not(target_arch = "wasm32"))]
    last_content_size: Vec2,
    #[cfg(not(target_arch = "wasm32"))]
    last_resize_at: Instant,
    #[cfg(not(target_arch = "wasm32"))]
    resizing: bool,
}

impl ErrorApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let settings = cc
            .storage
            .and_then(|storage| eframe::get_value::<Settings>(storage, "settings"))
            .unwrap_or_default();
        let saved_settings = settings.clone();
        let input = if settings.input == default_input(InputSyntax::Plain) {
            default_input(settings.syntax).to_string()
        } else {
            settings.input
        };
        #[cfg(target_arch = "wasm32")]
        let mobile_editor = {
            crate::web::set_egui_context(cc.egui_ctx.clone());
            crate::web::mobile_editor_available()
        };
        #[cfg(not(target_arch = "wasm32"))]
        let mobile_editor = false;
        let mut app = Self {
            input,
            syntax: settings.syntax,
            parsed: None,
            parse_error: None,
            rows: Vec::new(),
            calc: None,
            calc_error: None,
            tab: Tab::Basic,
            dark: settings.dark,
            theme_mix: if settings.dark { 1.0 } else { 0.0 },
            saved_settings,
            math: Preview::new(),
            #[cfg(not(target_arch = "wasm32"))]
            clipboard: None,
            #[cfg(not(target_arch = "wasm32"))]
            mcp: crate::mcp::maybe_start(cc.egui_ctx.clone()),
            status: None,
            export_bar_width: 430.0,
            github_icon: None,
            compact: false,
            content_width: 800.0,
            mobile_editor,
            active_editor: None,
            active_editor_seen: false,
            #[cfg(not(target_arch = "wasm32"))]
            last_content_size: Vec2::ZERO,
            #[cfg(not(target_arch = "wasm32"))]
            last_resize_at: Instant::now(),
            #[cfg(not(target_arch = "wasm32"))]
            resizing: false,
        };
        app.apply_theme(&cc.egui_ctx);
        app.parse();
        app
    }

    fn palette(&self) -> Palette {
        Palette::for_theme_mix(self.theme_mix)
    }

    fn github_icon(&mut self, ctx: &egui::Context) -> egui::TextureHandle {
        if let Some(texture) = &self.github_icon {
            return texture.clone();
        }
        let pixels: Vec<u8> = GITHUB_ICON_ALPHA
            .iter()
            .flat_map(|&alpha| [255, 255, 255, alpha])
            .collect();
        let image =
            egui::ColorImage::from_rgba_unmultiplied([GITHUB_ICON_EDGE, GITHUB_ICON_EDGE], &pixels);
        let texture = ctx.load_texture(
            "github-mark",
            image,
            egui::TextureOptions {
                magnification: egui::TextureFilter::Linear,
                minification: egui::TextureFilter::Linear,
                wrap_mode: egui::TextureWrapMode::ClampToEdge,
                mipmap_mode: Some(egui::TextureFilter::Linear),
            },
        );
        self.github_icon = Some(texture.clone());
        texture
    }

    fn write_settings(&mut self, storage: &mut dyn eframe::Storage) {
        let current = Settings {
            dark: self.dark,
            syntax: self.syntax,
            input: self.input.clone(),
        };
        if current != self.saved_settings {
            eframe::set_value(storage, "settings", &current);
            storage.flush();
            self.saved_settings = current;
        }
    }

    fn save_if_changed(&mut self, storage: Option<&mut (dyn eframe::Storage + 'static)>) {
        if let Some(storage) = storage {
            self.write_settings(storage);
        }
    }

    fn apply_theme(&self, ctx: &egui::Context) {
        let p = self.palette();
        let dark_visuals = self.theme_mix >= 0.5;
        let mut visuals = if dark_visuals {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        visuals.panel_fill = p.panel;
        visuals.window_fill = p.card;
        visuals.extreme_bg_color = p.input_bg;
        visuals.faint_bg_color = p.row_even;
        visuals.selection.bg_fill = p.accent;
        visuals.selection.stroke.color = Color32::WHITE;
        visuals.hyperlink_color = p.accent;
        visuals.widgets.noninteractive.fg_stroke.color = p.text;
        for widget in [
            &mut visuals.widgets.inactive,
            &mut visuals.widgets.hovered,
            &mut visuals.widgets.active,
            &mut visuals.widgets.open,
        ] {
            widget.corner_radius = 6.into();
            widget.fg_stroke.color = p.text;
            widget.bg_stroke = Stroke::NONE;
        }
        visuals.widgets.inactive.weak_bg_fill = p.button;
        visuals.widgets.inactive.bg_fill = p.button;
        visuals.widgets.hovered.weak_bg_fill = p.button_hover;
        visuals.widgets.hovered.bg_fill = p.button_hover;
        visuals.widgets.active.weak_bg_fill = p.button_hover;
        visuals.widgets.active.bg_fill = p.button_hover;
        visuals.widgets.open.weak_bg_fill = p.button;
        visuals.widgets.open.bg_fill = p.button;
        let theme = if dark_visuals {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        ctx.set_theme(theme);
        ctx.set_visuals(visuals);
        ctx.style_mut_of(theme, |style| {
            self.apply_spacing(style);
            style
                .text_styles
                .insert(egui::TextStyle::Heading, egui::FontId::proportional(22.0));
            style
                .text_styles
                .insert(egui::TextStyle::Body, egui::FontId::proportional(14.0));
            style
                .text_styles
                .insert(egui::TextStyle::Button, egui::FontId::proportional(14.0));
            style
                .text_styles
                .insert(egui::TextStyle::Small, egui::FontId::proportional(11.0));
        });
    }

    fn apply_spacing(&self, style: &mut egui::Style) {
        style.spacing.item_spacing = if self.compact {
            Vec2::new(6.0, 6.0)
        } else {
            Vec2::new(8.0, 8.0)
        };
        style.spacing.button_padding = if self.compact {
            Vec2::new(10.0, 8.0)
        } else {
            Vec2::new(12.0, 6.0)
        };
        style.spacing.interact_size.y = if self.compact { 36.0 } else { 30.0 };
    }

    fn update_compact_style(&self, ctx: &egui::Context) {
        let theme = if self.theme_mix >= 0.5 {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        ctx.style_mut_of(theme, |style| self.apply_spacing(style));
        // A layout switch changes the content height; make sure the next frame
        // is drawn even when the resize event itself has already been handled.
        ctx.request_repaint();
    }

    fn card(&self) -> egui::Frame {
        let p = self.palette();
        egui::Frame::new()
            .fill(p.card)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(10)
            .inner_margin(Margin::same(if self.compact { 12 } else { 16 }))
    }

    fn inset_width(&self, margin: f32) -> f32 {
        (self.content_width - 2.0 * margin).max(80.0)
    }

    fn card_width(&self) -> f32 {
        self.inset_width(if self.compact { 12.0 } else { 16.0 })
    }

    fn set_status(&mut self, message: impl Into<String>, error: bool) {
        self.status = Some(Status {
            message: message.into(),
            error,
            at: Instant::now(),
        });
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
                        SymbolRow {
                            name: symbol.name.clone(),
                            value: old.map(|r| r.value.clone()).unwrap_or_else(|| "1".into()),
                            error: old.map(|r| r.error.clone()).unwrap_or_else(|| "0.1".into()),
                        }
                    })
                    .collect();
                self.syntax = parsed.syntax;
                self.parsed = Some(parsed);
                self.parse_error = None;
                self.calc = None;
                self.calc_error = None;
                self.tab = Tab::Basic;
                self.math.clear();
            }
            Err(error) => {
                self.parsed = None;
                self.rows.clear();
                self.calc = None;
                self.calc_error = None;
                self.parse_error = Some(error);
                self.math.clear();
            }
        }
    }

    fn clear(&mut self) {
        self.input.clear();
        self.parsed = None;
        self.parse_error = None;
        self.rows.clear();
        self.calc = None;
        self.calc_error = None;
        self.status = None;
        self.math.clear();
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
            let error = match parse_number(&row.error) {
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

    #[cfg(not(target_arch = "wasm32"))]
    fn poll_mcp(&mut self) {
        let Some(mut mcp) = self.mcp.take() else {
            return;
        };
        mcp.poll(|command| self.handle_mcp(command));
        self.mcp = Some(mcp);
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn handle_mcp(&mut self, command: crate::mcp::McpCommand) -> Result<serde_json::Value, String> {
        use crate::mcp::McpCommand;
        use serde_json::json;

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
                    row.error = uncertainty;
                }
            }
            McpCommand::Parse => self.parse(),
            McpCommand::Calculate => self.calculate(),
            McpCommand::SetTab { tab } => {
                let tab = parse_mcp_tab(&tab)?;
                if tab != self.tab {
                    self.tab = tab;
                    self.math.clear();
                }
            }
            McpCommand::SetTheme { dark } => self.dark = dark,
            McpCommand::ListExamples => {
                let examples = EXAMPLES
                    .iter()
                    .enumerate()
                    .map(|(index, example)| {
                        json!({
                            "index": index,
                            "plain": example.plain,
                            "latex": example.latex,
                            "typst": example.typst,
                        })
                    })
                    .collect::<Vec<_>>();
                return Ok(json!({ "examples": examples }));
            }
            McpCommand::LoadExample { index } => {
                let example = EXAMPLES.get(index).ok_or_else(|| {
                    format!("unknown example index {index}; call list_examples for valid indices")
                })?;
                self.input = example.source(self.syntax).to_string();
                self.parse();
            }
            McpCommand::Export { format } => return self.mcp_export(&format),
        }

        Ok(self.mcp_state())
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn mcp_state(&self) -> serde_json::Value {
        use serde_json::json;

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
        let symbols = self
            .rows
            .iter()
            .map(|row| {
                json!({
                    "name": row.name,
                    "value": row.value,
                    "uncertainty": row.error,
                })
            })
            .collect::<Vec<_>>();
        let result = self.calc.map(|calc| {
            json!({
                "value": calc.value,
                "uncertainty": calc.error,
            })
        });
        let active_formula_latex = self.parsed.as_ref().map(|parsed| match self.tab {
            Tab::Simplified => parsed.error_simplified_latex.clone(),
            Tab::Construction => parsed.error_construction_latex.clone(),
            _ => parsed.error_basic_latex.clone(),
        });

        json!({
            "equation": self.input,
            "syntax": self.syntax.label(),
            "tab": self.tab.label(),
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

    #[cfg(not(target_arch = "wasm32"))]
    fn mcp_export(&mut self, format: &str) -> Result<serde_json::Value, String> {
        use serde_json::json;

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
            "svg" => Ok(json!({
                "format": "svg",
                "content": self.math.svg(&parsed.equation_latex, 24, true)?,
            })),
            other => Err(format!(
                "unknown export format `{other}`; use latex, typst, or svg"
            )),
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn poll_mobile_editor(&mut self) {
        let Some(update) = crate::web::poll_editor() else {
            return;
        };
        if !update.cancel {
            self.apply_editor_value(&update.id, &update.value);
        }
        if update.done || update.cancel {
            self.active_editor = None;
            crate::web::acknowledge_editor();
            if update.submit && !update.cancel && update.id == "equation" {
                self.parse();
            }
        } else {
            self.active_editor = Some(update.id);
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn apply_editor_value(&mut self, id: &str, value: &str) {
        if id == "equation" {
            if self.input != value {
                self.input.clear();
                self.input.push_str(value);
            }
            return;
        }

        let Some((prefix, name)) = id.split_once(':') else {
            return;
        };
        let Some(row) = self.rows.iter_mut().find(|row| row.name == name) else {
            return;
        };
        let target = match prefix {
            "v" => &mut row.value,
            "e" => &mut row.error,
            _ => return,
        };
        if target != value {
            target.clear();
            target.push_str(value);
            self.calc = None;
            self.calc_error = None;
        }
    }

    fn frame_ui(&mut self, root: &mut egui::Ui, ctx: &egui::Context) {
        #[cfg(target_arch = "wasm32")]
        {
            self.poll_mobile_editor();
            self.active_editor_seen = false;
        }
        let content_size = ctx.content_rect().size();
        #[cfg(target_arch = "wasm32")]
        {
            let compact = content_size.x < COMPACT_WIDTH;
            if compact != self.compact {
                self.compact = compact;
                self.update_compact_style(ctx);
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            if self.last_content_size == Vec2::ZERO {
                self.last_content_size = content_size;
                self.compact = content_size.x < COMPACT_WIDTH;
                self.update_compact_style(ctx);
            } else if (content_size - self.last_content_size).length() > 0.5 {
                self.last_content_size = content_size;
                self.last_resize_at = Instant::now();
                self.resizing = true;
                // Downgrade immediately: the compact layout is safe at any
                // width, while the fixed-width desktop rows are not meant for
                // narrow windows.  Upgrading waits for the resize to settle.
                if content_size.x < COMPACT_WIDTH && !self.compact {
                    self.compact = true;
                    self.update_compact_style(ctx);
                }
                ctx.request_repaint_after(Duration::from_millis(50));
            } else if self.resizing {
                let elapsed = self.last_resize_at.elapsed();
                if elapsed >= Duration::from_millis(140) {
                    self.resizing = false;
                    let compact = content_size.x < COMPACT_WIDTH;
                    if compact != self.compact {
                        self.compact = compact;
                        self.update_compact_style(ctx);
                    }
                    ctx.request_repaint();
                } else {
                    ctx.request_repaint_after(Duration::from_millis(140) - elapsed);
                }
            }
        }
        let compact = self.compact;

        let theme_mix = ctx.animate_bool_with_time_and_easing(
            egui::Id::new("theme-blend"),
            self.dark,
            THEME_ANIMATION_SECS,
            egui::emath::easing::cubic_in_out,
        );
        if (theme_mix - self.theme_mix).abs() > 0.001 {
            self.theme_mix = theme_mix;
            self.apply_theme(ctx);
        }

        let command_enter =
            ctx.input(|input| input.modifiers.command && input.key_pressed(Key::Enter));
        if command_enter {
            self.parse();
        }

        let p = self.palette();
        let github_icon = self.github_icon(ctx);
        egui::Panel::top("header")
            .frame(
                egui::Frame::new()
                    .fill(p.card)
                    .stroke(Stroke::new(1.0, p.border))
                    .inner_margin(Margin::symmetric(
                        if compact { 12 } else { 20 },
                        if compact { 10 } else { 12 },
                    )),
            )
            .show(root, |ui| {
                ui.horizontal(|ui| {
                    if compact {
                        ui.label(
                            RichText::new("Errors Have Limits Too")
                                .size(19.0)
                                .strong()
                                .color(p.text),
                        );
                    } else {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("Errors Have Limits Too")
                                    .size(21.0)
                                    .strong()
                                    .color(p.text),
                            );
                            ui.label(
                                RichText::new(
                                    "symbolic error propagation · native Rust · no Python, no web view",
                                )
                                .small()
                                .color(p.muted),
                            );
                        });
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let response =
                            theme_switch(ui, self.dark, self.theme_mix, p.accent, compact)
                                .on_hover_text(if self.dark {
                                    "Switch to light mode"
                                } else {
                                    "Switch to dark mode"
                                });
                        let activated = response.clicked()
                            || (response.has_focus()
                                && ctx.input(|input| {
                                    input.key_pressed(Key::Space) || input.key_pressed(Key::Enter)
                                }));
                        if activated {
                            self.dark = !self.dark;
                            // The Typst scene cache is color-independent; the
                            // next frame recolors its meshes for the new theme.
                            // Clearing it here would force a full recompile.
                        }
                        ui.add_space(4.0);
                        let response = github_link_button(ui, &p, &github_icon)
                            .on_hover_text("View source on GitHub");
                        let activated = response.clicked()
                            || (response.has_focus()
                                && ctx.input(|input| {
                                    input.key_pressed(Key::Space) || input.key_pressed(Key::Enter)
                                }));
                        if activated {
                            ctx.open_url(egui::OpenUrl::new_tab(GITHUB_REPO_URL));
                        }
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(p.panel)
                    .inner_margin(Margin::same(if compact { 10 } else { 16 })),
            )
            .show(root, |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.content_width = ui.available_width();
                        self.input_card(ui);
                        if let Some(error) = self.parse_error.clone() {
                            self.error_card(ui, &error);
                        }
                        if self.parsed.is_some() {
                            let ctx = ui.ctx().clone();
                            self.export_toolbar(ui, &ctx);
                            self.equation_card(ui);
                            self.tabs_and_formula(ui);
                            self.symbol_table(ui);
                            self.calculate_row(ui);
                            self.result_card(ui);
                        } else if self.parse_error.is_none() {
                            ui.add_space(12.0);
                            ui.label(
                                RichText::new(
                                    "Type an equation and press Parse. Both the original notation and Typst math are accepted.",
                                )
                                .color(p.muted),
                            );
                        }
                        ui.add_space(18.0);
                        ui.separator();
                        ui.label(
                            RichText::new(if compact {
                                "symplex · Typst · egui"
                            } else {
                                "symplex for symbolic math · Typst for native vector typesetting · egui for the UI"
                            })
                            .small()
                            .color(p.muted),
                        );
                        ui.add_space(12.0);
                    });
            });

        if let Some(status) = &self.status {
            let remaining = Duration::from_secs(5).saturating_sub(status.at.elapsed());
            if remaining.is_zero() {
                self.status = None;
            } else {
                ctx.request_repaint_after(remaining);
            }
        }

        #[cfg(target_arch = "wasm32")]
        if self.active_editor.is_some() && !self.active_editor_seen {
            self.active_editor = None;
            crate::web::close_editor();
        }
    }

    fn equation_field(
        &mut self,
        ui: &mut egui::Ui,
        width: f32,
        height: f32,
        p: &Palette,
    ) -> (Response, bool, bool) {
        #[cfg(target_arch = "wasm32")]
        if self.mobile_editor {
            return self.mobile_equation_field(ui, width, height, p);
        }

        let hint = default_input(self.syntax);
        let (response, cleared) = styled_text_field(
            ui,
            &mut self.input,
            width,
            height,
            p.text,
            p.input_bg,
            p.border,
            p.accent,
            Some(hint),
        );
        sync_keyboard_mode(&response, false);
        let input_snapshot = self.input.clone();
        let mut parse = false;
        let mut clear = cleared;
        styled_context_menu(&response, p, |ui| {
            if ui.button("Copy equation").clicked() {
                ui.ctx().copy_text(input_snapshot.clone());
                ui.close();
            }
            if ui.button("Parse equation").clicked() {
                parse = true;
                ui.close();
            }
            ui.separator();
            if ui.button("Clear equation").clicked() {
                clear = true;
                ui.close();
            }
        });
        if response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
            parse = true;
        }
        (response, parse, clear)
    }

    #[cfg(target_arch = "wasm32")]
    fn mobile_equation_field(
        &mut self,
        ui: &mut egui::Ui,
        width: f32,
        height: f32,
        p: &Palette,
    ) -> (Response, bool, bool) {
        let active = self.active_editor.as_deref() == Some("equation");
        if active {
            self.active_editor_seen = true;
        }
        let hint = default_input(self.syntax);
        let result = mobile_text_field(
            ui,
            "equation",
            &mut self.input,
            width,
            height,
            false,
            Some(hint),
            p.text,
            p,
            active,
            true,
        );
        if result.opened {
            self.active_editor = Some("equation".to_string());
            self.active_editor_seen = true;
        }
        if result.cleared && active {
            self.active_editor = None;
            crate::web::close_editor();
        }
        (result.response, false, result.cleared)
    }

    fn input_card(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        let mut parse_clicked = false;
        let mut clear_clicked = false;
        let mut example: Option<(String, InputSyntax)> = None;
        let frame_width = self.inset_width(if self.compact { 10.0 } else { 12.0 });

        egui::Frame::new()
            .fill(p.input_panel)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(10)
            .inner_margin(Margin::same(if self.compact { 10 } else { 12 }))
            .show(ui, |ui| {
                ui.set_width(frame_width);
                ui.set_max_width(frame_width);
                if self.compact {
                    ui.label(RichText::new("Insert an equation").strong().color(p.text));
                    ui.add_space(2.0);
                    let width = ui.available_width();
                    let (_response, parse, clear) = self.equation_field(ui, width, 36.0, &p);
                    parse_clicked |= parse;
                    clear_clicked |= clear;
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let gap = ui.spacing().item_spacing.x;
                        let width = ((ui.available_width() - gap * 2.0) / 3.0).max(0.0);
                        if color_button(ui, "Parse", p.parse, p.parse_hover, Color32::WHITE, width)
                            .clicked()
                        {
                            parse_clicked = true;
                        }
                        if color_button(ui, "Clear", p.clear, p.clear_hover, p.clear_text, width)
                            .clicked()
                        {
                            clear_clicked = true;
                        }
                        menu_button(
                            ui,
                            "Examples",
                            p.examples,
                            p.examples_hover,
                            p.examples_text,
                            300.0,
                            width,
                            &p,
                            |ui| {
                                ui.set_max_width(
                                    (ui.ctx().content_rect().width() - 32.0).clamp(120.0, 430.0),
                                );
                                ui.label(
                                    RichText::new(format!("{} examples", self.syntax.label()))
                                        .small()
                                        .strong()
                                        .color(p.muted),
                                );
                                ui.separator();
                                for item in EXAMPLES {
                                    let source = item.source(self.syntax);
                                    let button = egui::Button::new(
                                        RichText::new(source).small().monospace(),
                                    )
                                    .wrap();
                                    if ui.add(button).clicked() {
                                        example = Some((source.to_string(), self.syntax));
                                        ui.close();
                                    }
                                }
                            },
                        );
                    });
                } else {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Insert an equation").strong().color(p.text));
                        let width = (ui.available_width() - 400.0).max(170.0);
                        let (_response, parse, clear) = self.equation_field(ui, width, 32.0, &p);
                        parse_clicked |= parse;
                        clear_clicked |= clear;
                        if color_button(ui, "Parse", p.parse, p.parse_hover, Color32::WHITE, 74.0)
                            .clicked()
                        {
                            parse_clicked = true;
                        }
                        if color_button(ui, "Clear", p.clear, p.clear_hover, p.clear_text, 72.0)
                            .clicked()
                        {
                            clear_clicked = true;
                        }
                        menu_button(
                            ui,
                            "Examples",
                            p.examples,
                            p.examples_hover,
                            p.examples_text,
                            330.0,
                            0.0,
                            &p,
                            |ui| {
                                ui.set_max_width(
                                    (ui.ctx().content_rect().width() - 32.0).clamp(120.0, 430.0),
                                );
                                ui.label(
                                    RichText::new(format!("{} examples", self.syntax.label()))
                                        .small()
                                        .strong()
                                        .color(p.muted),
                                );
                                ui.separator();
                                for item in EXAMPLES {
                                    let source = item.source(self.syntax);
                                    let button = egui::Button::new(
                                        RichText::new(source).small().monospace(),
                                    )
                                    .wrap();
                                    if ui.add(button).clicked() {
                                        example = Some((source.to_string(), self.syntax));
                                        ui.close();
                                    }
                                }
                            },
                        );
                    });
                }

                if self.compact {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Syntax").small().color(p.muted));
                        if let Some(syntax) = syntax_switch(ui, self.syntax, &p) {
                            self.syntax = syntax;
                        }
                    });
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!(
                                "{} · pasted LaTeX/Typst is auto-detected",
                                self.syntax.hint()
                            ))
                            .small()
                            .color(p.muted),
                        )
                        .wrap(),
                    );
                    if let Some(error) = self.math.error() {
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("render error: {error}"))
                                    .small()
                                    .color(p.error),
                            )
                            .wrap(),
                        );
                    }
                } else {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Syntax").small().color(p.muted));
                        if let Some(syntax) = syntax_switch(ui, self.syntax, &p) {
                            self.syntax = syntax;
                        }
                        ui.label(
                            RichText::new(format!(
                                "{} · pasted LaTeX/Typst is auto-detected",
                                self.syntax.hint()
                            ))
                            .small()
                            .color(p.muted),
                        );
                        if let Some(error) = self.math.error() {
                            ui.separator();
                            ui.label(
                                RichText::new(format!("render error: {error}"))
                                    .small()
                                    .color(p.error),
                            );
                        }
                    });
                }
            });

        if clear_clicked {
            self.clear();
        } else if let Some((equation, syntax)) = example {
            self.input = equation;
            self.syntax = syntax;
            self.parse();
        } else if parse_clicked {
            self.parse();
        }
    }

    fn error_card(&mut self, ui: &mut egui::Ui, message: &str) {
        let p = self.palette();
        let width = self.inset_width(if self.compact { 10.0 } else { 12.0 });
        egui::Frame::new()
            .fill(if self.dark {
                Color32::from_rgb(60, 32, 34)
            } else {
                Color32::from_rgb(255, 240, 240)
            })
            .stroke(Stroke::new(1.0, p.error))
            .corner_radius(10)
            .inner_margin(Margin::same(if self.compact { 10 } else { 12 }))
            .show(ui, |ui| {
                ui.set_width(width);
                ui.set_max_width(width);
                ui.label(
                    RichText::new("Could not parse the equation")
                        .strong()
                        .color(p.error),
                );
                ui.label(RichText::new(message).color(p.error));
            });
    }

    fn export_toolbar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = self.palette();
        let mut action = None;
        ui.add_space(if self.compact { 4.0 } else { 8.0 });

        if self.compact {
            ui.vertical_centered(|ui| {
                menu_button(
                    ui,
                    "Export…",
                    p.button,
                    p.button_hover,
                    p.text,
                    300.0,
                    156.0,
                    &p,
                    |ui| {
                        ui.set_max_width(
                            (ui.ctx().content_rect().width() - 32.0).clamp(160.0, 320.0),
                        );
                        if let Some(selected) = export_menu_items(ui, true) {
                            action = Some(selected);
                        }
                    },
                );
            });
        } else {
            let mut left = f32::INFINITY;
            let mut right = f32::NEG_INFINITY;
            ui.horizontal(|ui| {
                ui.add_space(((ui.available_width() - self.export_bar_width) / 2.0).max(0.0));
                let copy =
                    color_button(ui, "Copy LaTeX code", p.button, p.button_hover, p.text, 0.0)
                        .on_hover_text("Copy a complete LaTeX document to the clipboard");
                left = left.min(copy.rect.left());
                right = right.max(copy.rect.right());
                if copy.clicked() {
                    action = Some(Action::CopyLatex);
                }

                let copy_typst =
                    color_button(ui, "Copy Typst code", p.button, p.button_hover, p.text, 0.0)
                        .on_hover_text("Copy a complete Typst document to the clipboard");
                left = left.min(copy_typst.rect.left());
                right = right.max(copy_typst.rect.right());
                if copy_typst.clicked() {
                    action = Some(Action::CopyTypst);
                }

                let save =
                    color_button(ui, "Save LaTeX file", p.button, p.button_hover, p.text, 0.0);
                left = left.min(save.rect.left());
                right = right.max(save.rect.right());
                if save.clicked() {
                    action = Some(Action::SaveLatex);
                }

                #[cfg(not(target_arch = "wasm32"))]
                {
                    let pdf =
                        color_button(ui, "Save as PDF", p.button, p.button_hover, p.text, 0.0);
                    left = left.min(pdf.rect.left());
                    right = right.max(pdf.rect.right());
                    if pdf.clicked() {
                        action = Some(Action::SavePdf);
                    }
                }

                let more = menu_button(
                    ui,
                    "More",
                    p.button,
                    p.button_hover,
                    p.text,
                    230.0,
                    0.0,
                    &p,
                    |ui| {
                        if let Some(selected) = export_menu_items(ui, false) {
                            action = Some(selected);
                        }
                    },
                );
                left = left.min(more.rect.left());
                right = right.max(more.rect.right());
            });
            if right.is_finite() && right > left {
                self.export_bar_width = right - left;
            }
        }

        if let Some(status) = &self.status {
            if status.at.elapsed() < Duration::from_secs(5) {
                let color = if status.error { p.error } else { p.ok };
                if self.compact {
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new(&status.message).small().color(color));
                    });
                } else {
                    ui.label(RichText::new(&status.message).small().color(color));
                }
            }
        }
        if let Some(action) = action {
            self.run_action(action, ctx);
        }
    }

    fn run_action(&mut self, action: Action, ctx: &egui::Context) {
        let Some(parsed) = self.parsed.clone() else {
            return;
        };
        let latex = export::latex_document(&parsed, self.calc);
        let result = (|| -> Result<(), String> {
            match action {
                Action::CopyLatex => {
                    ctx.copy_text(latex);
                    self.set_status("LaTeX document copied to the clipboard", false);
                }
                Action::CopyTypst => {
                    let typst = export::typst_document(&parsed, self.calc)?;
                    ctx.copy_text(typst);
                    self.set_status("Typst document copied to the clipboard", false);
                }
                Action::CopyPng => {
                    self.copy_png()?;
                    self.set_status("PNG image copied to the clipboard", false);
                }
                Action::SaveLatex => {
                    if let Some(path) =
                        export::save_text("equation.tex", "tex", "LaTeX document", &latex)?
                    {
                        self.set_status(format!("Saved {}", path.display()), false);
                    }
                }
                Action::SaveTypst => {
                    let typst = export::typst_document(&parsed, self.calc)?;
                    if let Some(path) =
                        export::save_text("equation.typ", "typ", "Typst document", &typst)?
                    {
                        self.set_status(format!("Saved {}", path.display()), false);
                    }
                }
                Action::SaveSvg => {
                    let svg =
                        self.math
                            .svg(&self.current_formula().unwrap_or_default(), 24, true)?;
                    if let Some(path) = export::save_text("equation.svg", "svg", "SVG image", &svg)?
                    {
                        self.set_status(format!("Saved {}", path.display()), false);
                    }
                }
                Action::SavePng => {
                    let png =
                        self.math
                            .png(&self.current_formula().unwrap_or_default(), 24, true)?;
                    if let Some(path) =
                        export::save_bytes("equation.png", "png", "PNG image", &png)?
                    {
                        self.set_status(format!("Saved {}", path.display()), false);
                    }
                }
                Action::SavePdf => self.save_pdf_dialog(&latex, &parsed)?,
            }
            Ok(())
        })();

        if let Err(error) = result {
            self.set_status(error, true);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn copy_png(&mut self) -> Result<(), String> {
        let formula = self
            .current_formula()
            .ok_or_else(|| "nothing to copy".to_string())?;
        let png = self.math.png(&formula, 24, true)?;
        let image = image::load_from_memory(&png)
            .map_err(|e| format!("could not decode the rendered image: {e}"))?;
        let rgba = image.to_rgba8();
        let (width, height) = rgba.dimensions();
        if self.clipboard.is_none() {
            self.clipboard = Some(
                arboard::Clipboard::new()
                    .map_err(|e| format!("could not open the system clipboard: {e}"))?,
            );
        }
        self.clipboard
            .as_mut()
            .expect("clipboard was just created")
            .set_image(arboard::ImageData {
                width: width as usize,
                height: height as usize,
                bytes: std::borrow::Cow::Owned(rgba.into_raw()),
            })
            .map_err(|e| format!("could not copy the image: {e}"))
    }

    #[cfg(target_arch = "wasm32")]
    fn copy_png(&mut self) -> Result<(), String> {
        Err("clipboard images are not available in the browser; use Save PNG".to_string())
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn save_pdf_dialog(&mut self, latex: &str, parsed: &ParsedEquation) -> Result<(), String> {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .set_file_name("equation.pdf")
            .save_file()
        {
            let typst = export::typst_document(parsed, self.calc).unwrap_or_default();
            let engine = export::save_pdf(latex, &typst, &path)?;
            self.set_status(format!("Saved {} (via {engine})", path.display()), false);
        }
        Ok(())
    }

    #[cfg(target_arch = "wasm32")]
    fn save_pdf_dialog(&mut self, _latex: &str, _parsed: &ParsedEquation) -> Result<(), String> {
        Err("PDF export is not available in the browser".to_string())
    }

    fn equation_card(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        let Some(parsed) = &self.parsed else {
            return;
        };
        let equation = parsed.equation_latex.clone();
        let simplified = parsed.equation_simplified_latex.clone();
        let width = self.card_width();
        self.card().show(ui, |ui| {
            ui.set_width(width);
            ui.set_max_width(width);
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new("Parsed Equation")
                        .small()
                        .strong()
                        .color(p.muted),
                );
                let response = self
                    .math
                    .show_with_max_width(ui, &equation, 28, true, Some(width));
                formula_context_menu(ui, &response, &equation, &p, None);
                if let Some(simplified) = simplified {
                    ui.label(RichText::new("Simplified").small().color(p.muted));
                    let response =
                        self.math
                            .show_with_max_width(ui, &simplified, 22, true, Some(width));
                    formula_context_menu(ui, &response, &simplified, &p, None);
                }
            });
        });
    }

    fn tabs_and_formula(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        let Some(parsed) = &self.parsed else {
            return;
        };

        let mut selected = None;
        ui.add_space(4.0);
        if self.compact {
            ui.horizontal(|ui| {
                ui.label(RichText::new("View").small().color(p.muted));
                egui::ComboBox::from_id_salt("compact-tab")
                    .selected_text(self.tab.label())
                    .width((ui.available_width() - 4.0).max(120.0))
                    .show_ui(ui, |ui| {
                        for tab in Tab::ALL {
                            if ui.selectable_label(self.tab == tab, tab.label()).clicked() {
                                selected = Some(tab);
                                ui.close();
                            }
                        }
                    });
            });
        } else {
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                for tab in Tab::ALL {
                    let active = self.tab == tab;
                    let color = if active { p.accent } else { p.muted };
                    let response = ui.add(
                        egui::Button::new(RichText::new(tab.label()).strong().color(color))
                            .frame(false)
                            .min_size(Vec2::new(88.0, 30.0)),
                    );
                    if active {
                        ui.painter().line_segment(
                            [
                                egui::pos2(response.rect.left() + 6.0, response.rect.bottom()),
                                egui::pos2(response.rect.right() - 6.0, response.rect.bottom()),
                            ],
                            Stroke::new(2.5, p.accent),
                        );
                    }
                    if response.clicked() {
                        selected = Some(tab);
                    }
                }
            });
        }
        if let Some(tab) = selected {
            if self.tab != tab {
                self.tab = tab;
                // Keep only the active tab's rendered formulas in memory.
                self.math.clear();
            }
        }
        ui.separator();

        let prefix = parsed.error_prefix_latex();
        let formula = match self.tab {
            Tab::Basic => format!("{prefix}{}", parsed.error_basic_latex),
            Tab::Simplified => format!("{prefix}{}", parsed.error_simplified_latex),
            Tab::Construction => format!("{prefix}{}", parsed.error_construction_latex),
            Tab::Parts => format!("{prefix}{}", parsed.error_basic_latex),
        };
        let parts = parsed.diff_parts_latex.clone();
        let part_sum = if parts.is_empty() {
            String::new()
        } else {
            let terms = (1..=parts.len())
                .map(|index| format!("\\Delta_{{{index}}}^2"))
                .collect::<Vec<_>>()
                .join(" + ");
            format!("{prefix}\\sqrt{{{terms}}}")
        };

        let mut action = None;
        let width = self.card_width();
        self.card().show(ui, |ui| {
            ui.set_width(width);
            ui.set_max_width(width);
            if self.tab == Tab::Parts {
                if parts.is_empty() {
                    ui.label(RichText::new("This equation has no variables.").color(p.muted));
                }
                for (index, part) in parts.iter().enumerate() {
                    let part_formula = format!("\\Delta_{{{}}} = {part}", index + 1);
                    let response =
                        self.math
                            .show_with_max_width(ui, &part_formula, 21, true, Some(width));
                    formula_context_menu(ui, &response, &part_formula, &p, None);
                }
                if !part_sum.is_empty() {
                    ui.separator();
                    let response =
                        self.math
                            .show_with_max_width(ui, &part_sum, 21, true, Some(width));
                    formula_context_menu(ui, &response, &part_sum, &p, None);
                }
            } else {
                ui.vertical_centered(|ui| {
                    let response =
                        self.math
                            .show_with_max_width(ui, &formula, 28, true, Some(width));
                    formula_context_menu(ui, &response, &formula, &p, Some(&mut action));
                });
                if self.tab == Tab::Simplified
                    && parsed.error_simplified_latex == parsed.error_basic_latex
                {
                    ui.label(
                        RichText::new("The expression is already in its simplest form.")
                            .small()
                            .color(p.muted),
                    );
                }
            }
            ui.add_space(4.0);
            ui.collapsing("LaTeX source", |ui| {
                ui.horizontal(|ui| {
                    if color_button(ui, "Copy formula", p.button, p.button_hover, p.text, 0.0)
                        .clicked()
                    {
                        ui.ctx().copy_text(formula.clone());
                    }
                });
                ui.add(egui::Label::new(RichText::new(&formula).monospace().small()).wrap());
            });
            ui.collapsing("Typst source", |ui| {
                match export::latex_to_typst(&formula) {
                    Ok(typst) => {
                        let typst = format!("$ {typst} $");
                        ui.horizontal(|ui| {
                            if color_button(
                                ui,
                                "Copy formula",
                                p.button,
                                p.button_hover,
                                p.text,
                                0.0,
                            )
                            .clicked()
                            {
                                ui.ctx().copy_text(typst.clone());
                            }
                        });
                        ui.add(egui::Label::new(RichText::new(&typst).monospace().small()).wrap());
                    }
                    Err(error) => {
                        ui.label(RichText::new(error).small().color(p.error));
                    }
                }
            });
        });
        if let Some(action) = action {
            self.run_action(action, ui.ctx());
        }
    }

    fn compact_symbol_table(&mut self, ui: &mut egui::Ui, symbols: &[SymbolDef]) {
        let p = self.palette();
        let mut changed = false;
        let width = self.card_width();
        self.card().show(ui, |ui| {
            ui.set_width(width);
            ui.set_max_width(width);
            ui.label(
                RichText::new("Variables and uncertainties")
                    .strong()
                    .color(p.text),
            );
            ui.add_space(4.0);

            let math = &mut self.math;
            let rows = &mut self.rows;
            let mobile_editor = self.mobile_editor;
            let active_editor = &mut self.active_editor;
            let active_editor_seen = &mut self.active_editor_seen;
            for (index, (symbol, row)) in symbols.iter().zip(rows.iter_mut()).enumerate() {
                let background = if index % 2 == 0 { p.row_even } else { p.card };
                egui::Frame::new()
                    .fill(background)
                    .corner_radius(5)
                    .inner_margin(Margin::symmetric(8, 8))
                    .show(ui, |ui| {
                        math.show_with_max_width(
                            ui,
                            &symbol.latex,
                            18,
                            false,
                            Some(ui.available_width()),
                        );
                        ui.add_space(4.0);
                        let gap = ui.spacing().item_spacing.x;
                        let column_width = ((ui.available_width() - gap) / 2.0).max(72.0);
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.set_width(column_width);
                                ui.label(RichText::new("Value").small().color(p.muted));
                                let value_valid =
                                    parse_number(&row.value).is_some_and(|v| v >= 0.0);
                                let id = format!("v:{}", symbol.name);
                                let response = numeric_field(
                                    ui,
                                    &id,
                                    &mut row.value,
                                    column_width,
                                    36.0,
                                    if value_valid { p.text } else { p.error },
                                    &p,
                                    mobile_editor,
                                    active_editor,
                                    active_editor_seen,
                                );
                                styled_context_menu(&response, &p, |ui| {
                                    if ui.button("Copy value").clicked() {
                                        ui.ctx().copy_text(row.value.clone());
                                        ui.close();
                                    }
                                    if ui.button("Clear value").clicked() {
                                        row.value.clear();
                                        changed = true;
                                        ui.close();
                                    }
                                    if ui.button("Reset value to 1").clicked() {
                                        row.value = "1".to_string();
                                        changed = true;
                                        ui.close();
                                    }
                                });
                                changed |= response.changed();
                            });
                            ui.vertical(|ui| {
                                ui.set_width(column_width);
                                ui.label(RichText::new("Uncertainty").small().color(p.muted));
                                let error_valid =
                                    parse_number(&row.error).is_some_and(|e| e >= 0.0);
                                let id = format!("e:{}", symbol.name);
                                let response = numeric_field(
                                    ui,
                                    &id,
                                    &mut row.error,
                                    column_width,
                                    36.0,
                                    if error_valid { p.text } else { p.error },
                                    &p,
                                    mobile_editor,
                                    active_editor,
                                    active_editor_seen,
                                );
                                styled_context_menu(&response, &p, |ui| {
                                    if ui.button("Copy uncertainty").clicked() {
                                        ui.ctx().copy_text(row.error.clone());
                                        ui.close();
                                    }
                                    if ui.button("Clear uncertainty").clicked() {
                                        row.error.clear();
                                        changed = true;
                                        ui.close();
                                    }
                                    if ui.button("Reset uncertainty to 0.1").clicked() {
                                        row.error = "0.1".to_string();
                                        changed = true;
                                        ui.close();
                                    }
                                });
                                changed |= response.changed();
                            });
                        });
                    });
                ui.add_space(6.0);
            }
            ui.label(
                RichText::new("Values and uncertainties must be zero or positive.")
                    .small()
                    .color(p.muted),
            );
        });

        if changed {
            self.calc = None;
            self.calc_error = None;
        }
    }

    fn symbol_table(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        let Some(parsed) = &self.parsed else {
            return;
        };
        let symbols: Vec<SymbolDef> = parsed.symbols.clone();
        if symbols.is_empty() {
            return;
        }

        if self.compact {
            self.compact_symbol_table(ui, &symbols);
            return;
        }

        let mut changed = false;
        let width = self.card_width();
        self.card().show(ui, |ui| {
            ui.set_width(width);
            ui.set_max_width(width);
            ui.label(
                RichText::new("Variables and uncertainties")
                    .strong()
                    .color(p.text),
            );
            ui.add_space(4.0);

            let variable_width = 92.0;
            let field_width = 190.0;
            let pair_gap = 34.0;
            let table_width = variable_width * 2.0 + field_width * 2.0 + pair_gap;
            let pad = ((ui.available_width() - table_width) / 2.0).max(0.0);

            ui.horizontal(|ui| {
                ui.add_space(pad);
                fixed_label(ui, "Variable", variable_width, p.muted);
                fixed_label(ui, "Value", field_width, p.muted);
                ui.add_space(pair_gap);
                fixed_label(ui, "Uncertainty", variable_width, p.muted);
                fixed_label(ui, "Value", field_width, p.muted);
            });
            ui.separator();

            let math = &mut self.math;
            let rows = &mut self.rows;
            let mobile_editor = self.mobile_editor;
            let active_editor = &mut self.active_editor;
            let active_editor_seen = &mut self.active_editor_seen;
            for (index, (symbol, row)) in symbols.iter().zip(rows.iter_mut()).enumerate() {
                let background = if index % 2 == 0 { p.row_even } else { p.card };
                egui::Frame::new()
                    .fill(background)
                    .corner_radius(5)
                    .inner_margin(Margin::symmetric(6, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.add_space(pad);
                            let response = math.show_with_max_width(
                                ui,
                                &symbol.latex,
                                18,
                                false,
                                Some((variable_width - 8.0).max(20.0)),
                            );
                            ui.add_space((variable_width - response.rect.width()).max(8.0));
                            let value_valid = parse_number(&row.value).is_some_and(|v| v >= 0.0);
                            let value_id = format!("v:{}", symbol.name);
                            let value_response = numeric_field(
                                ui,
                                &value_id,
                                &mut row.value,
                                field_width,
                                30.0,
                                if value_valid { p.text } else { p.error },
                                &p,
                                mobile_editor,
                                active_editor,
                                active_editor_seen,
                            );
                            styled_context_menu(&value_response, &p, |ui| {
                                if ui.button("Copy value").clicked() {
                                    ui.ctx().copy_text(row.value.clone());
                                    ui.close();
                                }
                                if ui.button("Clear value").clicked() {
                                    row.value.clear();
                                    changed = true;
                                    ui.close();
                                }
                                if ui.button("Reset value to 1").clicked() {
                                    row.value = "1".to_string();
                                    changed = true;
                                    ui.close();
                                }
                            });
                            changed |= value_response.changed();

                            ui.add_space(pair_gap);
                            let response = math.show_with_max_width(
                                ui,
                                &symbol.error_latex,
                                18,
                                false,
                                Some((variable_width - 8.0).max(20.0)),
                            );
                            ui.add_space((variable_width - response.rect.width()).max(8.0));
                            let error_valid = parse_number(&row.error).is_some_and(|e| e >= 0.0);
                            let error_id = format!("e:{}", symbol.name);
                            let error_response = numeric_field(
                                ui,
                                &error_id,
                                &mut row.error,
                                field_width,
                                30.0,
                                if error_valid { p.text } else { p.error },
                                &p,
                                mobile_editor,
                                active_editor,
                                active_editor_seen,
                            );
                            styled_context_menu(&error_response, &p, |ui| {
                                if ui.button("Copy uncertainty").clicked() {
                                    ui.ctx().copy_text(row.error.clone());
                                    ui.close();
                                }
                                if ui.button("Clear uncertainty").clicked() {
                                    row.error.clear();
                                    changed = true;
                                    ui.close();
                                }
                                if ui.button("Reset uncertainty to 0.1").clicked() {
                                    row.error = "0.1".to_string();
                                    changed = true;
                                    ui.close();
                                }
                            });
                            changed |= error_response.changed();
                        });
                    });
                ui.add_space(4.0);
            }
            ui.label(
                RichText::new("Values and uncertainties must be zero or positive.")
                    .small()
                    .color(p.muted),
            );
        });

        if changed {
            self.calc = None;
            self.calc_error = None;
        }
    }

    fn calculate_row(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        let valid = self.rows.iter().all(row_is_valid);
        let mut clicked = false;
        ui.vertical_centered(|ui| {
            let width = if self.compact { 220.0 } else { 130.0 };
            if color_button(ui, "Calculate", p.button, p.button_hover, p.text, width).clicked() {
                clicked = true;
            }
            if !valid {
                ui.label(
                    RichText::new("Enter finite, non-negative values and uncertainties first.")
                        .small()
                        .color(p.error),
                );
            }
        });
        if clicked {
            self.calculate();
        }
    }

    fn result_card(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        if let Some(error) = self.calc_error.clone() {
            egui::Frame::new()
                .fill(if self.dark {
                    Color32::from_rgb(60, 32, 34)
                } else {
                    Color32::from_rgb(255, 240, 240)
                })
                .stroke(Stroke::new(1.0, p.error))
                .corner_radius(10)
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.label(RichText::new(error).color(p.error));
                });
        }
        let Some(calc) = self.calc else {
            return;
        };
        let Some(parsed) = &self.parsed else {
            return;
        };
        let latex = parsed.result_latex(calc);
        let raw = format!("value = {:?}   uncertainty = {:?}", calc.value, calc.error);
        let width = self.inset_width(if self.compact { 12.0 } else { 16.0 });
        egui::Frame::new()
            .fill(p.result_bg)
            .stroke(Stroke::new(1.0, p.result_border))
            .corner_radius(10)
            .inner_margin(Margin::same(if self.compact { 12 } else { 16 }))
            .show(ui, |ui| {
                ui.set_width(width);
                ui.set_max_width(width);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("Result").strong().color(p.result_text));
                    let response = self
                        .math
                        .show_with_max_width(ui, &latex, 26, true, Some(width));
                    formula_context_menu(ui, &response, &latex, &p, None);
                    let raw_response =
                        ui.add(egui::Label::new(RichText::new(&raw).small().color(p.muted)).wrap());
                    styled_context_menu(&raw_response, &p, |ui| {
                        if ui.button("Copy value and uncertainty").clicked() {
                            ui.ctx().copy_text(raw.clone());
                            ui.close();
                        }
                    });
                });
            });
    }

    fn current_formula(&self) -> Option<String> {
        let parsed = self.parsed.as_ref()?;
        let prefix = parsed.error_prefix_latex();
        Some(match self.tab {
            Tab::Basic | Tab::Parts => format!("{prefix}{}", parsed.error_basic_latex),
            Tab::Simplified => format!("{prefix}{}", parsed.error_simplified_latex),
            Tab::Construction => format!("{prefix}{}", parsed.error_construction_latex),
        })
    }
}

impl eframe::App for ErrorApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        #[cfg(not(target_arch = "wasm32"))]
        self.poll_mcp();
        self.frame_ui(ui, &ctx);
        self.save_if_changed(frame.storage_mut());
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.write_settings(storage);
    }
}

fn color_button(
    ui: &mut egui::Ui,
    label: &str,
    fill: Color32,
    hover: Color32,
    text: Color32,
    min_width: f32,
) -> Response {
    ui.scope(|ui| {
        let widgets = &mut ui.style_mut().visuals.widgets;
        widgets.inactive.weak_bg_fill = fill;
        widgets.inactive.bg_fill = fill;
        widgets.hovered.weak_bg_fill = hover;
        widgets.hovered.bg_fill = hover;
        widgets.active.weak_bg_fill = hover;
        widgets.active.bg_fill = hover;
        widgets.open.weak_bg_fill = fill;
        widgets.open.bg_fill = fill;
        for widget in [
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
            &mut widgets.open,
        ] {
            widget.fg_stroke.color = text;
            widget.corner_radius = 6.into();
            widget.bg_stroke = Stroke::NONE;
        }
        ui.add(
            egui::Button::new(RichText::new(label).strong().color(text)).min_size(Vec2::new(
                min_width,
                if ui.ctx().content_rect().width() < COMPACT_WIDTH {
                    36.0
                } else {
                    32.0
                },
            )),
        )
    })
    .inner
}

fn syntax_switch(ui: &mut egui::Ui, syntax: InputSyntax, p: &Palette) -> Option<InputSyntax> {
    let size = Vec2::new(
        216.0,
        if ui.ctx().content_rect().width() < COMPACT_WIDTH {
            34.0
        } else {
            30.0
        },
    );
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::RadioGroup,
            ui.is_enabled(),
            "Input syntax",
        )
    });
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let target = syntax.index() as f32;
    let position = ui
        .ctx()
        .animate_value_with_time(response.id.with("thumb"), target, 0.18);
    let radius = rect.height() * 0.5;
    let pad = 3.0;
    let segment_width = (rect.width() - pad * 2.0) / InputSyntax::ALL.len() as f32;
    let thumb_height = rect.height() - pad * 2.0;
    let segment_rect = |index: usize| {
        egui::Rect::from_min_size(
            egui::pos2(
                rect.left() + pad + segment_width * index as f32,
                rect.top() + pad,
            ),
            Vec2::new(segment_width, thumb_height),
        )
    };

    let painter = ui.painter();
    painter.rect_filled(rect, radius, p.input_bg);
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(if response.has_focus() { 2.0 } else { 1.0 }, {
            if response.has_focus() {
                p.accent
            } else {
                p.border
            }
        }),
        egui::StrokeKind::Inside,
    );

    if let Some(pointer) = response.hover_pos() {
        let hovered = (((pointer.x - rect.left() - pad) / segment_width).floor() as isize)
            .clamp(0, InputSyntax::ALL.len() as isize - 1) as usize;
        if hovered != syntax.index() {
            painter.rect_filled(
                segment_rect(hovered),
                thumb_height * 0.5,
                p.button_hover.gamma_multiply(0.6),
            );
        }
    }

    let thumb = egui::Rect::from_min_size(
        egui::pos2(
            rect.left() + pad + segment_width * position,
            rect.top() + pad,
        ),
        Vec2::new(segment_width, thumb_height),
    );
    painter.rect_filled(thumb, thumb_height * 0.5, p.accent);

    let active_text = if p.panel.r() < 128 {
        p.panel
    } else {
        Color32::WHITE
    };
    let font = egui::FontId::proportional(10.5);
    for (index, option) in InputSyntax::ALL.iter().enumerate() {
        let color = if index == syntax.index() {
            active_text
        } else {
            p.muted
        };
        painter.text(
            egui::pos2(
                rect.left() + pad + segment_width * (index as f32 + 0.5),
                rect.center().y,
            ),
            egui::Align2::CENTER_CENTER,
            option.label(),
            font.clone(),
            color,
        );
    }

    let mut selected = None;
    if response.clicked() {
        if let Some(pointer) = response.interact_pointer_pos() {
            let index = (((pointer.x - rect.left() - pad) / segment_width).floor() as isize)
                .clamp(0, InputSyntax::ALL.len() as isize - 1) as usize;
            selected = Some(InputSyntax::ALL[index]);
        }
    }
    if response.has_focus() {
        let (left, right, advance) = ui.input(|input| {
            (
                input.key_pressed(Key::ArrowLeft),
                input.key_pressed(Key::ArrowRight),
                input.key_pressed(Key::Space) || input.key_pressed(Key::Enter),
            )
        });
        if left || right || advance {
            let delta = if left { -1 } else { 1 };
            let index = (syntax.index() as isize + delta)
                .rem_euclid(InputSyntax::ALL.len() as isize) as usize;
            selected = Some(InputSyntax::ALL[index]);
        }
    }

    response.on_hover_text("Input syntax");
    selected
}

fn github_link_button(ui: &mut egui::Ui, p: &Palette, icon: &egui::TextureHandle) -> Response {
    let size = Vec2::splat(34.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Link, ui.is_enabled(), "GitHub repository")
    });
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let hovered = response.hovered();
    let focused = response.has_focus();
    let painter = ui.painter();
    let radius = 10.0;
    painter.rect_filled(
        rect,
        radius,
        if hovered { p.button_hover } else { p.button },
    );
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(
            if focused { 2.0 } else { 1.0 },
            if hovered || focused {
                p.accent
            } else {
                p.border
            },
        ),
        egui::StrokeKind::Inside,
    );

    let icon_rect = egui::Rect::from_center_size(rect.center(), Vec2::splat(18.0));
    painter.image(
        icon.id(),
        icon_rect,
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        if hovered || focused { p.text } else { p.muted },
    );

    response
}

fn theme_switch(
    ui: &mut egui::Ui,
    dark: bool,
    mix: f32,
    accent: Color32,
    compact: bool,
) -> Response {
    let size = Vec2::new(if compact { 56.0 } else { 96.0 }, 34.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Checkbox,
            ui.is_enabled(),
            dark,
            "Dark mode",
        )
    });
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let light = Palette::for_theme(false);
    let dark_palette = Palette::for_theme(true);
    let blend = |a: Color32, b: Color32| a.lerp_to_gamma(b, mix);

    let track = blend(light.button, dark_palette.input_bg);
    let border = blend(light.border, dark_palette.border);
    let thumb = blend(Color32::WHITE, dark_palette.button_hover);
    let icon_color = blend(light.muted, dark_palette.text);
    let radius = rect.height() * 0.5;
    let painter = ui.painter();

    painter.rect_filled(rect, radius, track);
    let border_width = if response.has_focus() { 2.0 } else { 1.0 };
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(
            border_width,
            if response.has_focus() { accent } else { border },
        ),
        egui::StrokeKind::Inside,
    );

    let inset = 3.0;
    let thumb_radius = radius - inset;
    let center = egui::pos2(
        egui::lerp(
            (rect.left() + inset + thumb_radius)..=(rect.right() - inset - thumb_radius),
            mix,
        ),
        rect.center().y,
    );
    painter.circle_filled(
        center + Vec2::new(0.0, 1.5),
        thumb_radius,
        Color32::from_black_alpha(egui::lerp(28.0..=70.0, mix) as u8),
    );
    painter.circle_filled(center, thumb_radius, thumb);
    painter.circle_stroke(center, thumb_radius, Stroke::new(1.0, border));

    if !compact {
        let label_color = if response.hovered() {
            blend(light.text, dark_palette.text)
        } else {
            blend(light.muted, dark_palette.muted)
        };
        let label_x = rect.center().x + (1.0 - 2.0 * mix) * (radius - 1.5);
        let label_font = egui::FontId::proportional(9.0);
        let label_alpha = ((mix * 2.0 - 1.0).abs() * 255.0) as u8;
        let [r, g, b, _] = label_color.to_array();
        let label_color = Color32::from_rgba_unmultiplied(r, g, b, label_alpha);
        let (first_line, second_line) = if dark {
            ("DARK", "MODE")
        } else {
            ("LIGHT", "MODE")
        };
        painter.text(
            egui::pos2(label_x, rect.center().y - 5.0),
            egui::Align2::CENTER_CENTER,
            first_line,
            label_font.clone(),
            label_color,
        );
        painter.text(
            egui::pos2(label_x, rect.center().y + 5.0),
            egui::Align2::CENTER_CENTER,
            second_line,
            label_font,
            label_color,
        );
    }

    if mix < 0.5 {
        draw_sun(painter, center, thumb_radius, icon_color);
    } else {
        draw_moon(painter, center, thumb_radius, icon_color, thumb);
    }

    response
}

fn draw_sun(painter: &egui::Painter, center: egui::Pos2, thumb_radius: f32, color: Color32) {
    let radius = thumb_radius * 0.36;
    let stroke = Stroke::new(1.5, color);
    painter.circle_stroke(center, radius, stroke);
    for index in 0..8 {
        let angle = index as f32 * std::f32::consts::TAU / 8.0;
        let direction = Vec2::new(angle.cos(), angle.sin());
        painter.line_segment(
            [
                center + direction * (radius + 2.0),
                center + direction * (radius + 4.5),
            ],
            stroke,
        );
    }
}

fn draw_moon(
    painter: &egui::Painter,
    center: egui::Pos2,
    thumb_radius: f32,
    color: Color32,
    thumb: Color32,
) {
    let radius = thumb_radius * 0.46;
    painter.circle_filled(center, radius, color);
    painter.circle_filled(
        center + Vec2::new(radius * 0.45, -radius * 0.40),
        radius * 0.95,
        thumb,
    );

    let sparkle = center + Vec2::new(thumb_radius * 0.52, -thumb_radius * 0.52);
    let size = thumb_radius * 0.20;
    let points = vec![
        sparkle + Vec2::new(0.0, -size),
        sparkle + Vec2::new(size * 0.32, -size * 0.32),
        sparkle + Vec2::new(size, 0.0),
        sparkle + Vec2::new(size * 0.32, size * 0.32),
        sparkle + Vec2::new(0.0, size),
        sparkle + Vec2::new(-size * 0.32, size * 0.32),
        sparkle + Vec2::new(-size, 0.0),
        sparkle + Vec2::new(-size * 0.32, -size * 0.32),
    ];
    painter.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
}

#[allow(clippy::too_many_arguments)]
fn menu_button(
    ui: &mut egui::Ui,
    label: &str,
    fill: Color32,
    hover: Color32,
    text: Color32,
    estimated_width: f32,
    button_width: f32,
    palette: &Palette,
    add_contents: impl FnOnce(&mut egui::Ui),
) -> Response {
    let response = color_button(ui, label, fill, hover, text, button_width);
    let aligns_right =
        response.rect.right() + estimated_width > ui.ctx().content_rect().right() - 8.0;
    let align = if aligns_right {
        egui::RectAlign::BOTTOM_END
    } else {
        egui::RectAlign::BOTTOM_START
    };
    egui::Popup::menu(&response)
        .align(align)
        .gap(4.0)
        .frame(popup_frame(palette))
        .show(|ui| {
            style_popup(ui, palette);
            add_contents(ui);
        });
    response
}

fn export_menu_items(ui: &mut egui::Ui, include_primary: bool) -> Option<Action> {
    let mut action = None;
    if include_primary {
        if ui.button("Copy LaTeX document").clicked() {
            action = Some(Action::CopyLatex);
            ui.close();
        }
        if ui.button("Copy Typst document").clicked() {
            action = Some(Action::CopyTypst);
            ui.close();
        }
        if ui.button("Save LaTeX document (.tex)").clicked() {
            action = Some(Action::SaveLatex);
            ui.close();
        }
        ui.separator();
    }
    if ui.button("Save Typst document (.typ)").clicked() {
        action = Some(Action::SaveTypst);
        ui.close();
    }
    ui.separator();
    #[cfg(not(target_arch = "wasm32"))]
    if ui.button("Copy equation as PNG").clicked() {
        action = Some(Action::CopyPng);
        ui.close();
    }
    if ui.button("Save equation as PNG").clicked() {
        action = Some(Action::SavePng);
        ui.close();
    }
    if ui.button("Save equation as SVG").clicked() {
        action = Some(Action::SaveSvg);
        ui.close();
    }
    if include_primary {
        #[cfg(not(target_arch = "wasm32"))]
        {
            ui.separator();
            if ui.button("Save as PDF").clicked() {
                action = Some(Action::SavePdf);
                ui.close();
            }
        }
    }
    action
}

fn styled_context_menu(response: &Response, p: &Palette, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Popup::context_menu(response)
        .frame(popup_frame(p))
        .show(|ui| {
            style_popup(ui, p);
            add_contents(ui);
        });
}

fn formula_context_menu(
    ui: &mut egui::Ui,
    response: &Response,
    latex: &str,
    p: &Palette,
    action: Option<&mut Option<Action>>,
) {
    let menu_response = ui.interact(
        response.rect,
        response.id.with("context"),
        egui::Sense::click(),
    );
    styled_context_menu(&menu_response, p, |ui| {
        if ui.button("Copy formula (LaTeX)").clicked() {
            ui.ctx().copy_text(latex.to_string());
            ui.close();
        }
        if ui.button("Copy formula (Typst)").clicked() {
            if let Ok(typst) = export::latex_to_typst(latex) {
                ui.ctx().copy_text(format!("$ {typst} $"));
            }
            ui.close();
        }
        if let Some(action) = action {
            ui.separator();
            if ui.button("Save as SVG").clicked() {
                *action = Some(Action::SaveSvg);
                ui.close();
            }
            if ui.button("Save as PNG").clicked() {
                *action = Some(Action::SavePng);
                ui.close();
            }
        }
    });
}

fn popup_frame(p: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(8)
        .inner_margin(Margin::same(6))
        .shadow(egui::epaint::Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: if p.card.r() > 128 {
                Color32::from_black_alpha(36)
            } else {
                Color32::from_black_alpha(90)
            },
        })
}

fn style_popup(ui: &mut egui::Ui, p: &Palette) {
    let style = ui.style_mut();
    style.spacing.button_padding = Vec2::new(10.0, 6.0);
    style.spacing.item_spacing = Vec2::new(4.0, 2.0);
    style
        .text_styles
        .insert(egui::TextStyle::Button, egui::FontId::proportional(14.0));
    style
        .text_styles
        .insert(egui::TextStyle::Body, egui::FontId::proportional(14.0));
    style.visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    style.visuals.widgets.inactive.bg_fill = Color32::TRANSPARENT;
    style.visuals.widgets.hovered.weak_bg_fill = p.button_hover;
    style.visuals.widgets.hovered.bg_fill = p.button_hover;
    style.visuals.widgets.active.weak_bg_fill = p.button_hover;
    style.visuals.widgets.active.bg_fill = p.button_hover;
    for widget in [
        &mut style.visuals.widgets.inactive,
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
    ] {
        widget.fg_stroke.color = p.text;
        widget.bg_stroke = Stroke::NONE;
        widget.corner_radius = 5.into();
    }
}

fn fixed_label(ui: &mut egui::Ui, text: &str, width: f32, color: Color32) {
    let response = ui.label(RichText::new(text).small().color(color));
    ui.add_space((width - response.rect.width()).max(4.0));
}

#[cfg(target_arch = "wasm32")]
struct MobileFieldResult {
    response: Response,
    opened: bool,
    cleared: bool,
}

#[cfg(target_arch = "wasm32")]
fn css_color(color: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b())
}

/// A read-only looking field on touch devices.  Clicking it opens a real HTML
/// input over the field; egui never takes keyboard focus on mobile.
#[cfg(target_arch = "wasm32")]
#[allow(clippy::too_many_arguments)]
fn mobile_text_field(
    ui: &mut egui::Ui,
    id: &str,
    value: &mut String,
    width: f32,
    height: f32,
    numeric: bool,
    hint: Option<&str>,
    text_color: Color32,
    p: &Palette,
    active: bool,
    show_clear: bool,
) -> MobileFieldResult {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    let border = if active { p.accent } else { p.border };
    let border_width = if active { 2.0 } else { 1.0 };
    ui.painter().rect(
        rect,
        5.0,
        p.input_bg,
        Stroke::new(border_width, border),
        egui::StrokeKind::Inside,
    );

    let mut text_rect = rect.shrink2(egui::vec2(8.0, 0.0));
    if show_clear && !value.is_empty() {
        text_rect.max.x -= 24.0;
    }
    let (shown, color) = if value.is_empty() {
        (hint.unwrap_or_default(), p.muted)
    } else {
        (value.as_str(), text_color)
    };
    let galley =
        ui.painter()
            .layout_no_wrap(shown.to_string(), egui::FontId::proportional(15.0), color);
    let text_pos = egui::pos2(text_rect.left(), rect.center().y - galley.size().y * 0.5);
    ui.painter()
        .with_clip_rect(rect.shrink(2.0))
        .galley(text_pos, galley, color);

    let mut cleared = false;
    let mut over_clear = false;
    if show_clear && !value.is_empty() {
        let clear_rect = egui::Rect::from_center_size(
            egui::pos2(rect.right() - 16.0, rect.center().y),
            Vec2::splat(22.0),
        );
        let clear_response =
            ui.interact(clear_rect, response.id.with("clear"), egui::Sense::click());
        over_clear = clear_response.hovered();
        if over_clear {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            ui.painter().circle_filled(
                clear_rect.center(),
                11.0,
                p.input_bg.lerp_to_gamma(p.border, 0.6),
            );
        }
        let icon_color = if over_clear {
            p.accent
        } else {
            text_color.gamma_multiply(0.75)
        };
        draw_clear_tag(ui.painter(), clear_rect, icon_color);
        if clear_response.clicked() {
            value.clear();
            cleared = true;
        }
    }

    let mut opened = false;
    if response.clicked() && !over_clear && !active {
        let zoom = ui.ctx().zoom_factor();
        crate::web::open_editor(
            id,
            value,
            rect,
            zoom,
            numeric,
            &css_color(p.input_bg),
            &css_color(text_color),
            &css_color(p.border),
            &css_color(p.accent),
        );
        opened = true;
    }
    if active {
        crate::web::move_editor(rect, ui.ctx().zoom_factor());
    }

    MobileFieldResult {
        response,
        opened,
        cleared,
    }
}

#[allow(clippy::too_many_arguments)]
fn numeric_field(
    ui: &mut egui::Ui,
    id: &str,
    value: &mut String,
    width: f32,
    height: f32,
    text_color: Color32,
    p: &Palette,
    mobile_editor: bool,
    active_editor: &mut Option<String>,
    active_editor_seen: &mut bool,
) -> Response {
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (id, p);

    #[cfg(target_arch = "wasm32")]
    if mobile_editor {
        let active = active_editor.as_deref() == Some(id);
        if active {
            *active_editor_seen = true;
        }
        let result = mobile_text_field(
            ui, id, value, width, height, true, None, text_color, p, active, false,
        );
        if result.opened {
            *active_editor = Some(id.to_string());
            *active_editor_seen = true;
        }
        return result.response;
    }

    let _ = (mobile_editor, active_editor, active_editor_seen);
    let response = ui.add_sized(
        [width, height],
        TextEdit::singleline(value)
            .vertical_align(Align::Center)
            .text_color(text_color),
    );
    sync_keyboard_mode(&response, true);
    response
}

/// Keep the browser's on-screen keyboard in sync with the focused text field.
/// Numeric fields (values and uncertainties) get the decimal keypad; the
/// equation field keeps the full keyboard.
fn sync_keyboard_mode(response: &Response, numeric: bool) {
    #[cfg(target_arch = "wasm32")]
    {
        if response.has_focus() {
            crate::web::set_keyboard_numeric(numeric);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (response, numeric);
    }
}

#[allow(clippy::too_many_arguments)]
fn styled_text_field(
    ui: &mut egui::Ui,
    value: &mut String,
    width: f32,
    height: f32,
    text_color: Color32,
    background: Color32,
    border: Color32,
    focus: Color32,
    hint: Option<&str>,
) -> (Response, bool) {
    ui.scope(|ui| {
        ui.style_mut().visuals.extreme_bg_color = background;
        let widgets = &mut ui.style_mut().visuals.widgets;
        for widget in [
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
            &mut widgets.open,
        ] {
            widget.bg_stroke = Stroke::new(1.0, border);
            widget.corner_radius = 5.into();
        }
        widgets.hovered.bg_stroke = Stroke::new(1.0, focus);
        widgets.active.bg_stroke = Stroke::new(1.0, focus);
        let mut field = TextEdit::singleline(value)
            .text_color(text_color)
            .vertical_align(Align::Center)
            .margin(Margin {
                left: 8,
                right: 32,
                top: 4,
                bottom: 4,
            });
        if let Some(hint) = hint {
            field = field.hint_text(hint);
        }
        let response = ui.add_sized([width, height], field);

        let mut cleared = false;
        if !value.is_empty() {
            let clear_rect = egui::Rect::from_center_size(
                egui::pos2(response.rect.right() - 16.0, response.rect.center().y),
                Vec2::splat(22.0),
            );
            let clear_response =
                ui.interact(clear_rect, response.id.with("clear"), egui::Sense::click());
            clear_response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Clear equation")
            });
            if clear_response.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                ui.painter().circle_filled(
                    clear_rect.center(),
                    11.0,
                    background.lerp_to_gamma(border, 0.6),
                );
            }
            let icon_color = if clear_response.hovered() {
                focus
            } else {
                text_color.gamma_multiply(0.75)
            };
            draw_clear_tag(ui.painter(), clear_rect, icon_color);
            if clear_response.clicked() {
                value.clear();
                cleared = true;
                response.request_focus();
            }
            clear_response.on_hover_text("Clear equation");
        }

        (response, cleared)
    })
    .inner
}

fn draw_clear_tag(painter: &egui::Painter, rect: egui::Rect, color: Color32) {
    let rect = rect.shrink(3.0);
    let center_y = rect.center().y;
    let notch = rect.width() * 0.28;
    let tag = vec![
        egui::pos2(rect.left(), center_y),
        egui::pos2(rect.left() + notch, rect.top()),
        egui::pos2(rect.right(), rect.top()),
        egui::pos2(rect.right(), rect.bottom()),
        egui::pos2(rect.left() + notch, rect.bottom()),
    ];
    let stroke = Stroke::new(1.6, color);
    painter.add(egui::Shape::closed_line(tag, stroke));

    let x_center = egui::pos2(
        rect.left() + notch + (rect.right() - rect.left() - notch) * 0.5,
        center_y,
    );
    let size = rect.height() * 0.22;
    painter.line_segment(
        [
            x_center + Vec2::new(-size, -size),
            x_center + Vec2::new(size, size),
        ],
        stroke,
    );
    painter.line_segment(
        [
            x_center + Vec2::new(-size, size),
            x_center + Vec2::new(size, -size),
        ],
        stroke,
    );
}

pub(crate) fn parse_number(input: &str) -> Option<f64> {
    let value: f64 = input.trim().parse().ok()?;
    value.is_finite().then_some(value)
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn parse_mcp_syntax(value: &str) -> Result<InputSyntax, String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "plain" | "sympy" => Ok(InputSyntax::Plain),
        "latex" | "tex" => Ok(InputSyntax::Latex),
        "typst" => Ok(InputSyntax::Typst),
        other => Err(format!(
            "unknown syntax `{other}`; use plain, latex, or typst"
        )),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn parse_mcp_tab(value: &str) -> Result<Tab, String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "basic" => Ok(Tab::Basic),
        "simplified" => Ok(Tab::Simplified),
        "parts" => Ok(Tab::Parts),
        "construction" => Ok(Tab::Construction),
        other => Err(format!(
            "unknown tab `{other}`; use basic, simplified, parts, or construction"
        )),
    }
}

fn row_is_valid(row: &SymbolRow) -> bool {
    parse_number(&row.value).is_some_and(|value| value >= 0.0)
        && parse_number(&row.error).is_some_and(|error| error >= 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MemoryStorage(std::collections::HashMap<String, String>);

    impl eframe::Storage for MemoryStorage {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }

        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.to_owned(), value);
        }

        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
        }

        fn flush(&mut self) {}
    }

    #[test]
    fn settings_round_trip_preserves_syntax() {
        let mut storage = MemoryStorage::default();
        eframe::set_value(
            &mut storage,
            "settings",
            &Settings {
                dark: false,
                syntax: InputSyntax::Typst,
                input: "frac(a, b)".to_string(),
            },
        );

        let loaded: Settings = eframe::get_value(&storage, "settings").unwrap();
        assert!(!loaded.dark);
        assert_eq!(loaded.syntax, InputSyntax::Typst);
        assert_eq!(loaded.input, "frac(a, b)");
    }

    #[test]
    fn app_save_writes_the_selected_syntax() {
        let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
        let mut app = ErrorApp::new(&cc);
        app.syntax = InputSyntax::Latex;

        let mut storage = MemoryStorage::default();
        app.save_if_changed(Some(&mut storage));

        let loaded: Settings = eframe::get_value(&storage, "settings").unwrap();
        assert_eq!(loaded.syntax, InputSyntax::Latex);
    }

    #[test]
    fn every_example_has_a_working_translation() {
        for example in EXAMPLES {
            for syntax in InputSyntax::ALL {
                let source = example.source(syntax);
                propagation::parse(source, syntax)
                    .unwrap_or_else(|error| panic!("{source} ({syntax:?}): {error}"));
            }
        }
    }
}
