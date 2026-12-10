//! Tab pages hosted directly in WebView2, outside Tauri.
//!
//! Tauri injects `window.isTauri`, its IPC bridge and a per-webview label into
//! every webview it creates. Web pages must never see those (they fingerprint
//! the user and expose Coldfox's commands), so tabs are plain WebView2
//! controllers parented to the Coldfox window. Coldfox's own interface stays a
//! Tauri webview.
//!
//! WebView2 objects belong to the UI thread: every function here must run on
//! the main thread. Creation is asynchronous (completion callbacks), so nothing
//! here ever blocks the event loop.

use crate::db::{Settings, Tracking};
use crate::state::AppState;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::core::{Interface, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, RECT};

thread_local! {
    static VIEWS: RefCell<HashMap<String, ICoreWebView2Controller>> = RefCell::default();
    static CREATING: RefCell<HashSet<String>> = RefCell::default();
    static ENVS: RefCell<HashMap<PathBuf, ICoreWebView2Environment>> = RefCell::default();
    /// Cookie/cache clearing asked for while no normal tab was open.
    static PENDING_CLEAR: RefCell<Option<(COREWEBVIEW2_BROWSING_DATA_KINDS, f64, f64)>> = RefCell::default();
}

const BROWSER_ARGS: &str = "--disable-features=msSmartScreenProtection";

/// A popup the page opened (window.open / target=_blank): the new tab becomes
/// that window, so `window.opener` keeps working (e.g. "Sign in with…").
pub struct Popup {
    pub args: ICoreWebView2NewWindowRequestedEventArgs,
    pub deferral: ICoreWebView2Deferral,
}

pub fn exists(id: &str) -> bool {
    VIEWS.with(|v| v.borrow().contains_key(id)) || CREATING.with(|c| c.borrow().contains(id))
}

fn data_dir(app: &AppHandle, window: &str) -> (PathBuf, bool) {
    let state = app.state::<AppState>();
    match state.private_dir(window) {
        Some(dir) => (dir, true),
        None => (state.data_root.join("profile"), false),
    }
}

fn with_env(dir: PathBuf, f: impl FnOnce(ICoreWebView2Environment) + 'static) {
    if let Some(env) = ENVS.with(|e| e.borrow().get(&dir).cloned()) {
        f(env);
        return;
    }
    unsafe {
        let options = CoreWebView2EnvironmentOptions::default();
        options.set_additional_browser_arguments(BROWSER_ARGS.to_string());
        let folder = HSTRING::from(dir.as_os_str());
        let key = dir.clone();
        let _ = CreateCoreWebView2EnvironmentWithOptions(
            PCWSTR::null(),
            &folder,
            &ICoreWebView2EnvironmentOptions::from(options),
            &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |hr, env| {
                if let (Ok(()), Some(env)) = (hr, env) {
                    ENVS.with(|e| e.borrow_mut().insert(key, env.clone()));
                    f(env);
                }
                Ok(())
            })),
        );
    }
}

