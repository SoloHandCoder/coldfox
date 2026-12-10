//! Saves open normal windows/tabs so they come back after a restart.

use crate::db::SessionWindow;
use crate::state::AppState;
use crate::tabs::registry::Registry;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager};

/// Normal windows only, ordered by window number; private windows never saved.
pub fn snapshot(reg: &Registry) -> Vec<SessionWindow> {
    let mut labels: Vec<_> = reg.window_labels().into_iter().filter(|l| !reg.is_private(l)).collect();
    labels.sort_by_key(|l| l.trim_start_matches('w').parse::<u64>().unwrap_or(u64::MAX));
    labels
        .iter()
        .map(|l| {
            let tabs = reg.tabs(l);
            let active = reg.active(l);
            SessionWindow {
                active: tabs.iter().position(|t| Some(&t.id) == active.as_ref()).unwrap_or(0),
                tabs: tabs
                    .into_iter()
                    .map(|t| match t.internal {
                        Some(p) => p.to_url().to_string(),
                        None => t.url,
                    })
                    .collect(),
            }
        })
        .filter(|w| !w.tabs.is_empty())
        .collect()
}

/// An empty snapshot means no normal windows are open (e.g. only a private
/// window is left). Saving it would wipe the tabs to restore next time.
pub fn should_save(windows: &[SessionWindow]) -> bool {
    !windows.is_empty()
}

static PENDING: AtomicBool = AtomicBool::new(false);
static ENABLED: AtomicBool = AtomicBool::new(false);

/// Turns saving on once startup restore is done (so restore can't clobber it).
pub fn enable() {
    ENABLED.store(true, Ordering::SeqCst);
}

/// Saves at most once per second.
pub fn schedule_save(app: &AppHandle) {
    if !ENABLED.load(Ordering::SeqCst) || PENDING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(1));
        PENDING.store(false, Ordering::SeqCst);
        save_now(&app);
    });
}

pub fn save_now(app: &AppHandle) {
    if !ENABLED.load(Ordering::SeqCst) {
        return;
    }
    let state = app.state::<AppState>();
    let windows = snapshot(&state.reg());
    if should_save(&windows) {
        let _ = state.db.save_session(&windows);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tabs::registry::{InternalPage, TabTarget};

    #[test]
    fn never_overwrites_with_empty_session() {
        assert!(!should_save(&[]));
        assert!(should_save(&[SessionWindow { tabs: vec!["https://a/".into()], active: 0 }]));
    }

    #[test]
    fn snapshot_skips_private_and_keeps_order() {
        let mut r = Registry::default();
        r.add_window("w10", false);
        r.add_window("w2", false);
        r.add_window("w3", true);
        r.create_tab("w2", TabTarget::Url("https://a/".into()), None, false);
        r.create_tab("w2", TabTarget::Url("https://b/".into()), None, true);
        r.create_tab("w3", TabTarget::Url("https://secret/".into()), None, true);
        r.create_tab("w10", TabTarget::Internal(InternalPage::Settings), None, true);
        let s = snapshot(&r);
        assert_eq!(
            s,
            vec![
                SessionWindow { tabs: vec!["https://a/".into(), "https://b/".into()], active: 1 },
                SessionWindow { tabs: vec!["coldfox://settings".into()], active: 0 },
            ]
        );
    }
}
