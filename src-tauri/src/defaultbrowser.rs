//! Registers Coldfox with Windows as a web browser (for the current user),
//! so it can be picked as the default in Windows Settings. Windows doesn't
//! let apps make themselves the default; Coldfox opens the right Settings page.
//! (Registration runs in installed builds only, hence unused in debug.)
#![cfg_attr(debug_assertions, allow(dead_code))]

use tauri::AppHandle;

const URL_PROGID: &str = "ColdfoxURL";
const HTML_PROGID: &str = "ColdfoxHTML";
const CLIENT: &str = r"Software\Clients\StartMenuInternet\Coldfox";

/// (key under HKCU, value name ("" = default), value) to write.
pub fn registry_entries(exe: &str) -> Vec<(String, String, String)> {
    let open = format!("\"{exe}\" \"%1\"");
    let icon = format!("{exe},0");
    let mut v: Vec<(String, String, String)> = Vec::new();
    let mut put = |k: &str, n: &str, val: &str| v.push((k.to_string(), n.to_string(), val.to_string()));
    for (progid, name) in [(URL_PROGID, "Coldfox URL"), (HTML_PROGID, "Coldfox HTML Document")] {
        let base = format!(r"Software\Classes\{progid}");
        put(&base, "", name);
        if progid == URL_PROGID {
            put(&base, "URL Protocol", "");
        }
        put(&format!(r"{base}\DefaultIcon"), "", &icon);
        put(&format!(r"{base}\shell\open\command"), "", &open);
    }
    put(CLIENT, "", "Coldfox");
    put(&format!(r"{CLIENT}\DefaultIcon"), "", &icon);
    put(&format!(r"{CLIENT}\shell\open\command"), "", &format!("\"{exe}\""));
    let caps = format!(r"{CLIENT}\Capabilities");
    put(&caps, "ApplicationName", "Coldfox");
    put(&caps, "ApplicationDescription", "A fast, private browser");
    put(&caps, "ApplicationIcon", &icon);
    put(&format!(r"{caps}\StartMenu"), "StartMenuInternet", "Coldfox");
    for scheme in ["http", "https"] {
        put(&format!(r"{caps}\URLAssociations"), scheme, URL_PROGID);
    }
    for ext in [".html", ".htm", ".xhtml", ".shtml", ".svg"] {
        put(&format!(r"{caps}\FileAssociations"), ext, HTML_PROGID);
    }
    put(r"Software\RegisteredApplications", "Coldfox", &caps);
    v
}

/// Writes the registration for the running exe (installed builds only).
pub fn register() {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let Ok(exe) = std::env::current_exe() else { return };
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    for (key, name, value) in registry_entries(&exe.to_string_lossy()) {
        if let Ok((k, _)) = hkcu.create_subkey(&key) {
            let _ = k.set_value(&name, &value);
        }
    }
}

#[tauri::command]
pub fn default_browser_status() -> bool {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice")
        .and_then(|k| k.get_value::<String, _>("ProgId"))
        .is_ok_and(|p| p == URL_PROGID)
}

/// Opens Windows Settings at Coldfox's default-apps page.
#[tauri::command]
pub fn default_browser_open(_app: AppHandle) {
    use windows::core::HSTRING;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    unsafe {
        ShellExecuteW(
            None,
            &HSTRING::from("open"),
            &HSTRING::from("ms-settings:defaultapps?registeredAppUser=Coldfox"),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registration_covers_links_and_pages() {
        let e = registry_entries(r"C:\Apps\Coldfox\coldfox.exe");
        let get = |k: &str, n: &str| e.iter().find(|(kk, nn, _)| kk == k && nn == n).map(|x| x.2.as_str());
        assert_eq!(get(r"Software\Classes\ColdfoxURL\shell\open\command", ""), Some(r#""C:\Apps\Coldfox\coldfox.exe" "%1""#));
        let caps = r"Software\Clients\StartMenuInternet\Coldfox\Capabilities";
        assert_eq!(get(&format!(r"{caps}\URLAssociations"), "https"), Some("ColdfoxURL"));
        assert_eq!(get(&format!(r"{caps}\FileAssociations"), ".html"), Some("ColdfoxHTML"));
        assert_eq!(get(r"Software\RegisteredApplications", "Coldfox"), Some(caps));
    }
}