/// Starts creating the WebView2 for a tab. When ready it loads `url` (or
/// becomes `popup`'s window) and the window is laid out again.
pub fn create(app: &AppHandle, window: &str, id: &str, url: &str, popup: Option<Popup>) {
    if exists(id) {
        return;
    }
    let Some(hwnd) = app.get_window(window).and_then(|w| w.hwnd().ok()) else { return };
    let hwnd = HWND(hwnd.0);
    CREATING.with(|c| c.borrow_mut().insert(id.to_string()));
    let (dir, private) = data_dir(app, window);
    let (app, window, id, url) = (app.clone(), window.to_string(), id.to_string(), url.to_string());
    with_env(dir, move |env| unsafe {
        let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |hr, controller| {
            CREATING.with(|c| c.borrow_mut().remove(&id));
            let finish_popup = |p: &Option<Popup>| {
                if let Some(p) = p {
                    let _ = p.deferral.Complete();
                }
            };
            // The tab may have been closed, or dragged to another window,
            // while its page was being created.
            let now_in = app.state::<AppState>().reg().get(&id).map(|t| t.window.clone());
            let (Ok(()), Some(controller)) = (hr, controller) else {
                finish_popup(&popup);
                // Its first window closed under it: try once more in the new one.
                if let Some(w) = now_in.filter(|w| *w != window) {
                    crate::tabs::webviews::layout(&app, &w);
                }
                return Ok(());
            };
            let Some(now_in) = now_in else {
                let _ = controller.Close();
                finish_popup(&popup);
                return Ok(());
            };
            let _ = controller.SetIsVisible(false);
            let core = controller.CoreWebView2()?;
            let settings = app.state::<AppState>().db.settings().unwrap_or_default();
            harden(&core, settings.tracking_prevention);
            crate::tabs::events::attach(&app, &controller, &core, &id, !private);
            VIEWS.with(|v| v.borrow_mut().insert(id.clone(), controller));
            let core2 = core.clone();
            let start = move || {
                match popup {
                    Some(p) => {
                        let _ = p.args.SetNewWindow(&core2);
                        let _ = p.deferral.Complete();
                    }
                    None => {
                        let _ = core2.Navigate(&HSTRING::from(url.as_str()));
                    }
                }
            };
            if private {
                // No saved passwords in private windows, so pages there get no
                // message channel at all.
                if let Ok(s) = core.Settings() {
                    let _ = s.SetIsWebMessageEnabled(false);
                }
                start();
            } else {
                apply_pending_clear(&core);
                // The password helper must be in place before the first page loads.
                let _ = core.AddScriptToExecuteOnDocumentCreated(
                    &HSTRING::from(crate::passwords::PAGE_SCRIPT),
                    &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |_, _| {
                        start();
                        Ok(())
                    })),
                );
            }
            // `place` moves the page under this window if the tab moved.
            crate::tabs::webviews::layout(&app, &now_in);
            if now_in != window {
                crate::tabs::webviews::layout(&app, &window);
            }
            Ok(())
        }));
        if private {
            if let Ok(options) = env.cast::<ICoreWebView2Environment10>().and_then(|e10| {
                let o = e10.CreateCoreWebView2ControllerOptions()?;
                o.SetIsInPrivateModeEnabled(true)?;
                Ok((e10, o))
            }) {
                let (e10, o) = options;
                let _ = e10.CreateCoreWebView2ControllerWithOptions(hwnd, &o, &handler);
                return;
            }
        }
        let _ = env.CreateCoreWebView2Controller(hwnd, &handler);
    });
}

/// Coldfox's privacy defaults for a page: no password autosave, no form
/// autofill, no SmartScreen URL checks, chosen tracking-prevention level.
pub fn harden(core: &ICoreWebView2, tracking: Tracking) {
    unsafe {
        if let Ok(s) = core.Settings() {
            if let Ok(s4) = s.cast::<ICoreWebView2Settings4>() {
                let _ = s4.SetIsPasswordAutosaveEnabled(false);
                let _ = s4.SetIsGeneralAutofillEnabled(false);
            }
            if let Ok(s8) = s.cast::<ICoreWebView2Settings8>() {
                let _ = s8.SetIsReputationCheckingRequired(false);
            }
        }
        if let Ok(profile) = core
            .cast::<ICoreWebView2_13>()
            .and_then(|c| c.Profile())
            .and_then(|p| p.cast::<ICoreWebView2Profile3>())
        {
            let level = match tracking {
                Tracking::Basic => COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_BASIC,
                Tracking::Balanced => COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_BALANCED,
                Tracking::Strict => COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_STRICT,
            };
            let _ = profile.SetPreferredTrackingPreventionLevel(level);
        }
    }
}

pub fn reapply_settings(s: &Settings) {
    VIEWS.with(|v| {
        for c in v.borrow().values() {
            if let Ok(core) = unsafe { c.CoreWebView2() } {
                harden(&core, s.tracking_prevention);
            }
        }
    });
}

