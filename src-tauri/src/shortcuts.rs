//! Keyboard shortcuts pressed while a web page has focus. WebView2 swallows
//! keys, so they are caught here and forwarded to the window's UI.

use serde::Serialize;
use tauri::{AppHandle, Emitter, EventTarget, Manager};

pub fn action_for(vkey: u32, ctrl: bool, shift: bool, alt: bool) -> Option<&'static str> {
    const TAB: u32 = 0x09;
    const LEFT: u32 = 0x25;
    const RIGHT: u32 = 0x27;
    const F5: u32 = 0x74;
    let key = char::from_u32(vkey).filter(|c| c.is_ascii_uppercase());
    Some(match (ctrl, shift, alt, vkey, key) {
        (true, false, false, _, Some('T')) => "newTab",
        (true, true, false, _, Some('T')) => "reopenTab",
        (true, false, false, _, Some('W')) => "closeTab",
        (true, false, false, _, Some('L')) => "focusOmnibox",
        (true, false, false, TAB, _) => "nextTab",
        (true, true, false, TAB, _) => "prevTab",
        (true, false, false, _, Some('N')) => "newWindow",
        (true, true, false, _, Some('N')) => "newPrivateWindow",
        (false, false, false, F5, _) | (true, false, false, _, Some('R')) => "reload",
        (false, false, true, LEFT, _) => "back",
        (false, false, true, RIGHT, _) => "forward",
        (true, false, false, _, Some('H')) => "history",
        (true, false, false, _, Some('D')) => "bookmarkPage",
        (true, false, false, _, Some('J')) => "downloads",
        _ => return None,
    })
}

#[derive(Serialize, Clone)]
struct Shortcut {
    action: &'static str,
}

pub fn handle_accelerator(
    app: &AppHandle,
    tab: &str,
    args: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2AcceleratorKeyPressedEventArgs,
) {
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
    unsafe {
        let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
        let _ = args.KeyEventKind(&mut kind);
        if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN {
            return;
        }
        let mut vkey = 0u32;
        let _ = args.VirtualKey(&mut vkey);
        let down = |k: u16| GetKeyState(k as i32) < 0;
        let Some(action) = action_for(vkey, down(VK_CONTROL.0), down(VK_SHIFT.0), down(VK_MENU.0)) else {
            return;
        };
        let _ = args.SetHandled(true);
        let state = app.state::<crate::state::AppState>();
        let window = state.reg().get(tab).map(|t| t.window.clone());
        if let Some(window) = window {
            let _ = app.emit_to(
                EventTarget::webview(crate::tabs::webviews::ui_label(&window)),
                "shortcut",
                Shortcut { action },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::action_for;

    const TAB: u32 = 0x09;
    const LEFT: u32 = 0x25;
    const RIGHT: u32 = 0x27;
    const F5: u32 = 0x74;

    #[test]
    fn maps_browser_shortcuts() {
        let k = |c: char| c as u32;
        assert_eq!(action_for(k('T'), true, false, false), Some("newTab"));
        assert_eq!(action_for(k('W'), true, false, false), Some("closeTab"));
        assert_eq!(action_for(k('L'), true, false, false), Some("focusOmnibox"));
        assert_eq!(action_for(TAB, true, false, false), Some("nextTab"));
        assert_eq!(action_for(TAB, true, true, false), Some("prevTab"));
        assert_eq!(action_for(k('T'), true, true, false), Some("reopenTab"));
        assert_eq!(action_for(k('N'), true, false, false), Some("newWindow"));
        assert_eq!(action_for(k('N'), true, true, false), Some("newPrivateWindow"));
        assert_eq!(action_for(F5, false, false, false), Some("reload"));
        assert_eq!(action_for(k('R'), true, false, false), Some("reload"));
        assert_eq!(action_for(LEFT, false, false, true), Some("back"));
        assert_eq!(action_for(RIGHT, false, false, true), Some("forward"));
        assert_eq!(action_for(k('H'), true, false, false), Some("history"));
        assert_eq!(action_for(k('J'), true, false, false), Some("downloads"));
        assert_eq!(action_for(k('D'), true, false, false), Some("bookmarkPage"));
    }

    #[test]
    fn ignores_plain_keys() {
        assert_eq!(action_for('T' as u32, false, false, false), None);
        assert_eq!(action_for(LEFT, false, false, false), None);
        assert_eq!(action_for('C' as u32, true, false, false), None);
    }
}
