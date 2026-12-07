//! Document and image export.
//!
//! LaTeX/Typst are text formats; SVG and PNG are rendered by `latex-rust`
//! itself.  PDF export is optional and uses an installed XeLaTeX/PDFLaTeX,
//! matching the old app's behaviour.

use std::path::PathBuf;

#[cfg(not(target_arch = "wasm32"))]
use std::fs;
#[cfg(not(target_arch = "wasm32"))]
use std::process::Command;
#[cfg(not(target_arch = "wasm32"))]
use std::time::{SystemTime, UNIX_EPOCH};

use crate::propagation::{CalcResult, ParsedEquation};

/// A complete standalone LaTeX document for the current calculation.
pub fn latex_document(parsed: &ParsedEquation, result: Option<CalcResult>) -> String {
    let mut lines = vec![
        "\\documentclass[11pt]{article}".to_string(),
        "\\usepackage{amsmath}".to_string(),
        "\\usepackage[margin=1in]{geometry}".to_string(),
        "\\begin{document}".to_string(),
        "\\section*{Evaluation}".to_string(),
        format!("% Source: {}", parsed.input.replace('\n', " ")),
        "\\subsection*{Evaluated equation}".to_string(),
        equation(parsed.equation_latex.clone()),
    ];

    if let Some(simplified) = &parsed.equation_simplified_latex {
        lines.push("\\subsection*{Simplified equation}".to_string());
        let full = match &parsed.prefix_latex {
            Some(prefix) => format!("{prefix} = {simplified}"),
            None => simplified.clone(),
        };
        lines.push(equation(full));
    }

    let error_prefix = parsed.error_prefix_latex();
    lines.push("\\subsection*{Evaluated error equation}".to_string());
    lines.push(equation(format!(
        "{error_prefix}{}",
        parsed.error_basic_latex
    )));

    if parsed.error_simplified_latex != parsed.error_basic_latex {
        lines.push("\\subsection*{Simplified error equation}".to_string());
        lines.push(equation(format!(
            "{error_prefix}{}",
            parsed.error_simplified_latex
        )));
    }

    lines.push("\\subsection*{Error in parts}".to_string());
    for (index, part) in parsed.diff_parts_latex.iter().enumerate() {
        lines.push(equation(format!("\\Delta_{{{}}} = {part}", index + 1)));
    }

    lines.push("\\subsection*{Construction}".to_string());
    lines.push(equation(format!(
        "{error_prefix}{}",
        parsed.error_construction_latex
    )));

    if let Some(result) = result {
        lines.push("\\subsection*{Result}".to_string());
        lines.push(equation(parsed.result_latex(result)));
    }

    lines.push("\\end{document}".to_string());
    lines.join("\n")
}

/// A Typst document with the same content.
pub fn typst_document(
    parsed: &ParsedEquation,
    result: Option<CalcResult>,
) -> Result<String, String> {
    let mut lines = vec![
        "#set page(width: auto, height: auto, margin: 1.2cm)".to_string(),
        "#set text(size: 11pt)".to_string(),
        "= Evaluation".to_string(),
        "== Evaluated equation".to_string(),
        typst_math(&parsed.equation_latex)?,
    ];
    if let Some(simplified) = &parsed.equation_simplified_latex {
        lines.push("== Simplified equation".to_string());
        let full = match &parsed.prefix_latex {
            Some(prefix) => format!("{prefix} = {simplified}"),
            None => simplified.clone(),
        };
        lines.push(typst_math(&full)?);
    }
    let error_prefix = parsed.error_prefix_latex();
    lines.push("== Evaluated error equation".to_string());
    lines.push(typst_math(&format!(
        "{error_prefix}{}",
        parsed.error_basic_latex
    ))?);
    if parsed.error_simplified_latex != parsed.error_basic_latex {
        lines.push("== Simplified error equation".to_string());
        lines.push(typst_math(&format!(
            "{error_prefix}{}",
            parsed.error_simplified_latex
        ))?);
    }
    lines.push("== Error in parts".to_string());
    for (index, part) in parsed.diff_parts_latex.iter().enumerate() {
        lines.push(typst_math(&format!("\\Delta_{{{}}} = {part}", index + 1))?);
    }
    lines.push("== Construction".to_string());
    lines.push(typst_math(&format!(
        "{error_prefix}{}",
        parsed.error_construction_latex
    ))?);
    if let Some(result) = result {
        lines.push("== Result".to_string());
        lines.push(typst_math(&parsed.result_latex(result))?);
    }
    Ok(lines.join("\n\n"))
}

