#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{
    cell::Cell,
    fs,
    path::PathBuf,
    rc::Rc,
};

use serde::{Deserialize, Serialize};
use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::{Fullscreen, Window, WindowBuilder},
};
use wry::{
    dpi::{LogicalPosition, LogicalSize},
    NewWindowResponse, PageLoadEvent, Rect, WebView, WebViewBuilder,
};

const TOOLBAR_HTML: &str = include_str!("toolbar.html");
const NEWTAB_HTML: &str = include_str!("newtab.html");
const TOOLBAR_HEIGHT: f64 = 88.0;
const NEW_TAB_URL: &str = "about:newtab";

/// Sincroniza la pantalla completa HTML5 (YouTube, reproductores, etc.) con la ventana nativa.
const FULLSCREEN_SYNC_JS: &str = r#"
(() => {
  const notify = () => {
    const enabled = Boolean(document.fullscreenElement || document.webkitFullscreenElement);
    try {
      window.ipc.postMessage(JSON.stringify({ type: "set_fullscreen", enabled }));
    } catch (_) {}
  };
  document.addEventListener("fullscreenchange", notify, true);
  document.addEventListener("webkitfullscreenchange", notify, true);
})();
"#;

/// Script ligero para YouTube: oculta banners/overlays publicitarios y acelera/salta anuncios
/// cuando el escudo está activo en nivel Medio (2) o Estricto (3).
const YOUTUBE_AD_JS: &str = r#"
(() => {
  if (!/(^|\.)youtube\.com$/.test(location.hostname)) return;
  const style = document.createElement('style');
  style.textContent = `
    ytd-ad-slot-renderer,
    ytd-banner-promo-renderer,
    ytd-promoted-sparkles-web-renderer,
    ytd-display-ad-renderer,
    ytd-companion-slot-renderer,
    #player-ads,
    .ytp-ad-overlay-container,
    .ytp-ad-message-container { display: none !important; }
  `;
  const inject = () => {
    if (!document.head) return;
    if (!document.head.contains(style)) document.head.appendChild(style);
  };
  inject();
  setInterval(() => {
    inject();
    const player = document.querySelector('.html5-video-player');
    const video = document.querySelector('video');
    if (player && player.classList.contains('ad-showing') && video) {
      video.muted = true;
      if (isFinite(video.duration) && video.duration > 0) {
        video.currentTime = video.duration;
      }
    }
    const skip = document.querySelector(
      '.ytp-ad-skip-button, .ytp-ad-skip-button-modern, .ytp-skip-ad-button'
    );
    if (skip) skip.click();
  }, 500);
})();
"#;

/// Nivel 1 (Suave): popups, publicidad intrusiva y mineros.
const BLOCKED_HOSTS_LOW: &[&str] = &[
    "popads.net",
    "popcash.net",
    "propellerads.com",
    "adcash.com",
    "coinhive.com",
    "zedo.com",
    "mgid.com",
];

/// Nivel 2 (Estándar): redes publicitarias y rastreadores principales.
const BLOCKED_HOSTS_MEDIUM: &[&str] = &[
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "google-analytics.com",
    "googletagmanager.com",
    "adservice.google.com",
    "scorecardresearch.com",
    "quantserve.com",
    "taboola.com",
    "outbrain.com",
    "criteo.com",
    "adnxs.com",
    "rubiconproject.com",
    "pubmatic.com",
];

