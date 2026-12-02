use super::{
    BACK, BROWSE, CLOSE, PRIMARY, REPAIR, UNINSTALL, alternate_modes, locale, set_text, tr,
};
use crate::win_os::{Action, Setup, wide};
use spectrum_i18n::{Message as _, setup::Key};
use std::ffi::OsStr;
use std::io;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMSBT_MAINWINDOW, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    ANTIALIASED_QUALITY, BeginPaint, CLIP_DEFAULT_PRECIS, CreateFontW, CreatePen,
    CreateRoundRectRgn, CreateSolidBrush, DEFAULT_CHARSET, DT_CENTER, DT_SINGLELINE, DT_VCENTER,
    DeleteObject, DrawTextW, EndPaint, FW_NORMAL, FW_SEMIBOLD, FillRect, GetStockObject, HBRUSH,
    HDC, HFONT, NULL_PEN, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, RoundRect, SelectObject,
    SetBkColor, SetBkMode, SetTextColor, SetWindowRgn, TRANSPARENT,
};
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_DISABLED, ODS_FOCUS, SetWindowTheme};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    BS_AUTOCHECKBOX, BS_OWNERDRAW, CreateWindowExW, DI_NORMAL, DrawIconEx, ES_AUTOHSCROLL,
    ES_READONLY, GetWindowTextW, HICON, HMENU, IMAGE_ICON, LR_DEFAULTCOLOR, LR_SHARED, LoadImageW,
    SW_HIDE, SW_SHOW, SendMessageW, ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WM_SETFONT,
    WS_CHILD, WS_TABSTOP, WS_VISIBLE,
};
use windows::core::{PCWSTR, w};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

const WIDTH: i32 = 536;
const HEIGHT: i32 = 296;
const BM_SETCHECK: u32 = 0x00f1;
const SS_CENTER: u32 = 0x0001;
const SS_CENTERIMAGE: u32 = 0x0200;
const SS_ENDELLIPSIS: u32 = 0x4000;

struct Palette {
    panel: COLORREF,
    subtle: COLORREF,
    border: COLORREF,
    text: COLORREF,
    secondary: COLORREF,
    track: COLORREF,
    primary: COLORREF,
    primary_text: COLORREF,
}

const fn colour(rgb: u32) -> COLORREF {
    COLORREF(((rgb >> 16) & 0xff) | (rgb & 0xff00) | ((rgb & 0xff) << 16))
}

const PRISM: [COLORREF; 6] = [
    colour(0xf0_5747),
    colour(0xf1_a33c),
    colour(0xf8_d84a),
    colour(0x6c_db6c),
    colour(0x3b_82f7),
    colour(0xb2_60eb),
];

const LIGHT: Palette = Palette {
    panel: colour(0xff_ffff),
    subtle: colour(0xf4_f4f6),
    border: colour(0xe4_e4e7),
    text: colour(0x16_161a),
    secondary: colour(0x54_545c),
    track: colour(0xe6_e7eb),
    primary: colour(0x3b_6ea5),
    primary_text: colour(0xff_ffff),
};
const DARK: Palette = Palette {
    panel: colour(0x1d_1d21),
    subtle: colour(0x26_262c),
    border: colour(0x33_333b),
    text: colour(0xf5_f5f7),
    secondary: colour(0xa1_a1aa),
    track: colour(0x39_3a43),
    primary: colour(0x4c_7fb5),
    primary_text: colour(0xff_ffff),
};

pub(super) struct Card {
    instance: HINSTANCE,
    dpi: i32,
    dark: bool,
    palette: &'static Palette,
    background: HBRUSH,
    subtle: HBRUSH,
    font: HFONT,
    title_font: HFONT,
    pub icon: HICON,
    pub primary: HWND,
    pub status: HWND,
    pub path: HWND,
    pub desktop: HWND,
    pub start_menu: HWND,
    pub associations: HWND,
    pub remove_data: HWND,
    pub close: HWND,
    browse: HWND,
    repair: HWND,
    uninstall: HWND,
    back: HWND,
    subtitle: HWND,
    version_badge: HWND,
    folder_label: HWND,
}