/// Convert a LaTeX math formula to Typst math source (without `$` delimiters).
pub fn latex_to_typst(latex: &str) -> Result<String, String> {
    let converted = tex2typst_rs::tex2typst(latex)
        .map_err(|e| format!("could not convert a formula to Typst: {e}"))?;
    // `tex2typst-rs` maps `\partial` to `diff`, but Typst spells it `partial`.
    Ok(replace_typst_word(&converted, "diff", "partial"))
}

fn typst_math(latex: &str) -> Result<String, String> {
    Ok(format!("$ {} $", latex_to_typst(latex)?))
}

fn replace_typst_word(input: &str, word: &str, replacement: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut token = String::new();
    let flush = |out: &mut String, token: &mut String| {
        if !token.is_empty() {
            if token == word {
                out.push_str(replacement);
            } else {
                out.push_str(token);
            }
            token.clear();
        }
    };
    for ch in input.chars() {
        if ch.is_alphanumeric() || ch == '_' {
            token.push(ch);
        } else {
            flush(&mut out, &mut token);
            out.push(ch);
        }
    }
    flush(&mut out, &mut token);
    out
}

fn equation(latex: String) -> String {
    format!("\\begin{{equation}}\n{latex}\n\\end{{equation}}")
}

/// Ask for a path and write text.  `Ok(None)` means the user cancelled.
#[cfg(not(target_arch = "wasm32"))]
pub fn save_text(
    default_name: &str,
    extension: &str,
    description: &str,
    content: &str,
) -> Result<Option<PathBuf>, String> {
    let Some(path) = rfd::FileDialog::new()
        .add_filter(description, &[extension])
        .set_file_name(default_name)
        .save_file()
    else {
        return Ok(None);
    };
    fs::write(&path, content).map_err(|e| format!("could not write {}: {e}", path.display()))?;
    Ok(Some(path))
}

/// Ask for a path for binary image data.  `Ok(None)` means the user cancelled.
#[cfg(not(target_arch = "wasm32"))]
pub fn save_bytes(
    default_name: &str,
    extension: &str,
    description: &str,
    content: &[u8],
) -> Result<Option<PathBuf>, String> {
    let Some(path) = rfd::FileDialog::new()
        .add_filter(description, &[extension])
        .set_file_name(default_name)
        .save_file()
    else {
        return Ok(None);
    };
    fs::write(&path, content).map_err(|e| format!("could not write {}: {e}", path.display()))?;
    Ok(Some(path))
}

/// Compile a document to PDF using whichever engine is available.
///
/// Preference order: XeLaTeX, LuaLaTeX, PDFLaTeX, then Typst.  The returned
/// string names the engine that produced the PDF.
#[cfg(not(target_arch = "wasm32"))]
pub fn save_pdf(latex: &str, typst: &str, target: &std::path::Path) -> Result<String, String> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir =
        std::env::temp_dir().join(format!("erroshavelimitstoo-{}-{stamp}", std::process::id()));
    fs::create_dir_all(&dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    let tex_source = dir.join("equation.tex");
    let typ_source = dir.join("equation.typ");
    let pdf = dir.join("equation.pdf");
    fs::write(&tex_source, latex)
        .map_err(|e| format!("could not write {}: {e}", tex_source.display()))?;
    if !typst.trim().is_empty() {
        fs::write(&typ_source, typst)
            .map_err(|e| format!("could not write {}: {e}", typ_source.display()))?;
    }

    let mut attempts = Vec::new();
    for engine in ["xelatex", "lualatex", "pdflatex"] {
        if !command_available(engine) {
            continue;
        }
        let output = Command::new(engine)
            .current_dir(&dir)
            .args(["-interaction=nonstopmode", "-halt-on-error", "equation.tex"])
            .output()
            .map_err(|e| format!("could not run {engine}: {e}"))?;
        if output.status.success() && pdf.exists() {
            return finish_pdf(&dir, &pdf, target, engine);
        }
        attempts.push(format!("{engine}: {}", tail(&output)));
    }

    if !typst.trim().is_empty() && command_available("typst") {
        let output = Command::new("typst")
            .current_dir(&dir)
            .arg("compile")
            .arg("--root")
            .arg(&dir)
            .arg("equation.typ")
            .arg("equation.pdf")
            .output()
            .map_err(|e| format!("could not run typst: {e}"))?;
        if output.status.success() && pdf.exists() {
            return finish_pdf(&dir, &pdf, target, "typst");
        }
        attempts.push(format!("typst: {}", tail(&output)));
    }

    let _ = fs::remove_dir_all(&dir);
    Err(format!(
        "no PDF engine succeeded{}",
        if attempts.is_empty() {
            " (install XeLaTeX, LuaLaTeX, PDFLaTeX or Typst)".to_string()
        } else {
            format!(":\n{}", attempts.join("\n"))
        }
    ))
}