/// Nivel 3 (Estricto): telemetría, grabación de sesiones y píxeles sociales.
const BLOCKED_HOSTS_STRICT: &[&str] = &[
    "hotjar.com",
    "mixpanel.com",
    "segment.io",
    "amplitude.com",
    "clarity.ms",
    "fullstory.com",
    "sentry.io",
    "bugsnag.com",
    "connect.facebook.net",
    "analytics.tiktok.com",
    "bat.bing.com",
    "ads-twitter.com",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Bookmark {
    title: String,
    url: String,
}

#[derive(Debug, Clone, Serialize)]
struct TabSnapshot {
    id: u64,
    title: String,
    url: String,
    loading: bool,
}

#[derive(Debug, Clone, Serialize)]
struct UiState {
    tabs: Vec<TabSnapshot>,
    active_id: u64,
    bookmarks: Vec<Bookmark>,
    shield_level: u8,
    blocked_count: u64,
    search_engine: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum IpcCommand {
    Ready,
    Navigate { url: String },
    NewTab { url: Option<String> },
    SwitchTab { id: u64 },
    CloseTab { id: u64 },
    Back,
    Forward,
    Reload,
    Home,
    ToggleBookmark,
    RemoveBookmark { url: String },
    SetShieldLevel { level: u8 },
    SetSearchEngine { engine: String },
    SetFullscreen { enabled: bool },
}

#[derive(Debug, Clone)]
enum UserEvent {
    Ipc(IpcCommand),
    TabTitleChanged { id: u64, title: String },
    TabLoadChanged { id: u64, url: String, loading: bool },
    OpenInNewTab { url: String },
    BlockedRequest,
}

struct Tab {
    id: u64,
    title: String,
    url: String,
    loading: bool,
    webview: WebView,
}

struct BrowserState {
    next_id: u64,
    tabs: Vec<Tab>,
    active_id: u64,
    bookmarks: Vec<Bookmark>,
    shield_level: Rc<Cell<u8>>,
    blocked_count: u64,
    search_engine: String,
    is_fullscreen: bool,
}

impl BrowserState {
    fn active_tab(&self) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == self.active_id)
    }

    fn active_tab_mut(&mut self) -> Option<&mut Tab> {
        let id = self.active_id;
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    fn snapshot(&self) -> UiState {
        UiState {
            tabs: self
                .tabs
                .iter()
                .map(|t| TabSnapshot {
                    id: t.id,
                    title: t.title.clone(),
                    url: if t.url == NEW_TAB_URL {
                        String::new()
                    } else {
                        t.url.clone()
                    },
                    loading: t.loading,
                })
                .collect(),
            active_id: self.active_id,
            bookmarks: self.bookmarks.clone(),
            shield_level: self.shield_level.get(),
            blocked_count: self.blocked_count,
            search_engine: self.search_engine.clone(),
        }
    }
}

fn config_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return PathBuf::from(appdata).join("rust-mini-browser");
    }

    #[cfg(not(target_os = "windows"))]
    {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
            return PathBuf::from(xdg).join("rust-mini-browser");
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(".config").join("rust-mini-browser");
        }
    }

    PathBuf::from(".")
}

fn bookmarks_path() -> PathBuf {
    config_dir().join("bookmarks.json")
}

fn load_bookmarks() -> Vec<Bookmark> {
    let path = bookmarks_path();
    if let Ok(content) = fs::read_to_string(path) {
        if let Ok(list) = serde_json::from_str::<Vec<Bookmark>>(&content) {
            return list;
        }
    }
    vec![
        Bookmark {
            title: "DuckDuckGo".into(),
            url: "https://duckduckgo.com/".into(),
        },
        Bookmark {
            title: "Wikipedia".into(),
            url: "https://es.wikipedia.org/".into(),
        },
        Bookmark {
            title: "GitHub".into(),
            url: "https://github.com/".into(),
        },
    ]
}

fn save_bookmarks(bookmarks: &[Bookmark]) {
    let dir = config_dir();
    let _ = fs::create_dir_all(&dir);
    if let Ok(json) = serde_json::to_string_pretty(bookmarks) {
        let _ = fs::write(bookmarks_path(), json);
    }
}