impl Card {
    pub unsafe fn new(instance: HINSTANCE, dpi: u32) -> io::Result<Self> {
        let dark = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
            .and_then(|key| key.get_value::<u32, _>("AppsUseLightTheme"))
            .is_ok_and(|theme| theme == 0);
        let palette = if dark { &DARK } else { &LIGHT };
        let dpi = i32::try_from(dpi).unwrap_or(96).max(96);
        let icon_px = 44 * dpi / 96;
        // SAFETY: resource 1 is present in setup.rc and belongs to this module; LR_SHARED reuses
        // the module resource at the exact HiDPI pixel size without needing manual DestroyIcon.
        let icon_handle = unsafe {
            LoadImageW(
                Some(instance),
                PCWSTR(std::ptr::without_provenance(1)),
                IMAGE_ICON,
                icon_px,
                icon_px,
                LR_DEFAULTCOLOR | LR_SHARED,
            )?
        };
        let icon = HICON(icon_handle.0);
        let face = wide(OsStr::new(tr(Key::Font)));
        // SAFETY: brush colours and font arguments are initialized values.
        unsafe {
            Ok(Self {
                instance,
                dpi,
                dark,
                palette,
                icon,
                background: CreateSolidBrush(palette.panel),
                subtle: CreateSolidBrush(palette.subtle),
                font: font(14 * dpi / 96, FW_NORMAL.0, &face),
                title_font: font(23 * dpi / 96, FW_SEMIBOLD.0, &face),
                primary: HWND::default(),
                status: HWND::default(),
                path: HWND::default(),
                desktop: HWND::default(),
                start_menu: HWND::default(),
                associations: HWND::default(),
                remove_data: HWND::default(),
                close: HWND::default(),
                browse: HWND::default(),
                repair: HWND::default(),
                uninstall: HWND::default(),
                back: HWND::default(),
                subtitle: HWND::default(),
                version_badge: HWND::default(),
                folder_label: HWND::default(),
            })
        }
    }

    fn scale(&self, px: i32) -> i32 {
        px * self.dpi / 96
    }

    pub fn size(&self) -> (i32, i32) {
        (self.scale(WIDTH), self.scale(HEIGHT))
    }

    pub fn progress_rect(&self) -> RECT {
        self.rect(22, 206, WIDTH - 22, 213)
    }

    pub unsafe fn attach(&mut self, window: HWND, setup: &Setup) -> io::Result<()> {
        let title = self.control(window, w!("STATIC"), "Spectrum", 0, 0, [78, 19, 112, 32])?;
        // SAFETY: both font and control outlive this call and subsequent rendering.
        unsafe {
            SendMessageW(
                title,
                WM_SETFONT,
                Some(WPARAM(self.title_font.0 as usize)),
                Some(LPARAM(1)),
            );
            attribute(window, DWMWA_USE_IMMERSIVE_DARK_MODE, i32::from(self.dark));
            if !attribute(window, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.0) {
                let (width, height) = self.size();
                let corner = self.scale(24);
                let clip = CreateRoundRectRgn(0, 0, width + 1, height + 1, corner, corner);
                if SetWindowRgn(window, Some(clip), true) == 0 {
                    let _ = DeleteObject(clip.into());
                }
            }
            attribute(window, DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_MAINWINDOW.0);
        }
        self.version_badge = self.control(
            window,
            w!("STATIC"),
            &format!("v{}", setup.version),
            0,
            SS_CENTER | SS_CENTERIMAGE,
            [196, 25, 62, 20],
        )?;
        self.subtitle = self.control(
            window,
            w!("STATIC"),
            "",
            0,
            SS_ENDELLIPSIS,
            [78, 52, 404, 24],
        )?;
        self.close = self.button(window, "×", CLOSE, [488, 18, 28, 28])?;
        self.folder_label = self.control(
            window,
            w!("STATIC"),
            tr(Key::InstallFolder),
            0,
            0,
            [34, 98, 370, 20],
        )?;
        self.path = self.control(
            window,
            w!("EDIT"),
            "",
            0,
            WS_TABSTOP.0 | ES_AUTOHSCROLL as u32 | ES_READONLY as u32,
            [34, 122, 370, 25],
        )?;
        set_text(self.path, setup.directory.as_os_str());
        self.browse = self.button(window, tr(Key::Browse), BROWSE, [411, 118, 91, 30])?;
        self.desktop = self.checkbox(
            window,
            tr(Key::DesktopShortcut),
            setup.integration.desktop,
            [34, 158, 146, 28],
        )?;
        self.start_menu = self.checkbox(
            window,
            tr(Key::StartMenu),
            setup.integration.start_menu,
            [181, 158, 116, 28],
        )?;
        self.associations = self.checkbox(
            window,
            tr(Key::Associations),
            setup.integration.associations,
            [295, 158, 207, 28],
        )?;
        self.remove_data = self.checkbox(
            window,
            tr(Key::RemoveData),
            setup.options.remove_data,
            [34, 158, 468, 28],
        )?;
        self.status = self.control(
            window,
            w!("STATIC"),
            "",
            0,
            SS_ENDELLIPSIS,
            [22, 221, 485, 20],
        )?;
        self.repair = self.button(window, tr(Key::Repair), REPAIR, [22, 249, 74, 28])?;
        self.uninstall = self.button(window, tr(Key::Uninstall), UNINSTALL, [100, 249, 92, 28])?;
        self.primary = self.control(
            window,
            w!("BUTTON"),
            "",
            PRIMARY,
            WS_TABSTOP.0 | BS_OWNERDRAW as u32,
            [348, 245, 166, 36],
        )?;
        self.back = self.button(window, tr(Key::Back), BACK, [196, 249, 74, 28])?;
        self.refresh(setup, setup.action);
        Ok(())
    }

