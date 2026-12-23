//! A single native Windows card. Installation runs on a worker while the card polls progress.

mod card;

use crate::cli::Mode;
use crate::payload;
use crate::win_os::{self, Action, Error, Setup, wide};
use spectrum_i18n::{Locale, Message as _, UiLanguage, setup::Key};
use std::cell::RefCell;
use std::ffi::OsStr;
use std::io;
use std::path::Path;
use std::process::ExitCode;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, OnceLock};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{HDC, InvalidateRect, UpdateWindow};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_SYSTEM_AWARE, GetDpiForSystem, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    BN_CLICKED, CREATESTRUCTW, CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW,
    DestroyWindow, DispatchMessageW, GWLP_USERDATA, GetMessageW, GetSystemMetrics,
    GetWindowLongPtrW, HTCAPTION, HTCLIENT, IDC_ARROW, IsDialogMessageW, KillTimer, LoadCursorW,
    MB_ICONERROR, MB_OK, MSG, MessageBoxW, PostQuitMessage, RegisterClassW, SM_CXSCREEN,
    SM_CYSCREEN, SW_SHOW, SendMessageW, SetTimer, SetWindowLongPtrW, SetWindowTextW, ShowWindow,
    TranslateMessage, WM_CLOSE, WM_COMMAND, WM_CTLCOLORBTN, WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC,
    WM_DESTROY, WM_DRAWITEM, WM_ERASEBKGND, WM_NCCREATE, WM_NCHITTEST, WM_PAINT, WM_TIMER,
    WNDCLASSW, WS_CLIPCHILDREN, WS_EX_APPWINDOW, WS_POPUP, WS_SYSMENU,
};
use windows::core::{PCWSTR, w};

const PRIMARY: u16 = 100;
const BROWSE: u16 = 101;
const REPAIR: u16 = 102;
const UNINSTALL: u16 = 103;
const CLOSE: u16 = 104;
const BACK: u16 = 105;
const TIMER: usize = 1;
const BM_GETCHECK: u32 = 0x00f0;

struct State {
    setup: Option<Setup>,
    initial_action: Action,
    card: card::Card,
    operation: Option<Receiver<(Setup, Result<(), Error>)>>,
    progress: Arc<AtomicU32>,
    last_progress: u32,
    completed: bool,
    failed: bool,
}

pub(super) fn run(setup: Setup) -> Result<ExitCode, Error> {
    // SAFETY: this thread owns the window. The callback's state pointer stays live until
    // after window destruction and the last dispatch. RefCell blocks reentrant mutation.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_SYSTEM_AWARE);
        let dpi = GetDpiForSystem();
        let instance: HINSTANCE = GetModuleHandleW(None).map_err(io::Error::from)?.into();
        let class = w!("SpectrumSetupCard");
        let card = card::Card::new(instance, dpi)?;
        let window_class = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            hInstance: instance,
            hIcon: card.icon,
            hCursor: LoadCursorW(None, IDC_ARROW).map_err(io::Error::from)?,
            lpfnWndProc: Some(window_proc),
            lpszClassName: class,
            ..WNDCLASSW::default()
        };
        if RegisterClassW(&raw const window_class) == 0 {
            return Err(io::Error::last_os_error().into());
        }
        let state = RefCell::new(State {
            initial_action: setup.action,
            setup: Some(setup),
            card,
            operation: None,
            progress: Arc::new(AtomicU32::new(0)),
            last_progress: 0,
            completed: false,
            failed: false,
        });
        let (width, height) = state.borrow().card.size();
        let title = wide(OsStr::new(tr(Key::WindowTitle)));
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            class,
            PCWSTR(title.as_ptr()),
            WS_POPUP | WS_SYSMENU | WS_CLIPCHILDREN,
            (GetSystemMetrics(SM_CXSCREEN) - width) / 2,
            (GetSystemMetrics(SM_CYSCREEN) - height) / 2,
            width,
            height,
            None,
            None,
            Some(instance),
            Some((&raw const state).cast()),
        )
        .map_err(io::Error::from)?;
        let controls = {
            let mut state = state.borrow_mut();
            let State { setup, card, .. } = &mut *state;
            setup
                .as_ref()
                .ok_or_else(|| io::Error::other("Missing setup state"))
                .and_then(|setup| card.attach(hwnd, setup))
        };
        if let Err(error) = controls {
            let _ = DestroyWindow(hwnd);
            return Err(error.into());
        }
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = UpdateWindow(hwnd);
        let _ = SetFocus(Some(state.borrow().card.primary));
        let mut message = MSG::default();
        loop {
            match GetMessageW(&raw mut message, None, 0, 0).0 {
                -1 => {
                    let error = io::Error::last_os_error();
                    let _ = DestroyWindow(hwnd);
                    return Err(error.into());
                }
                0 => break,
                _ if !IsDialogMessageW(hwnd, &raw const message).as_bool() => {
                    let _ = TranslateMessage(&raw const message);
                    DispatchMessageW(&raw const message);
                }
                _ => {}
            }
        }
        Ok(if state.into_inner().failed {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        })
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: WM_NCCREATE provides CREATESTRUCTW and its lpCreateParams was supplied by run.
    unsafe {
        if message == WM_NCCREATE {
            let create = &*(lparam.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(window, GWLP_USERDATA, create.lpCreateParams as isize);
        }
        if message == WM_DESTROY {
            PostQuitMessage(0);
            return LRESULT(0);
        }
        let pointer = GetWindowLongPtrW(window, GWLP_USERDATA);
        if let Some(state) = (pointer as *const RefCell<State>).as_ref()
            && let Ok(mut state) = state.try_borrow_mut()
            && let Some(result) = state.message(window, message, wparam, lparam)
        {
            return result;
        }
        DefWindowProcW(window, message, wparam, lparam)
    }
}