/// Positions (logical px) and shows or hides a tab's page.
/// `parent` is the window the tab now belongs to: a tab dragged into another
/// window takes its live page along (no reload).
pub fn place(id: &str, parent: Option<isize>, rect: Option<(f64, f64, f64, f64, f64)>, visible: bool) {
    VIEWS.with(|v| {
        if let Some(c) = v.borrow().get(id) {
            unsafe {
                if let Some(p) = parent {
                    let mut now = HWND::default();
                    let _ = c.ParentWindow(&mut now);
                    if now.0 as isize != p {
                        let _ = c.SetParentWindow(HWND(p as *mut _));
                    }
                }
                if let Some((x, y, w, h, scale)) = rect {
                    let r = RECT {
                        left: (x * scale).round() as i32,
                        top: (y * scale).round() as i32,
                        right: ((x + w) * scale).round() as i32,
                        bottom: ((y + h) * scale).round() as i32,
                    };
                    let _ = c.SetBounds(r);
                }
                let _ = c.SetIsVisible(visible);
                if visible {
                    let mut parent = HWND::default();
                    if c.ParentWindow(&mut parent).is_ok() {
                        ui_to_back(parent);
                    }
                }
            }
        }
    });
}

/// The interface (a Tauri child window, class WRY_WEBVIEW) covers the whole
/// window; pages are siblings that must sit above it in the content area.
fn ui_to_back(parent: HWND) {
    use windows::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        let mut child = GetWindow(parent, GW_CHILD).unwrap_or_default();
        while !child.is_invalid() {
            let mut buf = [0u16; 32];
            let n = GetClassNameW(child, &mut buf) as usize;
            if String::from_utf16_lossy(&buf[..n]) == "WRY_WEBVIEW" {
                let _ = SetWindowPos(child, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            child = GetWindow(child, GW_HWNDNEXT).unwrap_or_default();
        }
    }
}

pub fn close(id: &str) {
    CREATING.with(|c| c.borrow_mut().remove(id));
    if let Some(c) = VIEWS.with(|v| v.borrow_mut().remove(id)) {
        unsafe {
            let _ = c.Close();
        }
    }
}

/// Forgets a private window's environment so its browser process can exit
/// and its folder can be deleted.
pub fn release_env(dir: &PathBuf) {
    ENVS.with(|e| e.borrow_mut().remove(dir));
}

pub fn with_core(id: &str, f: impl FnOnce(ICoreWebView2)) {
    let core = VIEWS.with(|v| v.borrow().get(id).and_then(|c| unsafe { c.CoreWebView2().ok() }));
    if let Some(core) = core {
        f(core);
    }
}

pub fn navigate(id: &str, url: &str) {
    with_core(id, |c| unsafe {
        let _ = c.Navigate(&HSTRING::from(url));
    });
}

pub fn notify_moved(ids: &[String]) {
    VIEWS.with(|v| {
        for id in ids {
            if let Some(c) = v.borrow().get(id) {
                unsafe {
                    let _ = c.NotifyParentWindowPositionChanged();
                }
            }
        }
    });
}

/// Clears cookies/site data and/or cache of the normal (non-private) profile.
/// `normal_ids` are tabs of normal windows; if none has a page yet, the clear
/// runs as soon as the next normal tab is created.
pub fn clear_profile(normal_ids: &[String], kinds: COREWEBVIEW2_BROWSING_DATA_KINDS, start: f64, end: f64) {
    let core = VIEWS.with(|v| {
        let v = v.borrow();
        normal_ids.iter().find_map(|id| v.get(id)).and_then(|c| unsafe { c.CoreWebView2().ok() })
    });
    match core {
        Some(core) => clear_on(&core, kinds, start, end),
        None => PENDING_CLEAR.with(|p| *p.borrow_mut() = Some((kinds, start, end))),
    }
}

fn apply_pending_clear(core: &ICoreWebView2) {
    if let Some((kinds, start, end)) = PENDING_CLEAR.with(|p| p.borrow_mut().take()) {
        clear_on(core, kinds, start, end);
    }
}

fn clear_on(core: &ICoreWebView2, kinds: COREWEBVIEW2_BROWSING_DATA_KINDS, start: f64, end: f64) {
    unsafe {
        if let Ok(profile) = core.cast::<ICoreWebView2_13>().and_then(|c| c.Profile()).and_then(|p| p.cast::<ICoreWebView2Profile2>()) {
            let _ = profile.ClearBrowsingDataInTimeRange(
                kinds,
                start,
                end,
                &ClearBrowsingDataCompletedHandler::create(Box::new(|_| Ok(()))),
            );
        }
    }
}
