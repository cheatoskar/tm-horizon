//! Notices that the browser process behind an embedded view is gone.
//!
//! Seen 2026-12-23: RivaTuner's overlay (RTSSHooks64.dll, comes with MSI Afterburner) crashed the browser process of the
//! exchange pages a few seconds after the start. The view stayed there dead: the Maps page loaded forever and every upload
//! ended in "did not load" until TM Horizon was restarted. The views now make themselves anew.

use tauri::{Runtime, Webview};

/// Calls `gone` (on the UI thread, so it must not touch the view) when the view's browser or page process ended.
#[cfg(windows)]
pub fn watch<R: Runtime>(w: &Webview<R>, gone: impl Fn() + Send + 'static) {
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use webview2_com::ProcessFailedEventHandler;
    let _ = w.with_webview(move |pw| unsafe {
        let Ok(wv) = pw.controller().CoreWebView2() else { return };
        let h = ProcessFailedEventHandler::create(Box::new(move |_, args| {
            let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
            if let Some(a) = args {
                let _ = a.ProcessFailedKind(&mut kind);
                // The GPU and helper processes come back by themselves.
                if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED || kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED {
                    gone();
                }
            }
            Ok(())
        }));
        let mut token = Default::default();
        let _ = wv.add_ProcessFailed(&h, &mut token);
    });
}

#[cfg(not(windows))]
pub fn watch<R: Runtime>(_w: &Webview<R>, _gone: impl Fn() + Send + 'static) {}

/// What to say about it; names RivaTuner when it runs.
pub fn reason() -> String {
    reason_for(&crate::platform::running_process_names())
}

fn reason_for(running: &[String]) -> String {
    let rtss = running.iter().any(|p| p.eq_ignore_ascii_case("rtss.exe"));
    format!("The embedded browser crashed{}", if rtss { " (RivaTuner can cause this)" } else { "" })
}

/// Stops a crash loop: true for the first three times within a minute.
pub fn try_again(last: &mut Vec<u64>, now: u64) -> bool {
    last.retain(|t| t + 60_000 > now);
    last.push(now);
    last.len() <= 3
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_new_views_a_minute() {
        let mut l = vec![];
        assert!(try_again(&mut l, 1_000) && try_again(&mut l, 2_000) && try_again(&mut l, 3_000));
        assert!(!try_again(&mut l, 4_000));
        assert!(try_again(&mut l, 70_000), "a minute later again");
    }

    #[test]
    fn rivatuner_is_named_only_when_it_runs() {
        assert_eq!(reason_for(&["explorer.exe".into()]), "The embedded browser crashed");
        assert!(reason_for(&["RTSS.exe".into()]).contains("RivaTuner"));
    }
}
