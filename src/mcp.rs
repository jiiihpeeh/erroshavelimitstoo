//! Opt-in MCP control surface for the native desktop app.
//!
//! The GUI owns all calculator state, so MCP requests are queued to the UI
//! thread and answered from the next frame.  `--mcp` serves the open window;
//! `--mcp-headless` serves the same tools without creating a window.

use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

use rmcp::{
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::*,
    schemars, tool, tool_handler, tool_router, ErrorData as McpError, ServerHandler,
};
use serde_json::Value;
use tokio::sync::oneshot;

use eframe::egui;

mod headless;

const DEFAULT_ADDR: &str = "127.0.0.1:8765";

/// Executes MCP commands against the GUI or a headless calculator.
#[async_trait::async_trait]
pub trait Controller: Send + Sync {
    async fn execute(&self, command: McpCommand) -> Result<Value, String>;
}

/// A request from the MCP thread to the egui UI thread.
pub struct McpRequest {
    pub command: McpCommand,
    pub reply: oneshot::Sender<Result<Value, String>>,
}

/// Commands understood by the desktop UI.
pub enum McpCommand {
    GetState,
    SetEquation {
        equation: String,
        syntax: Option<String>,
    },
    SetSymbol {
        name: String,
        value: Option<String>,
        uncertainty: Option<String>,
    },
    Parse,
    Calculate,
    SetTab {
        tab: String,
    },
    SetTheme {
        dark: bool,
    },
    ListExamples,
    LoadExample {
        index: usize,
    },
    Export {
        format: String,
    },
}

/// The UI-side end of the MCP bridge.
pub struct McpUi {
    rx: Receiver<McpRequest>,
}

impl McpUi {
    /// Answer every queued request. The closure runs on the UI thread.
    pub fn poll(&mut self, mut handle: impl FnMut(McpCommand) -> Result<Value, String>) {
        while let Ok(request) = self.rx.try_recv() {
            let _ = request.reply.send(handle(request.command));
        }
    }
}

#[derive(Clone)]
struct McpBridge {
    tx: Sender<McpRequest>,
    ctx: egui::Context,
}

impl McpBridge {
    async fn request(&self, command: McpCommand) -> Result<Value, String> {
        let (reply, response) = oneshot::channel();
        self.tx
            .send(McpRequest { command, reply })
            .map_err(|_| "the desktop app is not accepting MCP requests".to_string())?;
        self.ctx.request_repaint();

        match tokio::time::timeout(Duration::from_secs(10), response).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => Err("the desktop app dropped the MCP request".to_string()),
            Err(_) => Err(
                "the desktop app did not answer within 10 seconds; is the window minimized?"
                    .to_string(),
            ),
        }
    }
}

struct GuiController {
    bridge: McpBridge,
}

#[async_trait::async_trait]
impl Controller for GuiController {
    async fn execute(&self, command: McpCommand) -> Result<Value, String> {
        self.bridge.request(command).await
    }
}

/// Start the MCP HTTP server when requested by the command line or environment.
pub fn maybe_start(ctx: egui::Context) -> Option<McpUi> {
    if !enabled() {
        return None;
    }

    let addr = std::env::var("ERRORS_MCP_ADDR").unwrap_or_else(|_| DEFAULT_ADDR.to_string());
    let (tx, rx) = std::sync::mpsc::channel();
    let bridge = McpBridge { tx, ctx };
    let controller: Arc<dyn Controller> = Arc::new(GuiController { bridge });
    let thread_addr = addr.clone();

    match std::thread::Builder::new()
        .name("mcp-http".to_string())
        .spawn(move || {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build();
            match runtime {
                Ok(runtime) => {
                    if let Err(error) = runtime.block_on(serve(controller, thread_addr)) {
                        eprintln!("MCP server stopped: {error}");
                    }
                }
                Err(error) => eprintln!("MCP server could not start a Tokio runtime: {error}"),
            }
        }) {
        Ok(_) => Some(McpUi { rx }),
        Err(error) => {
            eprintln!("MCP server could not start: {error}");
            None
        }
    }
}

/// True when the process should run as a headless MCP server instead of opening
/// a window.
pub fn headless_requested() -> bool {
    std::env::args().any(|arg| arg == "--mcp-headless")
        || std::env::var_os("ERRORS_MCP_HEADLESS").is_some()
}

/// Run the MCP server without creating an eframe window. Blocks until the
/// server stops.
pub fn run_headless() -> Result<(), String> {
    let addr = std::env::var("ERRORS_MCP_ADDR").unwrap_or_else(|_| DEFAULT_ADDR.to_string());
    let controller: Arc<dyn Controller> = Arc::new(headless::HeadlessController::new());
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("could not start a Tokio runtime: {error}"))?;
    runtime.block_on(serve(controller, addr))
}

fn enabled() -> bool {
    std::env::args().any(|arg| arg == "--mcp") || std::env::var_os("ERRORS_MCP").is_some()
}

async fn serve(controller: Arc<dyn Controller>, addr: String) -> Result<(), String> {
    use rmcp::transport::streamable_http_server::{
        session::local::LocalSessionManager, StreamableHttpServerConfig, StreamableHttpService,
    };

    let service = StreamableHttpService::new(
        move || Ok(AppMcp::new(controller.clone())),
        LocalSessionManager::default().into(),
        StreamableHttpServerConfig::default()
            .with_json_response(true)
            .with_allowed_hosts(["127.0.0.1", "localhost", "::1"]),
    );
    let router = axum::Router::new().route_service("/mcp", service);
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .map_err(|error| format!("cannot bind {addr}: {error}"))?;

    eprintln!("MCP server listening on http://{addr}/mcp");
    axum::serve(listener, router)
        .await
        .map_err(|error| error.to_string())
}

