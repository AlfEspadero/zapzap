mod cli;
mod config;
mod customizations;
mod db;
mod notifications;
mod paths;
mod theme;

use crate::cli::Cli;
use crate::config::{Settings, WindowState};
use crate::customizations::{build_init_script, ensure_customization_dirs};
use crate::db::AccountsDb;
use crate::paths::{Paths, APP_NAME};
use crate::theme::detect;
use clap::Parser;
use single_instance::SingleInstance;
use std::error::Error;
use std::path::Path;
use tao::dpi::{PhysicalPosition, PhysicalSize};
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem},
    Icon, TrayIconBuilder, TrayIconEvent,
};
use wry::{Error as WryError, WebContext, WebViewBuilder};
#[cfg(target_os = "linux")]
use tao::platform::unix::{EventLoopBuilderExtUnix, WindowExtUnix};
#[cfg(target_os = "linux")]
use wry::WebViewBuilderExtUnix;

#[derive(Debug, Clone)]
enum UserEvent {
    Tray(TrayIconEvent),
    Menu(MenuEvent),
}

struct TrayState {
    _tray_icon: tray_icon::TrayIcon,
    show_item: MenuItem,
    quit_item: MenuItem,
}

fn main() -> Result<(), Box<dyn Error>> {
    let cli = Cli::parse();
    let paths = Paths::new(APP_NAME)?;
    let db = AccountsDb::open(&paths.database_path())?;

    if cli.list_accounts {
        let accounts = db.list_accounts()?;
        if accounts.is_empty() {
            println!("No accounts found.");
        } else {
            for account in accounts {
                println!("{}\t{}", account.id, account.name);
            }
        }
        return Ok(());
    }

    if let Some(name) = cli.create_account {
        let account = db.create_account(&name)?;
        println!("Created account {} ({})", account.name, account.id);
        return Ok(());
    }

    let instance = SingleInstance::new("com.rtosta.zapzap.rust")?;
    if !instance.is_single() {
        eprintln!("ZapZap is already running.");
        return Ok(());
    }

    let mut settings = Settings::load_or_default(&paths.config_file())?;

    if let Some(scale) = cli.scale {
        if scale <= 0.0 {
            return Err("Scale factor must be greater than 0".into());
        }
        settings.scale_factor = scale;
    }

    if cli.no_tray {
        settings.close_to_tray = false;
    }

    let tray_enabled = !cli.no_tray;
    if cli.start_hidden && !tray_enabled {
        return Err("start-hidden requires tray support (omit --no-tray)".into());
    }

    let account = if let Some(selection) = cli.account {
        match db.find_by_id_or_name(&selection)? {
            Some(account) => account,
            None => db.create_account(&selection)?,
        }
    } else if let Some(last_id) = settings.last_account_id.as_deref() {
        match db.find_by_id_or_name(last_id)? {
            Some(account) => account,
            None => match db.first_account()? {
                Some(account) => account,
                None => db.create_account("Default")?,
            },
        }
    } else {
        match db.first_account()? {
            Some(account) => account,
            None => db.create_account("Default")?,
        }
    };

    settings.last_account_id = Some(account.id.clone());
    settings.save(&paths.config_file())?;

    ensure_customization_dirs(&paths, &account.id)?;
    notifications::notify_start(&account);

    let theme = detect();
    let init_script = build_init_script(&paths, &account.id, &settings, theme)?;
    run_webview(
        settings,
        &paths,
        &account.id,
        &init_script,
        cli.start_hidden,
        tray_enabled,
    )?;

    Ok(())
}

