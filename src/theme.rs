#[derive(Debug, Clone, Copy)]
pub enum Theme {
    Dark,
    Light,
    Unknown,
}

impl Theme {
    pub fn as_str(self) -> &'static str {
        match self {
            Theme::Dark => "dark",
            Theme::Light => "light",
            Theme::Unknown => "unknown",
        }
    }
}

pub fn detect() -> Theme {
    match dark_light::detect() {
        Ok(dark_light::Mode::Dark) => Theme::Dark,
        Ok(dark_light::Mode::Light) => Theme::Light,
        Ok(dark_light::Mode::Unspecified) => Theme::Unknown,
        Err(_) => Theme::Unknown,
    }
}
