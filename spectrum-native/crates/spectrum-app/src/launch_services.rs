//! `NSWorkspace` and `UTType` (macOS 12+): which app opens a content type, and changing it (2.8's
//! `LaunchServices`). macOS gives an extension the type an app declares (`MacTeX`'s `org.tug.tex`,
//! `net.daringfireball.markdown`), or with none declared, a dynamic type. Safe API only.
#![allow(unsafe_code)]

use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{class, msg_send};
use objc2_foundation::NSString;
use spectrum_core::{notice_fill, notice_text};
use spectrum_ui::i18n::settings::Key as S;

// UTType, for LaunchServices (AppKit loads it too, but nothing promises that)
#[link(name = "UniformTypeIdentifiers", kind = "framework")]
unsafe extern "C" {}

pub struct LaunchServices {
    workspace: Retained<AnyObject>,
    ut_type: &'static AnyClass,
    /// This app's bundle URL.
    app: Retained<AnyObject>,
    bundle_id: Option<String>,
}

/// An app URL and a content type to make it the default for, by extension.
pub type Default<'a> = (&'a str, Retained<AnyObject>, Retained<AnyObject>);

impl LaunchServices {
    pub fn new() -> Result<Self, String> {
        let ut_type = AnyClass::get(c"UTType").ok_or("macOS has no UTType here.")?;
        // SAFETY: class methods and getters of NSWorkspace and NSBundle, which AppKit always loads
        unsafe {
            let bundle: Retained<AnyObject> = msg_send![class!(NSBundle), mainBundle];
            let bundle_id: Option<Retained<NSString>> = msg_send![&bundle, bundleIdentifier];
            Ok(Self {
                workspace: msg_send![class!(NSWorkspace), sharedWorkspace],
                ut_type,
                app: msg_send![&bundle, bundleURL],
                bundle_id: bundle_id.map(|id| id.to_string()),
            })
        }
    }

    pub fn app(&self) -> Retained<AnyObject> {
        self.app.clone()
    }

    pub fn content_type(&self, ext: &str) -> Result<Retained<AnyObject>, String> {
        // SAFETY: +[UTType typeWithFilenameExtension:] takes an NSString and returns a UTType or nil
        let content_type: Option<Retained<AnyObject>> = unsafe {
            msg_send![self.ut_type, typeWithFilenameExtension: &*NSString::from_str(ext)]
        };
        content_type.ok_or_else(|| notice_fill(S::NoTypeForExt, &[("ext", &ext)]))
    }

    /// The URL of the app that opens `content_type` now, if any.
    pub fn default_app(&self, content_type: &AnyObject) -> Option<Retained<AnyObject>> {
        // SAFETY: a UTType in, an NSURL or nil out
        unsafe { msg_send![&self.workspace, URLForApplicationToOpenContentType: content_type] }
    }

    pub fn spectrum_opens(&self, content_type: &AnyObject) -> bool {
        self.default_app(content_type)
            .is_some_and(|app| self.is_spectrum(&app))
    }

    /// Whether the app at `url` is Spectrum, this copy or another (by its bundle identifier).
    pub fn is_spectrum(&self, url: &AnyObject) -> bool {
        // SAFETY: +[NSBundle bundleWithURL:] takes an NSURL and returns a bundle or nil
        let id: Option<Retained<NSString>> = unsafe {
            let bundle: Option<Retained<AnyObject>> =
                msg_send![class!(NSBundle), bundleWithURL: url];
            bundle.and_then(|bundle| msg_send![&bundle, bundleIdentifier])
        };
        id.is_some_and(|id| Some(id.to_string()) == self.bundle_id)
    }

    pub fn path(url: &AnyObject) -> Option<String> {
        // SAFETY: -[NSURL path] returns an NSString or nil
        let path: Option<Retained<NSString>> = unsafe { msg_send![url, path] };
        path.map(|path| path.to_string())
    }

    pub fn file_url(path: &Path) -> Retained<AnyObject> {
        let path = NSString::from_str(&path.to_string_lossy());
        // SAFETY: +[NSURL fileURLWithPath:] takes an NSString and returns an NSURL
        unsafe { msg_send![class!(NSURL), fileURLWithPath: &*path] }
    }

    /// Makes each app the default for its content type, waiting for macOS to confirm each. What
    /// failed, by extension.
    #[allow(clippy::semicolon_if_nothing_returned)] // the unit the method returns, typed for msg_send
    pub fn set_defaults(&self, defaults: &[Default<'_>]) -> Vec<String> {
        let (tx, rx) = mpsc::channel();
        for (ext, app, content_type) in defaults {
            let ext = (*ext).to_owned();
            let tx = tx.clone();
            // called once, on a queue of macOS's choosing, with nil or an NSError
            let done = RcBlock::new(move |error: *mut AnyObject| {
                // SAFETY: error is nil or an NSError, whose localizedDescription is an NSString
                let failed = unsafe { error.as_ref() }.map(|error| {
                    let text: Retained<NSString> =
                        unsafe { msg_send![error, localizedDescription] };
                    format!(".{ext}: {text}")
                });
                let _ = tx.send(failed);
            });
            // SAFETY: an app URL, a UTType and a block taking an NSError, as the method expects
            let () = unsafe {
                msg_send![&self.workspace, setDefaultApplicationAtURL: &**app, toOpenContentType: &**content_type, completionHandler: &*done]
            };
        }
        defaults
            .iter()
            .filter_map(|_| match rx.recv_timeout(Duration::from_secs(10)) {
                Ok(failed) => failed,
                Err(_) => Some(notice_text(S::MacNoAnswer).into()),
            })
            .collect()
    }
}