fn run_webview(
    mut settings: Settings,
    paths: &Paths,
    account_id: &str,
    init_script: &str,
    start_hidden: bool,
    tray_enabled: bool,
) -> Result<(), Box<dyn Error>> {
    let config_path = paths.config_file();
    let mut event_loop_builder = EventLoopBuilder::<UserEvent>::with_user_event();
    #[cfg(target_os = "linux")]
    {
        event_loop_builder.with_app_id("com.rtosta.zapzap.rust");
    }
    let event_loop = event_loop_builder.build();
    let proxy = event_loop.create_proxy();

    if tray_enabled {
        TrayIconEvent::set_event_handler(Some(move |event| {
            let _ = proxy.send_event(UserEvent::Tray(event));
        }));
        let proxy = event_loop.create_proxy();
        MenuEvent::set_event_handler(Some(move |event| {
            let _ = proxy.send_event(UserEvent::Menu(event));
        }));
    }

    let mut window_builder = WindowBuilder::new().with_title("ZapZap");
    if let Some(state) = &settings.window {
        window_builder = window_builder.with_inner_size(PhysicalSize::new(state.width, state.height));
        if let (Some(x), Some(y)) = (state.x, state.y) {
            window_builder = window_builder.with_position(PhysicalPosition::new(x, y));
        }
    }
    window_builder = window_builder.with_visible(!start_hidden);

    let window = window_builder.build(&event_loop)?;
    if let Some(state) = &settings.window {
        if state.maximized {
            window.set_maximized(true);
        }
    }

    let webview_dir = paths.webview_dir_for_account(account_id);
    std::fs::create_dir_all(&webview_dir)?;
    let mut web_context = WebContext::new(Some(webview_dir));

    let builder = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_url(&settings.start_url)
        .with_initialization_script(init_script);

    #[cfg(target_os = "linux")]
    let webview = {
        let vbox = window.default_vbox().ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::Other,
                "GTK container not available for WebView initialization.",
            )
        })?;
        builder.build_gtk(vbox).map_err(map_webview_error)?
    };
    #[cfg(not(target_os = "linux"))]
    let webview = builder.build(&window).map_err(map_webview_error)?;

    if (settings.scale_factor - 1.0).abs() > f64::EPSILON {
        if let Err(err) = webview.zoom(settings.scale_factor) {
            eprintln!("Failed to apply scale factor: {}", err);
        }
    }

    let mut tray_state: Option<TrayState> = None;
    let mut tray_available = tray_enabled;
    let mut pending_window_state = settings.window.clone();

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::NewEvents(StartCause::Init) => {
                if tray_enabled && tray_state.is_none() {
                    match create_tray() {
                        Ok(state) => {
                            update_tray_label(&state, window.is_visible());
                            tray_state = Some(state);
                            tray_available = true;
                        }
                        Err(err) => {
                            tray_available = false;
                            eprintln!("Failed to create tray icon: {}", err);
                            if start_hidden {
                                window.set_visible(true);
                            }
                        }
                    }
                }
            }
            Event::UserEvent(UserEvent::Menu(event)) => {
                if let Some(state) = tray_state.as_ref() {
                    if event.id == state.show_item.id() {
                        let should_show = !window.is_visible();
                        window.set_visible(should_show);
                        if should_show {
                            window.set_focus();
                        }
                        update_tray_label(state, window.is_visible());
                    } else if event.id == state.quit_item.id() {
                        save_window_state(&window, &mut settings, &config_path, &pending_window_state);
                        *control_flow = ControlFlow::Exit;
                    }
                }
            }
            Event::UserEvent(UserEvent::Tray(_event)) => {
                if tray_state.is_some() {
                    let should_show = !window.is_visible();
                    window.set_visible(should_show);
                    if should_show {
                        window.set_focus();
                    }
                    if let Some(state) = tray_state.as_ref() {
                        update_tray_label(state, window.is_visible());
                    }
                }
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                if tray_available && settings.close_to_tray {
                    window.set_visible(false);
                    save_window_state(&window, &mut settings, &config_path, &pending_window_state);
                    if let Some(state) = tray_state.as_ref() {
                        update_tray_label(state, window.is_visible());
                    }
                } else {
                    save_window_state(&window, &mut settings, &config_path, &pending_window_state);
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::WindowEvent {
                event: WindowEvent::Moved(_),
                ..
            }
            | Event::WindowEvent {
                event: WindowEvent::Resized(_),
                ..
            }
            | Event::WindowEvent {
                event: WindowEvent::ScaleFactorChanged { .. },
                ..
            } => {
                pending_window_state = Some(capture_window_state(&window));
            }
            _ => {}
        }
    });
}

fn map_webview_error(err: WryError) -> Box<dyn Error> {
    #[cfg(target_os = "linux")]
    if matches!(err, WryError::X11DisplayNotFound) {
        return std::io::Error::new(
            std::io::ErrorKind::Other,
            "X11 display not found. Wry WebKitGTK needs an X11 display on Linux. \
Ensure an X11 session is available or export DISPLAY before running.",
        )
        .into();
    }
    if matches!(err, WryError::UnsupportedWindowHandle) {
        return std::io::Error::new(
            std::io::ErrorKind::Other,
            "UnsupportedWindowHandle: WebView backend failed to acquire a compatible window handle.",
        )
        .into();
    }
    Box::new(err)
}

fn capture_window_state(window: &tao::window::Window) -> WindowState {
    let size = window.inner_size();
    let position = window.outer_position().ok();
    WindowState {
        width: size.width,
        height: size.height,
        x: position.map(|pos| pos.x),
        y: position.map(|pos| pos.y),
        maximized: window.is_maximized(),
    }
}

fn save_window_state(
    window: &tao::window::Window,
    settings: &mut Settings,
    config_path: &Path,
    pending_window_state: &Option<WindowState>,
) {
    settings.window = pending_window_state.clone().or_else(|| Some(capture_window_state(window)));
    if let Err(err) = settings.save(config_path) {
        eprintln!("Failed to save settings: {}", err);
    }
}

fn update_tray_label(state: &TrayState, visible: bool) {
    let label = if visible { "Hide" } else { "Show" };
    state.show_item.set_text(label);
}

fn create_tray() -> Result<TrayState, Box<dyn Error>> {
    let menu = Menu::new();
    let show_item = MenuItem::new("Show", true, None);
    let quit_item = MenuItem::new("Quit", true, None);
    menu.append(&show_item)?;
    menu.append(&quit_item)?;

    let icon = build_tray_icon()?;
    let tray_icon = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("ZapZap")
        .with_icon(icon)
        .build()?;

    Ok(TrayState {
        _tray_icon: tray_icon,
        show_item,
        quit_item,
    })
}

fn build_tray_icon() -> Result<Icon, tray_icon::BadIcon> {
    const SIZE: u32 = 32;
    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let is_border = x == 0 || y == 0 || x + 1 == SIZE || y + 1 == SIZE;
            let (r, g, b) = if is_border { (20, 20, 20) } else { (37, 211, 102) };
            rgba.push(r);
            rgba.push(g);
            rgba.push(b);
            rgba.push(255);
        }
    }
    Icon::from_rgba(rgba, SIZE, SIZE)
}