    pub fn refresh(&self, setup: &Setup, initial: Action) {
        let uninstall = setup.action == Action::Uninstall;
        let locale = locale();
        let version = [("version", &setup.version as &dyn std::fmt::Display)];
        let primary = match setup.action {
            Action::Install => tr(Key::Install).to_owned(),
            Action::Update => Key::UpdateTo.fill(locale, &version),
            Action::Repair => tr(Key::Repair).to_owned(),
            Action::Uninstall => tr(Key::Uninstall).to_owned(),
        };
        set_text(self.primary, OsStr::new(&primary));
        let subtitle = match (setup.action, setup.current_version.as_deref()) {
            (Action::Update, Some(old)) => {
                Key::SubtitleUpdateFrom.fill(locale, &[("old", &old), ("new", &setup.version)])
            }
            (Action::Update, None) => Key::SubtitleUpdate.fill(locale, &version),
            (Action::Repair, _) => tr(Key::SubtitleRepair).to_owned(),
            (Action::Uninstall, _) => tr(Key::SubtitleUninstall).to_owned(),
            (Action::Install, _) => Key::SubtitleInstall.fill(locale, &version),
        };
        set_text(self.subtitle, OsStr::new(&subtitle));
        let alternatives = alternate_modes(setup);
        for (control, show) in [
            (self.desktop, !uninstall),
            (self.start_menu, !uninstall),
            (self.associations, !uninstall),
            (self.remove_data, uninstall),
            (self.repair, alternatives && setup.action != Action::Repair),
            (self.uninstall, alternatives && !uninstall),
            (self.back, setup.action != initial),
        ] {
            // SAFETY: controls are children of the live dialog window.
            unsafe {
                let _ = ShowWindow(control, if show { SW_SHOW } else { SW_HIDE });
            }
        }
        // SAFETY: installation location is only editable during an initial installation.
        unsafe {
            let _ = EnableWindow(self.browse, setup.action == Action::Install);
        }
    }

    pub fn set_enabled(&self, enabled: bool) {
        for control in [
            self.primary,
            self.close,
            self.browse,
            self.desktop,
            self.start_menu,
            self.associations,
            self.remove_data,
            self.repair,
            self.uninstall,
            self.back,
        ] {
            // SAFETY: the controls belong to the current dialog and remain live.
            unsafe {
                let _ = EnableWindow(control, enabled);
            }
        }
    }

    fn button(&self, parent: HWND, label: &str, id: u16, area: [i32; 4]) -> io::Result<HWND> {
        self.control(parent, w!("BUTTON"), label, id, WS_TABSTOP.0, area)
    }

    fn checkbox(
        &self,
        parent: HWND,
        label: &str,
        checked: bool,
        area: [i32; 4],
    ) -> io::Result<HWND> {
        let hwnd = self.control(
            parent,
            w!("BUTTON"),
            label,
            0,
            WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32,
            area,
        )?;
        // SAFETY: hwnd is a checkbox created above.
        unsafe { SendMessageW(hwnd, BM_SETCHECK, Some(WPARAM(usize::from(checked))), None) };
        Ok(hwnd)
    }