#[cfg(not(target_arch = "wasm32"))]
fn finish_pdf(
    dir: &std::path::Path,
    pdf: &std::path::Path,
    target: &std::path::Path,
    engine: &str,
) -> Result<String, String> {
    let result = fs::copy(pdf, target)
        .map(|_| engine.to_string())
        .map_err(|e| format!("could not write {}: {e}", target.display()));
    let _ = fs::remove_dir_all(dir);
    result
}

#[cfg(not(target_arch = "wasm32"))]
fn command_available(program: &str) -> bool {
    Command::new(program)
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

#[cfg(not(target_arch = "wasm32"))]
fn tail(output: &std::process::Output) -> String {
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    let lines: Vec<&str> = text.lines().rev().take(6).collect();
    lines.into_iter().rev().collect::<Vec<_>>().join("\n")
}

#[cfg(target_arch = "wasm32")]
pub fn save_text(
    default_name: &str,
    _extension: &str,
    _description: &str,
    content: &str,
) -> Result<Option<PathBuf>, String> {
    download_bytes(default_name, content.as_bytes())?;
    Ok(Some(PathBuf::from(default_name)))
}

#[cfg(target_arch = "wasm32")]
pub fn save_bytes(
    default_name: &str,
    _extension: &str,
    _description: &str,
    content: &[u8],
) -> Result<Option<PathBuf>, String> {
    download_bytes(default_name, content)?;
    Ok(Some(PathBuf::from(default_name)))
}

#[cfg(target_arch = "wasm32")]
fn download_bytes(filename: &str, content: &[u8]) -> Result<(), String> {
    use wasm_bindgen::JsCast;

    let window = web_sys::window().ok_or_else(|| "no browser window".to_string())?;
    let document = window
        .document()
        .ok_or_else(|| "no browser document".to_string())?;
    let parts = js_sys::Array::new();
    parts.push(&js_sys::Uint8Array::from(content));
    let blob = web_sys::Blob::new_with_u8_array_sequence(&parts)
        .map_err(|e| format!("could not create the download: {e:?}"))?;
    let url = web_sys::Url::create_object_url_with_blob(&blob)
        .map_err(|e| format!("could not create the download URL: {e:?}"))?;
    let anchor = document
        .create_element("a")
        .map_err(|e| format!("could not create the download link: {e:?}"))?
        .dyn_into::<web_sys::HtmlAnchorElement>()
        .map_err(|_| "could not create the download link".to_string())?;
    anchor.set_href(&url);
    anchor.set_download(filename);
    anchor.click();
    let _ = web_sys::Url::revoke_object_url(&url);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::propagation::{parse, InputSyntax};

    #[test]
    fn typst_document_is_generated() {
        let parsed = parse("rho=m_i/V_gamma", InputSyntax::Plain).unwrap();
        let doc = typst_document(&parsed, None).unwrap();
        assert!(doc.contains("delta rho"));
        assert!(doc.contains("V_gamma"));
        assert!(doc.contains("partial"));
        assert!(!doc.contains("diff "));
        assert!(doc.contains("$"));
    }

    #[test]
    fn svg_export_is_vector_paths() {
        let parsed = parse("rho=m_i/V_gamma", InputSyntax::Plain).unwrap();
        let font = latex_rust::MathFont::stix_two_math().unwrap();
        let svg = latex_rust::latex_to_svg(
            &parsed.error_basic_latex,
            &font,
            &latex_rust::SvgOptions::new(),
        )
        .unwrap();
        assert!(svg.contains("<svg"));
        assert!(svg.contains("<path"));
        assert!(!svg.contains("<image"));
    }
}

#[cfg(test)]
mod pdf_tests {
    use super::*;
    use crate::propagation::{parse, InputSyntax};

    #[test]
    #[ignore = "requires a system XeLaTeX installation"]
    fn pdf_export_smoke() {
        let parsed = parse("rho=m_i/V_gamma", InputSyntax::Plain).unwrap();
        let doc = latex_document(&parsed, None);
        let typst = typst_document(&parsed, None).unwrap();
        let path = std::env::temp_dir().join("erroshavelimitstoo-test.pdf");
        let engine = save_pdf(&doc, &typst, &path).unwrap();
        assert!(!engine.is_empty());
        let bytes = std::fs::read(&path).unwrap();
        assert!(bytes.starts_with(b"%PDF"));
        let _ = std::fs::remove_file(path);
    }
}