fn normalize_url(raw: &str, engine: &str) -> String {
    let input = raw.trim();
    if input.is_empty() {
        return NEW_TAB_URL.to_string();
    }
    if input.eq_ignore_ascii_case(NEW_TAB_URL) || input.eq_ignore_ascii_case("home") {
        return NEW_TAB_URL.to_string();
    }
    if input.starts_with("http://")
        || input.starts_with("https://")
        || input.starts_with("about:")
    {
        return input.to_string();
    }
    // Si no tiene espacios y parece dominio o IP/localhost, asumimos https:// (o http:// para localhost).
    let looks_like_url = !input.contains(' ')
        && (input.contains('.')
            || input.starts_with("localhost")
            || input.starts_with("127.0.0.1"));
    if looks_like_url {
        if input.starts_with("localhost") || input.starts_with("127.0.0.1") {
            return format!("http://{input}");
        }
        return format!("https://{input}");
    }
    // Búsqueda con el motor elegido por el usuario.
    let q = encode_query(input);
    match engine {
        "duckduckgo" => format!("https://duckduckgo.com/?q={q}"),
        "bing" => format!("https://www.bing.com/search?q={q}"),
        "brave" => format!("https://search.brave.com/search?q={q}"),
        _ => format!("https://www.google.com/search?q={q}"),
    }
}

fn encode_query(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn extract_host(url: &str) -> Option<&str> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let host_port = rest.split(['/', '?', '#']).next()?;
    let host = host_port.split(':').next()?;
    Some(host)
}

fn host_matches(lower: &str, list: &[&str]) -> bool {
    list.iter()
        .any(|blocked| lower == *blocked || lower.ends_with(&format!(".{blocked}")))
}

fn is_blocked_url(url: &str, level: u8) -> bool {
    if level == 0 {
        return false;
    }
    let Some(host) = extract_host(url) else {
        return false;
    };
    let lower = host.to_ascii_lowercase();
    if level >= 1 && host_matches(&lower, BLOCKED_HOSTS_LOW) {
        return true;
    }
    if level >= 2 && host_matches(&lower, BLOCKED_HOSTS_MEDIUM) {
        return true;
    }
    if level >= 3 && host_matches(&lower, BLOCKED_HOSTS_STRICT) {
        return true;
    }
    false
}

fn logical_window_size(window: &Window) -> (f64, f64) {
    let size = window.inner_size().to_logical::<f64>(window.scale_factor());
    (size.width.max(1.0), size.height.max(1.0))
}

fn toolbar_rect(window: &Window) -> Rect {
    let (w, _h) = logical_window_size(window);
    Rect {
        position: LogicalPosition::new(0.0, 0.0).into(),
        size: LogicalSize::new(w, TOOLBAR_HEIGHT).into(),
    }
}

fn content_rect(window: &Window) -> Rect {
    let (w, h) = logical_window_size(window);
    Rect {
        position: LogicalPosition::new(0.0, TOOLBAR_HEIGHT).into(),
        size: LogicalSize::new(w, (h - TOOLBAR_HEIGHT).max(1.0)).into(),
    }
}

fn full_content_rect(window: &Window) -> Rect {
    let (w, h) = logical_window_size(window);
    Rect {
        position: LogicalPosition::new(0.0, 0.0).into(),
        size: LogicalSize::new(w, h).into(),
    }
}

fn apply_layout(window: &Window, toolbar: &WebView, state: &BrowserState) {
    if state.is_fullscreen {
        let _ = toolbar.set_visible(false);
        let rect = full_content_rect(window);
        for tab in &state.tabs {
            let _ = tab.webview.set_bounds(rect);
        }
    } else {
        let _ = toolbar.set_visible(true);
        let _ = toolbar.set_bounds(toolbar_rect(window));
        let rect = content_rect(window);
        for tab in &state.tabs {
            let _ = tab.webview.set_bounds(rect);
        }
    }
}

