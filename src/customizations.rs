use crate::config::Settings;
use crate::paths::Paths;
use crate::theme::Theme;
use std::error::Error;
use std::fs;
use std::io;
use std::path::Path;

pub fn ensure_customization_dirs(paths: &Paths, account_id: &str) -> io::Result<()> {
    fs::create_dir_all(paths.customizations_global_css_dir())?;
    fs::create_dir_all(paths.customizations_global_js_dir())?;
    fs::create_dir_all(paths.customizations_account_css_dir(account_id))?;
    fs::create_dir_all(paths.customizations_account_js_dir(account_id))?;
    Ok(())
}

pub fn build_init_script(
    paths: &Paths,
    account_id: &str,
    settings: &Settings,
    theme: Theme,
) -> Result<String, Box<dyn Error>> {
    let mut css = Vec::new();
    let mut js = Vec::new();

    css.extend(read_files(&paths.customizations_global_css_dir(), "css")?);
    css.extend(read_files(&paths.customizations_account_css_dir(account_id), "css")?);
    js.extend(read_files(&paths.customizations_global_js_dir(), "js")?);
    js.extend(read_files(&paths.customizations_account_js_dir(account_id), "js")?);

    let mut script = String::from("(function(){function inject(){\n");
    script.push_str(&format!(
        "document.documentElement.setAttribute('data-zapzap-theme', '{}');\n",
        theme.as_str()
    ));
    script.push_str(
        "const head=document.head||document.getElementsByTagName('head')[0];\nif(!head){return;}\n",
    );

    for css_blob in css {
        let css_literal = serde_json::to_string(&css_blob)?;
        script.push_str(&format!(
            "let style=document.createElement('style');style.setAttribute('data-zapzap','css');style.textContent={};head.appendChild(style);\n",
            css_literal
        ));
    }

    for url in &settings.custom_css_urls {
        let url_literal = serde_json::to_string(url)?;
        script.push_str(&format!(
            "let link=document.createElement('link');link.rel='stylesheet';link.setAttribute('data-zapzap','css-url');link.href={};head.appendChild(link);\n",
            url_literal
        ));
    }

    for js_blob in js {
        let js_literal = serde_json::to_string(&js_blob)?;
        script.push_str(&format!(
            "let script=document.createElement('script');script.setAttribute('data-zapzap','js');script.textContent={};head.appendChild(script);\n",
            js_literal
        ));
    }

    for url in &settings.custom_js_urls {
        let url_literal = serde_json::to_string(url)?;
        script.push_str(&format!(
            "let script=document.createElement('script');script.setAttribute('data-zapzap','js-url');script.src={};head.appendChild(script);\n",
            url_literal
        ));
    }

    script.push_str("}\nif (document.readyState === 'loading') {document.addEventListener('DOMContentLoaded', inject);} else {inject();}\n})();");
    Ok(script)
}

fn read_files(dir: &Path, extension: &str) -> io::Result<Vec<String>> {
    let mut contents = Vec::new();
    if !dir.exists() {
        return Ok(contents);
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_file()
            && path
                .extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| ext.eq_ignore_ascii_case(extension))
                .unwrap_or(false)
        {
            if let Ok(data) = fs::read_to_string(&path) {
                contents.push(data);
            }
        }
    }
    Ok(contents)
}