    fn control(
        &self,
        parent: HWND,
        class: PCWSTR,
        label: &str,
        id: u16,
        style: u32,
        [x, y, width, height]: [i32; 4],
    ) -> io::Result<HWND> {
        let label = wide(OsStr::new(label));
        // SAFETY: parent and module handles are live, and the label is UTF-16 and NUL-terminated.
        unsafe {
            let child = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class,
                PCWSTR(label.as_ptr()),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style),
                self.scale(x),
                self.scale(y),
                self.scale(width),
                self.scale(height),
                Some(parent),
                Some(HMENU(usize::from(id) as *mut _)),
                Some(self.instance),
                None,
            )?;
            SendMessageW(
                child,
                WM_SETFONT,
                Some(WPARAM(self.font.0 as usize)),
                Some(LPARAM(1)),
            );
            if self.dark {
                let _ = SetWindowTheme(child, w!("DarkMode_Explorer"), PCWSTR::null());
            }
            Ok(child)
        }
    }

    pub fn paint(&self, window: HWND, progress: u32) {
        // SAFETY: this is a WM_PAINT for the card's live HWND.
        unsafe {
            let mut paint = PAINTSTRUCT::default();
            let dc = BeginPaint(window, &raw mut paint);
            let bounds = self.rect(0, 0, WIDTH, HEIGHT);
            FillRect(dc, &raw const bounds, self.background);
            self.rounded_bordered(
                dc,
                self.rect(20, 86, WIDTH - 20, 194),
                self.palette.subtle,
                self.palette.border,
                10,
            );
            self.rounded_bordered(
                dc,
                self.rect(192, 23, 262, 47),
                self.palette.subtle,
                self.palette.border,
                11,
            );
            for x in 0..WIDTH {
                let step = x * 5;
                let left = usize::try_from(step / WIDTH).unwrap_or(0);
                let fraction = u32::try_from(step % WIDTH).unwrap_or(0);
                let tint = blend(PRISM[left], PRISM[left + 1], fraction, WIDTH.unsigned_abs());
                Self::fill(dc, self.rect(x, 0, x + 1, 4), tint);
            }
            let _ = DrawIconEx(
                dc,
                self.scale(22),
                self.scale(22),
                self.icon,
                self.scale(44),
                self.scale(44),
                0,
                None,
                DI_NORMAL,
            );
            self.rounded(
                dc,
                self.rect(22, 206, WIDTH - 22, 213),
                self.palette.track,
                3,
            );
            let fill_w = (WIDTH - 44) * i32::try_from(progress.min(100)).unwrap_or(0) / 100;
            if fill_w > 0 {
                self.rounded(
                    dc,
                    self.rect(22, 206, 22 + fill_w.max(6), 213),
                    self.palette.primary,
                    3,
                );
            }
            let _ = EndPaint(window, &raw const paint);
        }
    }

    pub fn paint_primary(&self, lparam: LPARAM) {
        // SAFETY: WM_DRAWITEM supplies a DRAWITEMSTRUCT and a valid drawing context.
        unsafe {
            let item = &*(lparam.0 as *const DRAWITEMSTRUCT);
            let disabled = (item.itemState.0 & ODS_DISABLED.0) != 0;
            FillRect(item.hDC, &raw const item.rcItem, self.background);
            self.rounded(
                item.hDC,
                item.rcItem,
                if disabled {
                    self.palette.track
                } else {
                    self.palette.primary
                },
                18,
            );
            SetBkMode(item.hDC, TRANSPARENT);
            SetTextColor(
                item.hDC,
                if disabled {
                    self.palette.secondary
                } else {
                    self.palette.primary_text
                },
            );
            let old_font = SelectObject(item.hDC, self.font.into());
            let mut label = [0; 160];
            let count = usize::try_from(GetWindowTextW(item.hwndItem, &mut label)).unwrap_or(0);
            let mut area = item.rcItem;
            DrawTextW(
                item.hDC,
                &mut label[..count],
                &raw mut area,
                DT_CENTER | DT_SINGLELINE | DT_VCENTER,
            );
            SelectObject(item.hDC, old_font);
            if (item.itemState.0 & ODS_FOCUS.0) != 0 {
                let inset = self.scale(2).max(1);
                let focus_rect = RECT {
                    left: area.left + inset,
                    top: area.top + inset,
                    right: area.right - inset,
                    bottom: area.bottom - inset,
                };
                self.rounded_bordered(
                    item.hDC,
                    focus_rect,
                    if disabled {
                        self.palette.track
                    } else {
                        self.palette.primary
                    },
                    self.palette.primary_text,
                    16,
                );
                let old_font = SelectObject(item.hDC, self.font.into());
                let mut text_area = item.rcItem;
                DrawTextW(
                    item.hDC,
                    &mut label[..count],
                    &raw mut text_area,
                    DT_CENTER | DT_SINGLELINE | DT_VCENTER,
                );
                SelectObject(item.hDC, old_font);
            }
        }
    }

    pub unsafe fn control_colour(&self, dc: HDC, control: HWND) -> LRESULT {
        let in_options = [
            self.path,
            self.desktop,
            self.start_menu,
            self.associations,
            self.remove_data,
            self.folder_label,
            self.version_badge,
        ]
        .contains(&control);
        let (colour, brush) = if in_options {
            (self.palette.subtle, self.subtle)
        } else {
            (self.palette.panel, self.background)
        };
        // SAFETY: WM_CTLCOLOR supplies a drawing context valid until drawing completes.
        unsafe {
            let muted = [
                self.subtitle,
                self.status,
                self.folder_label,
                self.version_badge,
            ]
            .contains(&control);
            SetTextColor(
                dc,
                if muted {
                    self.palette.secondary
                } else {
                    self.palette.text
                },
            );
            SetBkColor(dc, colour);
        }
        LRESULT(brush.0 as isize)
    }

    fn rect(&self, left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT {
            left: self.scale(left),
            top: self.scale(top),
            right: self.scale(right),
            bottom: self.scale(bottom),
        }
    }

    fn rounded_bordered(
        &self,
        dc: HDC,
        rect: RECT,
        colour: COLORREF,
        border: COLORREF,
        radius: i32,
    ) {
        // SAFETY: drawing objects are restored to the live DC before being freed.
        unsafe {
            let brush = CreateSolidBrush(colour);
            let pen = CreatePen(PS_SOLID, self.scale(1).max(1), border);
            let old_brush = SelectObject(dc, brush.into());
            let old_pen = SelectObject(dc, pen.into());
            let diameter = self.scale(radius * 2);
            let _ = RoundRect(
                dc,
                rect.left,
                rect.top,
                rect.right,
                rect.bottom,
                diameter,
                diameter,
            );
            SelectObject(dc, old_pen);
            SelectObject(dc, old_brush);
            let _ = DeleteObject(pen.into());
            let _ = DeleteObject(brush.into());
        }
    }

    fn rounded(&self, dc: HDC, rect: RECT, colour: COLORREF, radius: i32) {
        // SAFETY: drawing objects are restored to the live DC before the brush is freed.
        unsafe {
            let brush = CreateSolidBrush(colour);
            let old_brush = SelectObject(dc, brush.into());
            let old_pen = SelectObject(dc, GetStockObject(NULL_PEN));
            let diameter = self.scale(radius * 2);
            let _ = RoundRect(
                dc,
                rect.left,
                rect.top,
                rect.right,
                rect.bottom,
                diameter,
                diameter,
            );
            SelectObject(dc, old_pen);
            SelectObject(dc, old_brush);
            let _ = DeleteObject(brush.into());
        }
    }

    fn fill(dc: HDC, rect: RECT, colour: COLORREF) {
        // SAFETY: the brush is used only for FillRect, which does not retain it.
        unsafe {
            let brush = CreateSolidBrush(colour);
            FillRect(dc, &raw const rect, brush);
            let _ = DeleteObject(brush.into());
        }
    }
}