fn build_tab_webview(
    id: u64,
    url: &str,
    window: &Window,
    proxy: &EventLoopProxy<UserEvent>,
    shield_level: &Rc<Cell<u8>>,
) -> wry::Result<WebView> {
    let proxy_ipc = proxy.clone();
    let proxy_title = proxy.clone();
    let proxy_load = proxy.clone();
    let proxy_nav = proxy.clone();
    let proxy_new = proxy.clone();
    let shield = Rc::clone(shield_level);

    let mut builder = WebViewBuilder::new()
        .with_bounds(content_rect(window))
        .with_devtools(cfg!(debug_assertions))
        .with_initialization_script(FULLSCREEN_SYNC_JS)
        .with_initialization_script(YOUTUBE_AD_JS)
        .with_ipc_handler(move |req| {
            if let Ok(cmd) = serde_json::from_str::<IpcCommand>(req.body()) {
                let _ = proxy_ipc.send_event(UserEvent::Ipc(cmd));
            }
        })
        .with_document_title_changed_handler(move |title| {
            let _ = proxy_title.send_event(UserEvent::TabTitleChanged { id, title });
        })
        .with_on_page_load_handler(move |event, loaded_url| {
            let loading = matches!(event, PageLoadEvent::Started);
            let _ = proxy_load.send_event(UserEvent::TabLoadChanged {
                id,
                url: loaded_url,
                loading,
            });
        })
        .with_navigation_handler(move |nav_url| {
            if nav_url.starts_with("javascript:") || nav_url.starts_with("vbscript:") {
                return false;
            }
            if is_blocked_url(&nav_url, shield.get()) {
                let _ = proxy_nav.send_event(UserEvent::BlockedRequest);
                return false;
            }
            true
        })
        .with_new_window_req_handler(move |req_url, _features| {
            if req_url.starts_with("http://") || req_url.starts_with("https://") {
                let _ = proxy_new.send_event(UserEvent::OpenInNewTab { url: req_url });
            }
            NewWindowResponse::Deny
        });

    builder = if url == NEW_TAB_URL {
        builder.with_html(NEWTAB_HTML)
    } else {
        builder.with_url(url)
    };

    builder.build_as_child(window)
}

fn push_ui_state(toolbar: &WebView, state: &BrowserState, window: &Window) {
    if let Ok(json) = serde_json::to_string(&state.snapshot()) {
        let js = format!("window.__updateState && window.__updateState({json});");
        let _ = toolbar.evaluate_script(&js);
    }
    if let Some(active) = state.active_tab() {
        let title = if active.title.is_empty() {
            "Céfiro".to_string()
        } else {
            format!("{} — Céfiro", active.title)
        };
        window.set_title(&title);
    }
}

fn show_only_active_tab(state: &BrowserState) {
    for tab in &state.tabs {
        let _ = tab.webview.set_visible(tab.id == state.active_id);
    }
}

fn open_new_tab(
    url: &str,
    window: &Window,
    proxy: &EventLoopProxy<UserEvent>,
    state: &mut BrowserState,
) {
    let normalized = normalize_url(url, &state.search_engine);
    let id = state.next_id;
    state.next_id += 1;

    if let Ok(webview) = build_tab_webview(id, &normalized, window, proxy, &state.shield_level) {
        let title = if normalized == NEW_TAB_URL {
            "Nueva pestaña".to_string()
        } else {
            normalized.clone()
        };
        let loading = normalized != NEW_TAB_URL;
        state.tabs.push(Tab {
            id,
            title,
            url: normalized,
            loading,
            webview,
        });
        state.active_id = id;
        show_only_active_tab(state);
    }
}

fn navigate_active_tab(url: &str, state: &mut BrowserState) {
    let normalized = normalize_url(url, &state.search_engine);
    if let Some(tab) = state.active_tab_mut() {
        tab.url = normalized.clone();
        if normalized == NEW_TAB_URL {
            tab.title = "Nueva pestaña".to_string();
            tab.loading = false;
            let _ = tab.webview.load_html(NEWTAB_HTML);
        } else {
            tab.loading = true;
            let _ = tab.webview.load_url(&normalized);
        }
    }
}

fn show_error_dialog(message: &str) {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "user32")]
        extern "system" {
            fn MessageBoxW(
                hwnd: *mut core::ffi::c_void,
                text: *const u16,
                caption: *const u16,
                utype: u32,
            ) -> i32;
        }
        let title: Vec<u16> = "Céfiro — Error\0".encode_utf16().collect();
        let mut body: Vec<u16> = message.encode_utf16().collect();
        body.push(0);
        unsafe {
            MessageBoxW(core::ptr::null_mut(), body.as_ptr(), title.as_ptr(), 0x10);
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        eprintln!("{message}");
    }
}

