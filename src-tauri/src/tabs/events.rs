//! WebView2 event wiring for tab pages: URL, title, loading, history
//! buttons, favicon, popups, shortcuts.

use crate::state::AppState;
use crate::tabs::registry::TabTarget;
use crate::tabs::webviews::update_tab;
use tauri::{AppHandle, Manager};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::core::{Interface, BOOL, PWSTR};

unsafe fn read(f: impl FnOnce(*mut PWSTR) -> windows::core::Result<()>) -> String {
    let mut p = PWSTR::null();
    if f(&mut p).is_ok() { take_pwstr(p) } else { String::new() }
}

/// Reads a whole COM stream (favicons are tiny; capped at 256 KB).
unsafe fn read_stream(stream: &windows::Win32::System::Com::IStream) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        let mut n = 0u32;
        let hr = unsafe { stream.Read(buf.as_mut_ptr().cast(), buf.len() as u32, Some(&mut n)) };
        if hr.is_err() {
            return None;
        }
        if n == 0 {
            break;
        }
        out.extend_from_slice(&buf[..n as usize]);
        if out.len() > 256 * 1024 {
            return None;
        }
    }
    (!out.is_empty()).then_some(out)
}

/// Wires a freshly created tab page. Runs on the main thread.
pub fn attach(app: &AppHandle, controller: &ICoreWebView2Controller, core: &ICoreWebView2, id: &str, normal: bool) {
    let app = app.clone();
    let id = id.to_string();
    unsafe {
        let mut token = 0i64;

        let (a, t) = (app.clone(), id.clone());
        let _ = core.add_SourceChanged(
            &SourceChangedEventHandler::create(Box::new(move |sender, _| {
                if let Some(c) = sender {
                    let url = read(|p| c.Source(p));
                    update_tab(&a, &t, |s| s.url = url);
                }
                Ok(())
            })),
            &mut token,
        );

        let (a, t) = (app.clone(), id.clone());
        let _ = core.add_HistoryChanged(
            &HistoryChangedEventHandler::create(Box::new(move |sender, _| {
                if let Some(c) = sender {
                    let (mut back, mut fwd) = (BOOL(0), BOOL(0));
                    let _ = c.CanGoBack(&mut back);
                    let _ = c.CanGoForward(&mut fwd);
                    update_tab(&a, &t, |s| {
                        s.can_go_back = back.as_bool();
                        s.can_go_forward = fwd.as_bool();
                    });
                }
                Ok(())
            })),
            &mut token,
        );

        let (a, t) = (app.clone(), id.clone());
        let _ = core.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, _| {
                update_tab(&a, &t, |s| s.loading = true);
                Ok(())
            })),
            &mut token,
        );

        let (a, t) = (app.clone(), id.clone());
        let _ = core.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |sender, _| {
                update_tab(&a, &t, |s| s.loading = false);
                if let Some(c) = sender {
                    let url = read(|p| c.Source(p));
                    let title = read(|p| c.DocumentTitle(p));
                    crate::history::record_visit(&a, &t, &url, &title);
                }
                Ok(())
            })),
            &mut token,
        );

        let (a, t) = (app.clone(), id.clone());
        let _ = core.add_DocumentTitleChanged(
            &DocumentTitleChangedEventHandler::create(Box::new(move |sender, _| {
                if let Some(c) = sender {
                    let title = read(|p| c.DocumentTitle(p));
                    let url = read(|p| c.Source(p));
                    crate::history::record_title(&a, &t, &url, &title);
                    update_tab(&a, &t, |s| s.title = title);
                }
                Ok(())
            })),
            &mut token,
        );

        if let Ok(core15) = core.cast::<ICoreWebView2_15>() {
            let (a, t) = (app.clone(), id.clone());
            let _ = core15.add_FaviconChanged(
                &FaviconChangedEventHandler::create(Box::new(move |sender, _| {
                    if let Some(c) = sender.and_then(|c| c.cast::<ICoreWebView2_15>().ok()) {
                        let (a2, t2) = (a.clone(), t.clone());
                        // The icon comes from WebView2's own cache as PNG bytes; the UI shows it
                        // as a data: URL, so Coldfox's interface never fetches anything.
                        let _ = c.GetFavicon(
                            COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG,
                            &GetFaviconCompletedHandler::create(Box::new(move |hr, stream| {
                                let icon = if hr.is_ok() { stream.and_then(|s| read_stream(&s)) } else { None };
                                let url = icon.map(|b| {
                                    use base64::Engine;
                                    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(b))
                                });
                                update_tab(&a2, &t2, |s| s.favicon = url);
                                Ok(())
                            })),
                        );
                    }
                    Ok(())
                })),
                &mut token,
            );
        }

        let (a, t) = (app.clone(), id.clone());
        let _ = controller.add_AcceleratorKeyPressed(
            &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    crate::shortcuts::handle_accelerator(&a, &t, &args);
                }
                Ok(())
            })),
            &mut token,
        );

        crate::downloads::attach(&app, core, &id);

        // Password helper messages (normal windows only). The address used is
        // WebView2's own record of the sending page, never the page's claim.
        if normal {
            let (a, t) = (app.clone(), id.clone());
            let _ = core.add_WebMessageReceived(
                &WebMessageReceivedEventHandler::create(Box::new(move |sender, args| {
                    let (Some(c), Some(args)) = (sender, args) else { return Ok(()) };
                    let source = read(|p| args.Source(p));
                    let json = read(|p| args.WebMessageAsJson(p));
                    if let Some(reply) = crate::passwords::handle_page_message(&a, &t, &source, &json) {
                        let _ = c.PostWebMessageAsJson(&windows::core::HSTRING::from(reply));
                    }
                    Ok(())
                })),
                &mut token,
            );
        }

        // window.open / target=_blank: a new tab next to this one becomes the
        // popup window, so the opener link (e.g. "Sign in with…") survives.
        let (a, t) = (app.clone(), id.clone());
        let _ = core.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let url = read(|p| args.Uri(p));
                let state = a.state::<AppState>();
                let Some(window) = state.reg().get(&t).map(|x| x.window.clone()) else { return Ok(()) };
                let deferral = args.GetDeferral()?;
                let new_id = state.reg().create_tab(&window, TabTarget::Url(url.clone()), Some(&t), true);
                crate::tabs::native::create(&a, &window, &new_id, &url, Some(crate::tabs::native::Popup { args, deferral }));
                crate::tabs::webviews::layout(&a, &window);
                Ok(())
            })),
            &mut token,
        );
    }
}