impl State {
    fn message(
        &mut self,
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> Option<LRESULT> {
        // SAFETY: dispatch runs on the owning thread with live HWND and message parameters.
        unsafe {
            match message {
                WM_COMMAND if (wparam.0 >> 16) & 0xffff == BN_CLICKED as usize => {
                    self.command(window, u16::try_from(wparam.0 & 0xffff).ok()?);
                }
                WM_TIMER if wparam.0 == TIMER => self.tick(window),
                WM_CLOSE if self.operation.is_some() => {}
                WM_ERASEBKGND => return Some(LRESULT(1)),
                WM_PAINT => self.card.paint(window, self.last_progress),
                WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
                    return Some(
                        self.card
                            .control_colour(HDC(wparam.0 as *mut _), HWND(lparam.0 as *mut _)),
                    );
                }
                WM_DRAWITEM if wparam.0 == usize::from(PRIMARY) => {
                    self.card.paint_primary(lparam);
                    return Some(LRESULT(1));
                }
                WM_NCHITTEST => {
                    let hit = DefWindowProcW(window, message, wparam, lparam);
                    if u32::try_from(hit.0) == Ok(HTCLIENT) {
                        return Some(LRESULT(isize::try_from(HTCAPTION).unwrap_or(2)));
                    }
                    return Some(hit);
                }
                _ => return None,
            }
        }
        Some(LRESULT(0))
    }

    fn command(&mut self, window: HWND, id: u16) {
        if self.operation.is_some() {
            return;
        }
        if id == CLOSE || (id == PRIMARY && self.completed) {
            // SAFETY: the current window owns this callback.
            let _ = unsafe { DestroyWindow(window) };
            return;
        }
        let Some(setup) = self.setup.as_mut() else {
            return;
        };
        match id {
            BROWSE => match win_os::browse_folder(&setup.directory, window) {
                Ok(Some(path)) => {
                    setup.directory = path;
                    set_text(self.card.path, setup.directory.as_os_str());
                }
                Ok(None) => {}
                Err(error) => show_error(&error),
            },
            REPAIR | UNINSTALL | BACK => {
                setup.action = match id {
                    REPAIR => Action::Repair,
                    UNINSTALL => Action::Uninstall,
                    _ => self.initial_action,
                };
                self.card.refresh(setup, self.initial_action);
            }
            PRIMARY => self.start(window),
            _ => {}
        }
    }

    fn start(&mut self, window: HWND) {
        let Some(mut setup) = self.setup.take() else {
            return;
        };
        let action = setup.action;
        if action == Action::Uninstall {
            setup.options.remove_data = checked(self.card.remove_data);
        } else {
            setup.integration.desktop = checked(self.card.desktop);
            setup.integration.start_menu = checked(self.card.start_menu);
            setup.integration.associations = checked(self.card.associations);
        }
        let (tx, rx) = mpsc::channel();
        self.progress.store(0, Ordering::Relaxed);
        let progress = Arc::clone(&self.progress);
        let worker = std::thread::Builder::new()
            .name("spectrum-setup".into())
            .spawn(move || {
                let result = setup.execute(|done, total| {
                    let percent = done.saturating_mul(90) / total.max(1);
                    progress.store(u32::try_from(percent).unwrap_or(90), Ordering::Relaxed);
                });
                let _ = tx.send((setup, result));
            });
        match worker {
            Ok(_) => {
                self.operation = Some(rx);
                self.card.set_enabled(false);
                set_text(
                    self.card.status,
                    OsStr::new(tr(match action {
                        Action::Install => Key::Installing,
                        Action::Update => Key::Updating,
                        Action::Repair => Key::Repairing,
                        Action::Uninstall => Key::Uninstalling,
                    })),
                );
                // SAFETY: the timer is associated with the current window.
                unsafe { SetTimer(Some(window), TIMER, 75, None) };
            }
            Err(error) => {
                win_os::log_error(&error);
                set_text(self.card.status, OsStr::new(tr(Key::CouldNotStart)));
                show_error(&error);
                self.failed = true;
            }
        }
    }