#[derive(Clone)]
struct AppMcp {
    controller: Arc<dyn Controller>,
    #[allow(dead_code)] // read by the tool_handler implementation generated below
    tool_router: ToolRouter<Self>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct SetEquationArgs {
    /// Equation source, in plain notation, LaTeX, or Typst.
    equation: String,
    /// One of `plain`, `latex`, or `typst`. Defaults to the current syntax.
    syntax: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct SetSymbolArgs {
    /// Symbol name as shown in the variables table, for example `m_i`.
    name: String,
    /// New numeric value, for example `20` or `1e-3`.
    value: Option<String>,
    /// New uncertainty, for example `0.1` or `5e-5`.
    uncertainty: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct SetTabArgs {
    /// One of `basic`, `simplified`, `parts`, or `construction`.
    tab: String,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct SetThemeArgs {
    /// `true` for dark mode, `false` for light mode.
    dark: bool,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct LoadExampleArgs {
    /// Zero-based index from `list_examples`.
    index: usize,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct ExportArgs {
    /// One of `latex`, `typst`, or `svg`.
    format: String,
}

#[tool_router]
impl AppMcp {
    fn new(controller: Arc<dyn Controller>) -> Self {
        Self {
            controller,
            tool_router: Self::tool_router(),
        }
    }

    async fn call(&self, command: McpCommand) -> Result<CallToolResult, McpError> {
        match self.controller.execute(command).await {
            Ok(value) => {
                let text =
                    serde_json::to_string_pretty(&value).unwrap_or_else(|_| value.to_string());
                Ok(CallToolResult::success(vec![ContentBlock::text(text)]))
            }
            Err(error) => Ok(CallToolResult::error(vec![ContentBlock::text(error)])),
        }
    }

    #[tool(
        description = "Read the current equation, input syntax, symbols, active tab, theme, and calculation result."
    )]
    async fn get_state(&self) -> Result<CallToolResult, McpError> {
        self.call(McpCommand::GetState).await
    }

    #[tool(
        description = "Set the equation source and parse it. Use syntax `plain`, `latex`, or `typst`, or omit it to keep the current syntax."
    )]
    async fn set_equation(
        &self,
        Parameters(args): Parameters<SetEquationArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.call(McpCommand::SetEquation {
            equation: args.equation,
            syntax: args.syntax,
        })
        .await
    }

    #[tool(description = "Parse the current equation again.")]
    async fn parse(&self) -> Result<CallToolResult, McpError> {
        self.call(McpCommand::Parse).await
    }

    #[tool(
        description = "Set a symbol's value and/or uncertainty. Call `calculate` afterwards to get a result."
    )]
    async fn set_symbol(
        &self,
        Parameters(args): Parameters<SetSymbolArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.call(McpCommand::SetSymbol {
            name: args.name,
            value: args.value,
            uncertainty: args.uncertainty,
        })
        .await
    }

    #[tool(description = "Calculate the propagated value and uncertainty for the current symbols.")]
    async fn calculate(&self) -> Result<CallToolResult, McpError> {
        self.call(McpCommand::Calculate).await
    }

    #[tool(
        description = "Select the formula view: `basic`, `simplified`, `parts`, or `construction`."
    )]
    async fn set_tab(
        &self,
        Parameters(args): Parameters<SetTabArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.call(McpCommand::SetTab { tab: args.tab }).await
    }

    #[tool(description = "Switch between dark and light mode.")]
    async fn set_theme(
        &self,
        Parameters(args): Parameters<SetThemeArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.call(McpCommand::SetTheme { dark: args.dark }).await
    }

    #[tool(description = "List the built-in examples in plain, LaTeX, and Typst notation.")]
    async fn list_examples(&self) -> Result<CallToolResult, McpError> {
        self.call(McpCommand::ListExamples).await
    }

    #[tool(description = "Load a built-in example by its zero-based index from `list_examples`.")]
    async fn load_example(
        &self,
        Parameters(args): Parameters<LoadExampleArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.call(McpCommand::LoadExample { index: args.index })
            .await
    }

    #[tool(
        description = "Export the current equation as `latex`, `typst`, or `svg` text. LaTeX and Typst return complete documents; SVG returns the vector scene."
    )]
    async fn export(
        &self,
        Parameters(args): Parameters<ExportArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.call(McpCommand::Export {
            format: args.format,
        })
        .await
    }
}

#[tool_handler]
impl ServerHandler for AppMcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(
                Implementation::new("erroshavelimitstoo", env!("CARGO_PKG_VERSION"))
                    .with_title("Errors Have Limits Too")
                    .with_description(
                        "Native error-propagation calculator with LaTeX and Typst input",
                    )
                    .with_website_url("https://jiiihpeeh.github.io/erroshavelimitstoo/"),
            )
            .with_instructions(
                "Control the Errors Have Limits Too desktop calculator. Read state with `get_state`, set an equation with `set_equation`, set symbol values with `set_symbol`, then call `calculate`. Use `export` for LaTeX, Typst, or SVG text."
                    .to_string(),
            )
    }
}
