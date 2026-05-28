use std::io;
use std::path::PathBuf;

pub const APP_NAME: &str = "zapzap-rs";

#[derive(Debug, Clone)]
pub struct Paths {
    pub data_dir: PathBuf,
    pub config_dir: PathBuf,
}

impl Paths {
    pub fn new(app_name: &str) -> io::Result<Self> {
        let data_root = dirs::data_dir()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "No data directory"))?;
        let config_root = dirs::config_dir()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "No config directory"))?;
        let data_dir = data_root.join(app_name);
        let config_dir = config_root.join(app_name);
        std::fs::create_dir_all(&data_dir)?;
        std::fs::create_dir_all(&config_dir)?;
        Ok(Self {
            data_dir,
            config_dir,
        })
    }

    pub fn database_path(&self) -> PathBuf {
        self.data_dir.join("zapzap.sqlite3")
    }

    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.json")
    }

    pub fn customizations_root(&self) -> PathBuf {
        self.data_dir.join("customizations")
    }

    pub fn customizations_global_css_dir(&self) -> PathBuf {
        self.customizations_root().join("global").join("css")
    }

    pub fn customizations_global_js_dir(&self) -> PathBuf {
        self.customizations_root().join("global").join("js")
    }

    pub fn customizations_account_css_dir(&self, account_id: &str) -> PathBuf {
        self.customizations_root()
            .join("accounts")
            .join(account_id)
            .join("css")
    }

    pub fn customizations_account_js_dir(&self, account_id: &str) -> PathBuf {
        self.customizations_root()
            .join("accounts")
            .join(account_id)
            .join("js")
    }

    pub fn webview_dir_for_account(&self, account_id: &str) -> PathBuf {
        self.data_dir.join("webview").join(account_id)
    }
}
