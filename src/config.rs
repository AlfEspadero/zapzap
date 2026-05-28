use serde::{Deserialize, Serialize};
use std::error::Error;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowState {
    pub width: u32,
    pub height: u32,
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub maximized: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub start_url: String,
    pub last_account_id: Option<String>,
    pub custom_css_urls: Vec<String>,
    pub custom_js_urls: Vec<String>,
    pub window: Option<WindowState>,
    pub scale_factor: f64,
    pub close_to_tray: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            start_url: "https://web.whatsapp.com/".to_string(),
            last_account_id: None,
            custom_css_urls: Vec::new(),
            custom_js_urls: Vec::new(),
            window: None,
            scale_factor: 1.0,
            close_to_tray: true,
        }
    }
}

impl Settings {
    pub fn load_or_default(path: &Path) -> Result<Self, Box<dyn Error>> {
        if path.exists() {
            let data = fs::read_to_string(path)?;
            let mut settings: Settings = serde_json::from_str(&data)?;
            if settings.start_url.is_empty() {
                settings.start_url = "https://web.whatsapp.com/".to_string();
            }
            if settings.scale_factor <= 0.0 {
                settings.scale_factor = 1.0;
            }
            Ok(settings)
        } else {
            Ok(Settings::default())
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), Box<dyn Error>> {
        let data = serde_json::to_string_pretty(self)?;
        fs::write(path, data)?;
        Ok(())
    }
}
