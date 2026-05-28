use clap::Parser;

#[derive(Debug, Parser)]
#[command(name = "zapzap", version, about = "ZapZap Rust WhatsApp Web client")]
pub struct Cli {
    /// Account name or ID to open
    #[arg(long)]
    pub account: Option<String>,

    /// List available accounts
    #[arg(long)]
    pub list_accounts: bool,

    /// Create a new account with the provided name
    #[arg(long)]
    pub create_account: Option<String>,

    /// Set interface scale factor (e.g., 1.0, 1.1, 1.25)
    #[arg(long)]
    pub scale: Option<f64>,

    /// Disable the tray icon and background mode
    #[arg(long)]
    pub no_tray: bool,

    /// Start minimized to tray
    #[arg(long)]
    pub start_hidden: bool,
}
