//! System-tray integration: icon, quick-controls menu, show/hide of the window.
//!
//! The window is hidden/shown with plain Win32 calls rather than through egui,
//! because a hidden window gets no redraw events and egui could never process
//! a "show" command sent to it. Menu toggles flip the shared atomics directly,
//! so they also work while the window is hidden.

use crate::shared::Shared;
use eframe::egui;
use std::sync::Arc;

/// Unique on purpose: we look the window up by this title.
pub const WINDOW_TITLE: &str = "Shush Noise Canceller";

#[cfg(windows)]
mod imp {
    use super::{Arc, Shared, WINDOW_TITLE};
    use eframe::egui;
    use std::cell::RefCell;
    use std::sync::atomic::Ordering::Relaxed;
    use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, MouseButton, TrayIcon, TrayIconBuilder, TrayIconEvent};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SetForegroundWindow, ShowWindow, SW_HIDE, SW_RESTORE,
    };

    struct Checks {
        suppress: CheckMenuItem,
        hard: CheckMenuItem,
        accent: CheckMenuItem,
    }

    thread_local! {
        // Tray objects must live on the thread that runs the window event loop.
        static TRAY: RefCell<Option<TrayIcon>> = RefCell::new(None);
        static CHECKS: RefCell<Option<Checks>> = RefCell::new(None);
    }

    fn find_window() -> Option<isize> {
        let title: Vec<u16> = WINDOW_TITLE.encode_utf16().chain(std::iter::once(0)).collect();
        let h = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
        if (h as usize) == 0 {
            None
        } else {
            Some(h as isize)
        }
    }

    pub fn hide_main_window() {
        if let Some(h) = find_window() {
            unsafe {
                ShowWindow(h as _, SW_HIDE);
            }
        }
    }

    fn show_main_window() {
        if let Some(h) = find_window() {
            unsafe {
                ShowWindow(h as _, SW_RESTORE);
                SetForegroundWindow(h as _);
            }
        }
    }

    /// Hides the tray icon right before the process exits so no ghost icon is left.
    pub fn remove() {
        TRAY.with(|c| {
            if let Some(t) = c.borrow().as_ref() {
                let _ = t.set_visible(false);
            }
        });
    }

    /// Keeps the menu's check marks in step with changes made in the main window.
    pub fn sync_checks(sh: &Shared) {
        CHECKS.with(|c| {
            if let Some(ch) = c.borrow().as_ref() {
                let want = [
                    sh.suppress.load(Relaxed),
                    sh.hard_mode.load(Relaxed),
                    sh.accent_on.load(Relaxed),
                ];
                for (item, w) in [&ch.suppress, &ch.hard, &ch.accent].into_iter().zip(want) {
                    if item.is_checked() != w {
                        item.set_checked(w);
                    }
                }
            }
        });
    }

    fn make_icon() -> Icon {
        // 32x32 RGBA generated from the Shush logo (assets/make_logo.py)
        Icon::from_rgba(include_bytes!("../assets/icons/tray32.rgba").to_vec(), 32, 32)
            .expect("valid icon data")
    }

    /// Call once, on the main thread, after the window exists.
    pub fn install(ctx: egui::Context, shared: Arc<Shared>) {
        let open = MenuItem::new("Open Shush", true, None);
        let suppress = CheckMenuItem::new("Noise suppression", true, shared.suppress.load(Relaxed), None);
        let hard = CheckMenuItem::new("Hard reduce", true, shared.hard_mode.load(Relaxed), None);
        let accent = CheckMenuItem::new("Accent conversion (experimental)", true, shared.accent_on.load(Relaxed), None);
        let quit = MenuItem::new("Quit", true, None);

        let menu = Menu::new();
        let _ = menu.append_items(&[
            &open,
            &PredefinedMenuItem::separator(),
            &suppress,
            &hard,
            &accent,
            &PredefinedMenuItem::separator(),
            &quit,
        ]);
        let (open_id, quit_id) = (open.id().clone(), quit.id().clone());
        CHECKS.with(|c| *c.borrow_mut() = Some(Checks { suppress, hard, accent }));

        let ctx_menu = ctx.clone();
        MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
            if e.id == open_id {
                show_main_window();
            } else if e.id == quit_id {
                remove();
                std::process::exit(0);
            } else {
                // a check item was toggled: Windows already flipped its mark
                CHECKS.with(|c| {
                    if let Some(ch) = c.borrow().as_ref() {
                        if e.id == *ch.suppress.id() {
                            shared.suppress.store(ch.suppress.is_checked(), Relaxed);
                        } else if e.id == *ch.hard.id() {
                            shared.hard_mode.store(ch.hard.is_checked(), Relaxed);
                        } else if e.id == *ch.accent.id() {
                            shared.accent_on.store(ch.accent.is_checked(), Relaxed);
                        }
                    }
                });
            }
            ctx_menu.request_repaint();
        }));

        // Click opens the menu; double-click opens the window.
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
            if let TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } = e {
                show_main_window();
                ctx.request_repaint();
            }
        }));

        match TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Shush - noise cancellation")
            .with_icon(make_icon())
            .build()
        {
            Ok(t) => TRAY.with(|c| *c.borrow_mut() = Some(t)),
            Err(e) => eprintln!("could not create tray icon: {e}"),
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::{Arc, Shared};
    use eframe::egui;
    pub fn install(_ctx: egui::Context, _shared: Arc<Shared>) {}
    pub fn hide_main_window() {}
    pub fn remove() {}
    pub fn sync_checks(_sh: &Shared) {}
}

pub use imp::{hide_main_window, install, remove, sync_checks};

#[allow(dead_code)]
fn _keep_egui_import(_: &egui::Context) {}
