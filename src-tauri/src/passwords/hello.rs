//! Windows Hello / Windows sign-in check before showing a saved password.
//! A successful check is trusted for one minute, like Edge and Chrome.

use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::{factory, HSTRING};
use windows_future::IAsyncOperation;
use windows::Security::Credentials::UI::{
    UserConsentVerificationResult, UserConsentVerifier, UserConsentVerifierAvailability,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::IUserConsentVerifierInterop;

static LAST_OK: Mutex<Option<Instant>> = Mutex::new(None);
const GRACE: Duration = Duration::from_secs(60);

/// Blocks until the user confirms (call from a background thread).
pub fn verify(hwnd: isize, message: &str) -> Result<(), String> {
    if LAST_OK.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|t| t.elapsed() < GRACE) {
        return Ok(());
    }
    let available = UserConsentVerifier::CheckAvailabilityAsync()
        .and_then(|op| op.join())
        .map_err(|e| e.to_string())?;
    if available != UserConsentVerifierAvailability::Available {
        return Err("Set up Windows Hello (a PIN is enough) in Windows Settings to view saved passwords.".into());
    }
    let interop = factory::<UserConsentVerifier, IUserConsentVerifierInterop>().map_err(|e| e.to_string())?;
    let op: IAsyncOperation<UserConsentVerificationResult> = unsafe {
        interop
            .RequestVerificationForWindowAsync(HWND(hwnd as *mut _), &HSTRING::from(message))
            .map_err(|e| e.to_string())?
    };
    match op.join().map_err(|e| e.to_string())? {
        UserConsentVerificationResult::Verified => {
            *LAST_OK.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
            Ok(())
        }
        _ => Err("Windows didn't confirm it's you.".into()),
    }
}
