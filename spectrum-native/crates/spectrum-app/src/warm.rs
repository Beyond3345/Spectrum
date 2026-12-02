//! Start-up work taken off the first frame's path: one-time system set-up started on a spare thread
//! while the main thread builds the platform and the window, so the window finds it done.
#![allow(unsafe_code)]

use std::sync::Arc;

/// Connects to the window server and lists the GPUs on a spare thread. Both are made once per
/// process: the connection (about 35 ms) is what GPUI's platform start-up spends most of its time
/// waiting for, and the GPU list (about 5 ms) is what its renderer starts with. A second thread
/// loads the two system frameworks `AppKit` opens on the main thread during start-up (`LinkServices`
/// for `NSApplication`, and `WritingToolsUI`, about 400 libraries, for `NSTextInputContext`), so the
/// main thread finds them loaded (about 5 ms off the first frame). Call first thing in `main`.
pub fn display_and_gpu() {
    #[cfg(target_os = "macos")]
    spawn("spectrum-warm-display", || {
        use objc2::{rc::Retained, runtime::AnyObject};

        #[link(name = "CoreGraphics", kind = "framework")]
        unsafe extern "C" {
            fn CGMainDisplayID() -> u32;
        }
        #[link(name = "Metal", kind = "framework")]
        unsafe extern "C" {
            fn MTLCopyAllDevices() -> *mut AnyObject;
        }
        // SAFETY: Quartz Display Services and MTLCopyAllDevices are thread-safe. CGMainDisplayID
        // takes nothing and returns an ID; MTLCopyAllDevices returns a +1 NSArray (or nil),
        // which Retained takes over and releases.
        unsafe {
            CGMainDisplayID();
            drop(Retained::from_raw(MTLCopyAllDevices()));
        }
    });
    #[cfg(target_os = "macos")]
    spawn("spectrum-warm-frameworks", || {
        unsafe extern "C" {
            fn dlopen(path: *const std::ffi::c_char, mode: i32) -> *mut std::ffi::c_void;
        }
        const RTLD_LAZY: i32 = 1;
        for path in [
            c"/System/Library/PrivateFrameworks/LinkServices.framework/LinkServices",
            c"/System/Library/PrivateFrameworks/WritingToolsUI.framework/WritingToolsUI",
        ] {
            // SAFETY: dlopen is thread-safe and takes a NUL-terminated path; the handle stays open
            // for the process's life (AppKit opens the same frameworks itself)
            unsafe { dlopen(path.as_ptr(), RTLD_LAZY) };
        }
    });
}

/// Loads the font families Projects Home draws in on a spare thread (`TextSystem::prewarm_fonts`,
/// which GPUI makes for this), while the main thread builds the window.
pub fn fonts(text_system: Arc<gpui_kit::TextSystem>, locale: spectrum_i18n::Locale) {
    spawn("spectrum-warm-fonts", move || {
        text_system.prewarm_fonts(&spectrum_theme::first_frame_fonts(locale));
    });
}

/// Tells `AppKit` not to look for windows to restore when it finishes launching (several ms of file
/// reads and checks). Spectrum puts its window back itself (`window_state`) and GPUI's windows have
/// no restorable state. The setting lives in this run's registration domain only; nothing is saved.
pub fn skip_window_restoration() {
    #[cfg(target_os = "macos")]
    {
        use objc2::{class, msg_send, rc::Retained, runtime::AnyObject};
        use objc2_foundation::NSString;

        let key = NSString::from_str("ApplePersistenceIgnoreState");
        // SAFETY: Foundation class methods with their documented argument types: an NSNumber
        // from a BOOL, a one-entry NSDictionary, and -[NSUserDefaults registerDefaults:].
        unsafe {
            let yes: Retained<AnyObject> = msg_send![class!(NSNumber), numberWithBool: true];
            let defaults: Retained<AnyObject> =
                msg_send![class!(NSDictionary), dictionaryWithObject: &*yes, forKey: &*key];
            let user: Retained<AnyObject> = msg_send![class!(NSUserDefaults), standardUserDefaults];
            let () = msg_send![&user, registerDefaults: &*defaults];
        }
    }
}

fn spawn(name: &str, work: impl FnOnce() + Send + 'static) {
    if let Err(err) = std::thread::Builder::new().name(name.into()).spawn(work) {
        tracing::debug!(%err, name, "start-up warm-up thread didn't start");
    }
}