fn run() -> wry::Result<()> {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title("Céfiro")
        .with_inner_size(tao::dpi::LogicalSize::new(1180.0, 760.0))
        .with_min_inner_size(tao::dpi::LogicalSize::new(520.0, 360.0))
        .build(&event_loop)
        .expect("No se pudo crear la ventana principal");

    let proxy_toolbar = proxy.clone();
    let toolbar = WebViewBuilder::new()
        .with_html(TOOLBAR_HTML)
        .with_bounds(toolbar_rect(&window))
        .with_ipc_handler(move |req| {
            if let Ok(cmd) = serde_json::from_str::<IpcCommand>(req.body()) {
                let _ = proxy_toolbar.send_event(UserEvent::Ipc(cmd));
            }
        })
        .build_as_child(&window)?;

    let mut state = BrowserState {
        next_id: 1,
        tabs: Vec::new(),
        active_id: 1,
        bookmarks: load_bookmarks(),
        shield_level: Rc::new(Cell::new(2)),
        blocked_count: 0,
        search_engine: "google".to_string(),
        is_fullscreen: false,
    };

    let initial_url = std::env::args()
        .nth(1)
        .unwrap_or_else(|| NEW_TAB_URL.to_string());
    open_new_tab(&initial_url, &window, &proxy, &mut state);
    push_ui_state(&toolbar, &state, &window);

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => {
                    *control_flow = ControlFlow::Exit;
                }
                WindowEvent::Resized(_) => {
                    apply_layout(&window, &toolbar, &state);
                }
                _ => {}
            },
            Event::UserEvent(user_event) => match user_event {
                UserEvent::Ipc(cmd) => {
                    match cmd {
                        IpcCommand::Ready => {}
                        IpcCommand::Navigate { url } => navigate_active_tab(&url, &mut state),
                        IpcCommand::NewTab { url } => {
                            open_new_tab(
                                url.as_deref().unwrap_or(NEW_TAB_URL),
                                &window,
                                &proxy,
                                &mut state,
                            );
                        }
                        IpcCommand::SwitchTab { id } => {
                            if state.tabs.iter().any(|t| t.id == id) {
                                state.active_id = id;
                                show_only_active_tab(&state);
                            }
                        }
                        IpcCommand::CloseTab { id } => {
                            if let Some(pos) = state.tabs.iter().position(|t| t.id == id) {
                                state.tabs.remove(pos);
                                if state.tabs.is_empty() {
                                    open_new_tab(NEW_TAB_URL, &window, &proxy, &mut state);
                                } else if state.active_id == id {
                                    let next_idx = pos.saturating_sub(1);
                                    state.active_id = state.tabs[next_idx].id;
                                    show_only_active_tab(&state);
                                }
                            }
                        }
                        IpcCommand::Back => {
                            if let Some(tab) = state.active_tab() {
                                let _ = tab.webview.evaluate_script("history.back();");
                            }
                        }
                        IpcCommand::Forward => {
                            if let Some(tab) = state.active_tab() {
                                let _ = tab.webview.evaluate_script("history.forward();");
                            }
                        }
                        IpcCommand::Reload => {
                            if let Some(tab) = state.active_tab() {
                                if tab.url == NEW_TAB_URL {
                                    let _ = tab.webview.load_html(NEWTAB_HTML);
                                } else {
                                    let _ = tab.webview.reload();
                                }
                            }
                        }
                        IpcCommand::Home => navigate_active_tab(NEW_TAB_URL, &mut state),
                        IpcCommand::ToggleBookmark => {
                            if let Some(tab) = state.active_tab() {
                                if tab.url != NEW_TAB_URL && !tab.url.is_empty() {
                                    if let Some(pos) =
                                        state.bookmarks.iter().position(|b| b.url == tab.url)
                                    {
                                        state.bookmarks.remove(pos);
                                    } else {
                                        let label = if tab.title.trim().is_empty() {
                                            tab.url.clone()
                                        } else {
                                            tab.title.clone()
                                        };
                                        state.bookmarks.push(Bookmark {
                                            title: label,
                                            url: tab.url.clone(),
                                        });
                                    }
                                    save_bookmarks(&state.bookmarks);
                                }
                            }
                        }
                        IpcCommand::RemoveBookmark { url } => {
                            state.bookmarks.retain(|b| b.url != url);
                            save_bookmarks(&state.bookmarks);
                        }
                        IpcCommand::SetShieldLevel { level } => {
                            state.shield_level.set(level.min(3));
                        }
                        IpcCommand::SetSearchEngine { engine } => {
                            if matches!(engine.as_str(), "google" | "duckduckgo" | "bing" | "brave") {
                                state.search_engine = engine;
                            }
                        }
                        IpcCommand::SetFullscreen { enabled } => {
                            state.is_fullscreen = enabled;
                            if enabled {
                                window.set_fullscreen(Some(Fullscreen::Borderless(None)));
                            } else {
                                window.set_fullscreen(None);
                            }
                            apply_layout(&window, &toolbar, &state);
                        }
                    }
                    push_ui_state(&toolbar, &state, &window);
                }
                UserEvent::TabTitleChanged { id, title } => {
                    if let Some(tab) = state.tabs.iter_mut().find(|t| t.id == id) {
                        if tab.url != NEW_TAB_URL && !title.trim().is_empty() {
                            tab.title = title;
                            push_ui_state(&toolbar, &state, &window);
                        }
                    }
                }
                UserEvent::TabLoadChanged { id, url, loading } => {
                    if let Some(tab) = state.tabs.iter_mut().find(|t| t.id == id) {
                        // Mantener URL vacía en la página de inicio local (about:blank).
                        if !(tab.url == NEW_TAB_URL
                            && (url == "about:blank" || url.starts_with("data:")))
                        {
                            tab.url = url;
                        }
                        tab.loading = loading;
                        push_ui_state(&toolbar, &state, &window);
                    }
                }
                UserEvent::OpenInNewTab { url } => {
                    open_new_tab(&url, &window, &proxy, &mut state);
                    push_ui_state(&toolbar, &state, &window);
                }
                UserEvent::BlockedRequest => {
                    state.blocked_count += 1;
                    push_ui_state(&toolbar, &state, &window);
                }
            },
            _ => {}
        }
    });
}