impl Drop for Card {
    fn drop(&mut self) {
        // SAFETY: Card owns the fonts and brushes and outlives its child controls.
        unsafe {
            for handle in [
                self.background.into(),
                self.subtle.into(),
                self.font.into(),
                self.title_font.into(),
            ] {
                let _ = DeleteObject(handle);
            }
        }
    }
}

fn blend(left: COLORREF, right: COLORREF, amount: u32, width: u32) -> COLORREF {
    let channel = |shift: u32| {
        let start = (left.0 >> shift) & 255;
        let end = (right.0 >> shift) & 255;
        ((start * (width - amount) + end * amount) / width) << shift
    };
    COLORREF(channel(0) | channel(8) | channel(16))
}

unsafe fn font(size: i32, weight: u32, face: &[u16]) -> HFONT {
    // SAFETY: `face` is a NUL-terminated UTF-16 string that outlives the call.
    unsafe {
        CreateFontW(
            -size,
            0,
            0,
            0,
            i32::try_from(weight).unwrap_or(400),
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            0,
            PCWSTR(face.as_ptr()),
        )
    }
}

unsafe fn attribute(
    window: HWND,
    attribute: windows::Win32::Graphics::Dwm::DWMWINDOWATTRIBUTE,
    value: i32,
) -> bool {
    // SAFETY: each attribute used here accepts a 32-bit value.
    unsafe { DwmSetWindowAttribute(window, attribute, (&raw const value).cast(), 4).is_ok() }
}