    fn tick(&mut self, window: HWND) {
        let Some(operation) = &self.operation else {
            return;
        };
        let percent = self.progress.load(Ordering::Relaxed);
        if self.last_progress != percent {
            self.last_progress = percent;
            let bar = self.card.progress_rect();
            // SAFETY: this HWND belongs to the current window and `bar` stays alive for the call.
            let _ = unsafe { InvalidateRect(Some(window), Some(&raw const bar), false) };
        }
        let result = match operation.try_recv() {
            Ok((setup, result)) => {
                let uninstall = setup.action == Action::Uninstall;
                self.setup = Some(setup);
                result.map(|()| uninstall)
            }
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err(Error::Stopped),
        };
        self.operation = None;
        // SAFETY: the timer and window are owned by this thread.
        let _ = unsafe { KillTimer(Some(window), TIMER) };
        match result {
            Ok(true) => {
                let _ = unsafe { DestroyWindow(window) };
            }
            Ok(false) => {
                self.last_progress = 100;
                self.completed = true;
                self.failed = false;
                set_text(self.card.primary, OsStr::new(tr(Key::Close)));
                set_text(self.card.status, OsStr::new(tr(Key::Ready)));
                // SAFETY: the child controls have not been destroyed.
                unsafe {
                    let _ = EnableWindow(self.card.primary, true);
                    let _ = EnableWindow(self.card.close, true);
                    let _ = InvalidateRect(Some(window), None, false);
                }
            }
            Err(error) => {
                win_os::log_error(&error);
                set_text(self.card.status, OsStr::new(tr(Key::CouldNotFinish)));
                self.card.set_enabled(true);
                if let Some(setup) = &self.setup {
                    self.card.refresh(setup, self.initial_action);
                }
                show_error(&error);
                self.failed = true;
            }
        }
    }
}

fn checked(window: HWND) -> bool {
    // SAFETY: window is a checkbox owned by the current card.
    unsafe { SendMessageW(window, BM_GETCHECK, None, None).0 == 1 }
}

fn set_text(window: HWND, text: &OsStr) {
    let text = wide(text);
    // SAFETY: UTF-16 storage stays live across the call.
    let _ = unsafe { SetWindowTextW(window, PCWSTR(text.as_ptr())) };
}

/// The installer's language: Auto from the system's, as Spectrum's own setting starts.
fn locale() -> Locale {
    static LOCALE: OnceLock<Locale> = OnceLock::new();
    *LOCALE.get_or_init(|| UiLanguage::Auto.resolve(spectrum_i18n::system_languages))
}

fn tr(key: Key) -> &'static str {
    key.text(locale())
}

/// An error in the installer's language; the log keeps the English `Display`.
pub(super) fn error_text(error: &(dyn std::error::Error + 'static)) -> String {
    let locale = locale();
    let path = |key: Key, path: &Path| key.fill(locale, &[("path", &path.display())]);
    if let Some(error) = error.downcast_ref::<Error>() {
        return match error {
            Error::Io(error) => error_text(error),
            Error::Payload(error) => error_text(error),
            Error::Occupied(dir) => path(Key::Occupied, dir),
            Error::WrongDirectory(dir) => path(Key::WrongDirectory, dir),
            Error::Missing(dir) => path(Key::Missing, dir),
            Error::ProtectedData(dir) => path(Key::ProtectedData, dir),
            Error::Reserved(name) => Key::Reserved.fill(locale, &[("name", name)]),
            Error::Incomplete => tr(Key::Incomplete).to_owned(),
            Error::Busy => tr(Key::Busy).to_owned(),
            Error::Stopped => tr(Key::StoppedUnexpectedly).to_owned(),
        };
    }
    if let Some(error) = error.downcast_ref::<payload::Error>() {
        return match error {
            payload::Error::Io(error) => error_text(error),
            payload::Error::Entry(entry) => Key::PayloadUnsafe.fill(locale, &[("entry", entry)]),
            payload::Error::Header => tr(Key::PayloadHeader).to_owned(),
            payload::Error::Version => tr(Key::PayloadFormat).to_owned(),
            payload::Error::Bounds => tr(Key::PayloadBounds).to_owned(),
            payload::Error::Checksum => tr(Key::PayloadChecksum).to_owned(),
        };
    }
    // The OS's own io errors arrive in Windows' language; Setup's one timeout is its own.
    if let Some(error) = error.downcast_ref::<io::Error>()
        && error.kind() == io::ErrorKind::TimedOut
        && error.get_ref().is_some()
    {
        return tr(Key::StillOpen).to_owned();
    }
    error.to_string()
}

pub(super) fn show_error(error: &(dyn std::error::Error + 'static)) {
    let message = wide(OsStr::new(&error_text(error)));
    let title = wide(OsStr::new(tr(Key::WindowTitle)));
    // SAFETY: both message strings have a terminal NUL and outlive MessageBoxW.
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(message.as_ptr()),
            PCWSTR(title.as_ptr()),
            MB_OK | MB_ICONERROR,
        )
    };
}

fn alternate_modes(setup: &Setup) -> bool {
    setup.options.mode == Mode::Auto
        && (setup.current_version.is_some() || setup.directory.join("spectrum.exe").is_file())
}