#[cfg(target_os = "windows")]
fn start_ram_autocleaner() {
    use core::ffi::c_void;

    const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
    const PROCESS_QUERY_INFORMATION: u32 = 0x0400;
    const PROCESS_SET_QUOTA: u32 = 0x0100;
    const MAX_PATH: usize = 260;
    // Límite estricto de 250 MB (activamos recorte suave desde 235 MB para no pasarnos).
    const RAM_LIMIT_BYTES: usize = 235 * 1024 * 1024;

    #[repr(C)]
    struct ProcessEntry32W {
        dw_size: u32,
        cnt_usage: u32,
        th32_process_id: u32,
        th32_default_heap_id: usize,
        th32_module_id: u32,
        cnt_threads: u32,
        th32_parent_process_id: u32,
        pc_pri_class_base: i32,
        dw_flags: u32,
        sz_exe_file: [u16; MAX_PATH],
    }

    #[repr(C)]
    struct ProcessMemoryCounters {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateToolhelp32Snapshot(dw_flags: u32, th32_process_id: u32) -> *mut c_void;
        fn Process32FirstW(h_snapshot: *mut c_void, lppe: *mut ProcessEntry32W) -> i32;
        fn Process32NextW(h_snapshot: *mut c_void, lppe: *mut ProcessEntry32W) -> i32;
        fn OpenProcess(dw_desired_access: u32, b_inherit_handle: i32, dw_process_id: u32) -> *mut c_void;
        fn CloseHandle(h_object: *mut c_void) -> i32;
        fn GetCurrentProcess() -> *mut c_void;
        fn GetCurrentProcessId() -> u32;
        fn SetProcessWorkingSetSizeEx(
            h_process: *mut c_void,
            dw_minimum_working_set_size: usize,
            dw_maximum_working_set_size: usize,
            flags: u32,
        ) -> i32;
    }

    #[link(name = "psapi")]
    extern "system" {
        fn EmptyWorkingSet(h_process: *mut c_void) -> i32;
        fn GetProcessMemoryInfo(
            process: *mut c_void,
            ppsmem_counters: *mut ProcessMemoryCounters,
            cb: u32,
        ) -> i32;
    }

    unsafe fn working_set_bytes(h: *mut c_void) -> usize {
        let mut pmc = core::mem::zeroed::<ProcessMemoryCounters>();
        pmc.cb = core::mem::size_of::<ProcessMemoryCounters>() as u32;
        if GetProcessMemoryInfo(h, &mut pmc, pmc.cb) != 0 {
            pmc.working_set_size
        } else {
            0
        }
    }

    std::thread::spawn(|| {
        let target = "msedgewebview2.exe";
        let my_pid = unsafe { GetCurrentProcessId() };
        // Esperamos 4 s tras el arranque para no frenar la apertura inicial.
        std::thread::sleep(std::time::Duration::from_secs(4));

        loop {
            unsafe {
                let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
                if !snap.is_null() && snap as isize != -1 {
                    let mut total_bytes = working_set_bytes(GetCurrentProcess());
                    let mut handles: Vec<*mut c_void> = Vec::new();

                    let mut entry = core::mem::zeroed::<ProcessEntry32W>();
                    entry.dw_size = core::mem::size_of::<ProcessEntry32W>() as u32;

                    if Process32FirstW(snap, &mut entry) != 0 {
                        loop {
                            let len = entry
                                .sz_exe_file
                                .iter()
                                .position(|&c| c == 0)
                                .unwrap_or(MAX_PATH);
                            let name = String::from_utf16_lossy(&entry.sz_exe_file[..len]);
                            if name.eq_ignore_ascii_case(target)
                                && (entry.th32_parent_process_id == my_pid || entry.th32_process_id != my_pid)
                            {
                                let h = OpenProcess(
                                    PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA,
                                    0,
                                    entry.th32_process_id,
                                );
                                if !h.is_null() {
                                    total_bytes = total_bytes.saturating_add(working_set_bytes(h));
                                    handles.push(h);
                                }
                            }
                            if Process32NextW(snap, &mut entry) == 0 {
                                break;
                            }
                        }
                    }
                    CloseHandle(snap);

                    // Solo recorta RAM si el total supera ~235 MB, evitando lag en uso normal.
                    if total_bytes > RAM_LIMIT_BYTES {
                        let _ = EmptyWorkingSet(GetCurrentProcess());
                        let _ = SetProcessWorkingSetSizeEx(GetCurrentProcess(), usize::MAX, usize::MAX, 0);
                        for h in &handles {
                            let _ = EmptyWorkingSet(*h);
                        }
                    }

                    for h in handles {
                        CloseHandle(h);
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_secs(6));
        }
    });
}

fn main() {
    // Optimiza velocidad de arranque/búsqueda y limita WebView2 por debajo de 250 MB de RAM.
    #[cfg(target_os = "windows")]
    {
        std::env::set_var(
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
            "--process-per-site --renderer-process-limit=1 --disable-background-networking --disable-component-update --disable-default-apps --disable-extensions --disable-sync --enable-features=HighEfficiencyModeAvailable,TabDiscarding --js-flags=--max-old-space-size=128",
        );
        start_ram_autocleaner();
    }

    if let Err(err) = run() {
        let msg = format!(
            "No se pudo iniciar Céfiro.\n\n\
             Detalle: {err}\n\n\
             Verifica que Microsoft Edge WebView2 Runtime esté instalado correctamente en Windows."
        );
        show_error_dialog(&msg);
        std::process::exit(1);
    }
}
