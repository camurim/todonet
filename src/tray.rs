use std::sync::mpsc::{self, Receiver, Sender};

use eframe::egui;

/// Commands sent from the system tray icon / menu to the main UI thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    ToggleVisible,
    Show,
    Hide,
    ShowCinematic,
    ShowGtdMatrix,
    NewTask,
    Reload,
    Quit,
}

/// Cross-platform system tray handle.
/// Dropping this handle shuts down the tray icon cleanly.
pub struct TrayHandle {
    rx: Receiver<TrayCommand>,
    #[cfg(target_os = "linux")]
    _inner: Option<linux_impl::LinuxTrayBackend>,
    #[cfg(target_os = "windows")]
    _inner: Option<tray_icon::TrayIcon>,
}

impl TrayHandle {
    /// Spawns the OS system tray icon in the background.
    /// Never panics if the environment has no tray / D-Bus (e.g. headless Xvfb).
    pub fn spawn(ctx: egui::Context) -> Self {
        let (tx, rx) = mpsc::channel();

        #[cfg(target_os = "linux")]
        let inner = linux_impl::spawn_tray(tx, ctx);

        #[cfg(target_os = "windows")]
        let inner = windows_impl::spawn_tray(tx, ctx);

        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        let _ = (tx, ctx);

        Self {
            rx,
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            _inner: inner,
        }
    }

    /// Returns true if the system tray backend was initialized successfully.
    pub fn is_active(&self) -> bool {
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        {
            self._inner.is_some()
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            false
        }
    }

    /// Drains all pending tray commands without blocking.
    pub fn poll_commands(&self) -> Vec<TrayCommand> {
        let mut cmds = Vec::new();
        while let Ok(cmd) = self.rx.try_recv() {
            cmds.push(cmd);
        }
        cmds
    }
}

fn send_cmd(tx: &Sender<TrayCommand>, ctx: &egui::Context, cmd: TrayCommand) {
    let _ = tx.send(cmd);
    ctx.request_repaint();
}

#[cfg(target_os = "linux")]
mod linux_impl {
    use super::{send_cmd, TrayCommand};
    use eframe::egui;
    use ksni::blocking::TrayMethods;
    use ksni::menu::{MenuItem, StandardItem};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::Sender;
    use std::sync::Arc;
    use std::thread;

    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{
        AtomEnum, ClientMessageEvent, ConnectionExt, CreateGCAux, CreateWindowAux, EventMask,
        ImageFormat, PropMode, WindowClass,
    };
    use x11rb::protocol::Event;
    use x11rb::wrapper::ConnectionExt as WrapperConnectionExt;

    pub enum LinuxTrayBackend {
        Sni(ksni::blocking::Handle<NetTodoTray>),
        XEmbed(XEmbedTrayGuard),
    }

    pub struct XEmbedTrayGuard {
        running: Arc<AtomicBool>,
    }

    impl Drop for XEmbedTrayGuard {
        fn drop(&mut self) {
            self.running.store(false, Ordering::Relaxed);
        }
    }

    pub struct NetTodoTray {
        tx: Sender<TrayCommand>,
        ctx: egui::Context,
        icon_pixmap: Vec<ksni::Icon>,
    }

    impl NetTodoTray {
        fn dispatch(&self, cmd: TrayCommand) {
            send_cmd(&self.tx, &self.ctx, cmd);
        }
    }

    impl ksni::Tray for NetTodoTray {
        fn id(&self) -> String {
            "nettodo".to_string()
        }

        fn title(&self) -> String {
            "NetTodo - To-Do List".to_string()
        }

        /// Empty string forces StatusNotifier hosts (including Qtile's widget.StatusNotifier)
        /// to render `icon_pixmap()` directly instead of looking up a theme icon by name.
        fn icon_name(&self) -> String {
            String::new()
        }

        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            self.icon_pixmap.clone()
        }

        fn tool_tip(&self) -> ksni::ToolTip {
            ksni::ToolTip {
                title: "NetTodo".to_string(),
                description: "Left-click to Show / Hide To-Do List".to_string(),
                ..Default::default()
            }
        }

        fn activate(&mut self, _x: i32, _y: i32) {
            self.dispatch(TrayCommand::ToggleVisible);
        }

        fn menu(&self) -> Vec<MenuItem<Self>> {
            vec![
                StandardItem {
                    label: "Show / Hide To-Do List".to_string(),
                    activate: Box::new(|this: &mut Self| this.dispatch(TrayCommand::ToggleVisible)),
                    ..Default::default()
                }
                .into(),
                MenuItem::Separator,
                StandardItem {
                    label: "Cinematic View (@NextActions)".to_string(),
                    activate: Box::new(|this: &mut Self| this.dispatch(TrayCommand::ShowCinematic)),
                    ..Default::default()
                }
                .into(),
                StandardItem {
                    label: "Full GTD Matrix".to_string(),
                    activate: Box::new(|this: &mut Self| this.dispatch(TrayCommand::ShowGtdMatrix)),
                    ..Default::default()
                }
                .into(),
                MenuItem::Separator,
                StandardItem {
                    label: "New Task...".to_string(),
                    activate: Box::new(|this: &mut Self| this.dispatch(TrayCommand::NewTask)),
                    ..Default::default()
                }
                .into(),
                StandardItem {
                    label: "Reload todo.txt".to_string(),
                    activate: Box::new(|this: &mut Self| this.dispatch(TrayCommand::Reload)),
                    ..Default::default()
                }
                .into(),
                MenuItem::Separator,
                StandardItem {
                    label: "Quit NetTodo".to_string(),
                    activate: Box::new(|this: &mut Self| this.dispatch(TrayCommand::Quit)),
                    ..Default::default()
                }
                .into(),
            ]
        }
    }

    pub fn spawn_tray(tx: Sender<TrayCommand>, ctx: egui::Context) -> Option<LinuxTrayBackend> {
        let icon_pixmap: Vec<ksni::Icon> = build_sni_icon().into_iter().collect();

        // 1. Try StatusNotifierItem (SNI / D-Bus) if a watcher is currently running
        //    (Qtile widget.StatusNotifier, Waybar, KDE, GNOME AppIndicator, Sway).
        let sni_tray = NetTodoTray {
            tx: tx.clone(),
            ctx: ctx.clone(),
            icon_pixmap: icon_pixmap.clone(),
        };
        if let Ok(handle) = sni_tray.spawn() {
            return Some(LinuxTrayBackend::Sni(handle));
        }

        // 2. Fallback to classic X11 XEmbed (_NET_SYSTEM_TRAY_S0)
        //    (Qtile widget.Systray, i3bar, Polybar, dwm, awesome, XFCE, Openbox).
        if let Some(guard) = spawn_xembed_tray(tx.clone(), ctx.clone()) {
            return Some(LinuxTrayBackend::XEmbed(guard));
        }

        // 3. Final fallback: wait asynchronously for an SNI watcher (e.g. Wayland autostart).
        let late_sni = NetTodoTray {
            tx,
            ctx,
            icon_pixmap,
        };
        late_sni
            .assume_sni_available(true)
            .spawn()
            .ok()
            .map(LinuxTrayBackend::Sni)
    }

    /// Converts the embedded PNG icon into ARGB32 network byte order for StatusNotifierItem.
    fn build_sni_icon() -> Option<ksni::Icon> {
        let icon_data =
            eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).ok()?;
        let mut argb = Vec::with_capacity(icon_data.rgba.len());
        for chunk in icon_data.rgba.chunks_exact(4) {
            argb.push(chunk[3]); // A
            argb.push(chunk[0]); // R
            argb.push(chunk[1]); // G
            argb.push(chunk[2]); // B
        }
        Some(ksni::Icon {
            width: icon_data.width as i32,
            height: icon_data.height as i32,
            data: argb,
        })
    }

    /// Native pure-Rust X11 XEmbed system tray client (`_NET_SYSTEM_TRAY_S<screen>`).
    /// Works directly with Qtile's `widget.Systray()`, i3bar, Polybar, dwm, etc.
    fn spawn_xembed_tray(tx: Sender<TrayCommand>, ctx: egui::Context) -> Option<XEmbedTrayGuard> {
        let icon_data =
            eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).ok()?;
        let (conn, screen_num) = x11rb::connect(None).ok()?;
        let screen = &conn.setup().roots[screen_num];
        let root = screen.root;
        let root_depth = screen.root_depth;
        let black_pixel = screen.black_pixel;

        let tray_atom_name = format!("_NET_SYSTEM_TRAY_S{}", screen_num);
        let tray_atom = conn
            .intern_atom(false, tray_atom_name.as_bytes())
            .ok()?
            .reply()
            .ok()?
            .atom;
        let tray_manager = conn.get_selection_owner(tray_atom).ok()?.reply().ok()?.owner;
        if tray_manager == 0 {
            return None;
        }

        let opcode_atom = conn
            .intern_atom(false, b"_NET_SYSTEM_TRAY_OPCODE")
            .ok()?
            .reply()
            .ok()?
            .atom;
        let xembed_info_atom = conn
            .intern_atom(false, b"_XEMBED_INFO")
            .ok()?
            .reply()
            .ok()?
            .atom;
        let net_wm_name_atom = conn
            .intern_atom(false, b"_NET_WM_NAME")
            .ok()?
            .reply()
            .ok()?
            .atom;
        let utf8_string_atom = conn
            .intern_atom(false, b"UTF8_STRING")
            .ok()?
            .reply()
            .ok()?
            .atom;

        let win = conn.generate_id().ok()?;
        let initial_size: u16 = 24;
        let win_aux = CreateWindowAux::new()
            .background_pixel(black_pixel)
            .event_mask(
                EventMask::EXPOSURE | EventMask::STRUCTURE_NOTIFY | EventMask::BUTTON_PRESS,
            );

        conn.create_window(
            root_depth,
            win,
            root,
            0,
            0,
            initial_size,
            initial_size,
            0,
            WindowClass::INPUT_OUTPUT,
            0,
            &win_aux,
        )
        .ok()?;

        // Required XEMBED property: version=0, flags=XEMBED_MAPPED (1)
        let xembed_info: [u32; 2] = [0, 1];
        conn.change_property32(
            PropMode::REPLACE,
            win,
            xembed_info_atom,
            xembed_info_atom,
            &xembed_info,
        )
        .ok()?;

        let _ = conn.change_property8(
            PropMode::REPLACE,
            win,
            AtomEnum::WM_NAME,
            AtomEnum::STRING,
            b"NetTodo",
        );
        let _ = conn.change_property8(
            PropMode::REPLACE,
            win,
            net_wm_name_atom,
            utf8_string_atom,
            b"NetTodo",
        );
        let _ = conn.change_property8(
            PropMode::REPLACE,
            win,
            AtomEnum::WM_CLASS,
            AtomEnum::STRING,
            b"nettodo\0NetTodo\0",
        );

        let gc = conn.generate_id().ok()?;
        conn.create_gc(gc, win, &CreateGCAux::new()).ok()?;

        // Send SYSTEM_TRAY_REQUEST_DOCK (opcode = 0) to the tray manager (e.g. Qtile widget.Systray)
        const SYSTEM_TRAY_REQUEST_DOCK: u32 = 0;
        let dock_msg = ClientMessageEvent::new(
            32,
            tray_manager,
            opcode_atom,
            [0, SYSTEM_TRAY_REQUEST_DOCK, win, 0, 0],
        );
        conn.send_event(false, tray_manager, EventMask::NO_EVENT, dock_msg)
            .ok()?;
        conn.flush().ok()?;

        let running = Arc::new(AtomicBool::new(true));
        let running_thread = Arc::clone(&running);

        thread::spawn(move || {
            let mut cur_w = initial_size;
            let mut cur_h = initial_size;

            let redraw = |w: u16, h: u16| {
                let bgrx = scale_rgba_to_bgrx(&icon_data.rgba, icon_data.width, icon_data.height, w, h);
                let _ = conn.put_image(
                    ImageFormat::Z_PIXMAP,
                    win,
                    gc,
                    w,
                    h,
                    0,
                    0,
                    0,
                    root_depth,
                    &bgrx,
                );
                let _ = conn.flush();
            };

            redraw(cur_w, cur_h);

            while running_thread.load(Ordering::Relaxed) {
                match conn.wait_for_event() {
                    Ok(Event::Expose(_)) => {
                        redraw(cur_w, cur_h);
                    }
                    Ok(Event::ConfigureNotify(ev)) => {
                        if ev.width > 0 && ev.height > 0 {
                            cur_w = ev.width;
                            cur_h = ev.height;
                            redraw(cur_w, cur_h);
                        }
                    }
                    Ok(Event::ButtonPress(ev)) => match ev.detail {
                        1 => send_cmd(&tx, &ctx, TrayCommand::ToggleVisible),
                        2 => send_cmd(&tx, &ctx, TrayCommand::NewTask),
                        3 => send_cmd(&tx, &ctx, TrayCommand::ShowGtdMatrix),
                        _ => {}
                    },
                    Ok(_) => {}
                    Err(_) => break,
                }
            }

            let _ = conn.destroy_window(win);
            let _ = conn.flush();
        });

        Some(XEmbedTrayGuard { running })
    }

    /// Scales an RGBA image to `(dst_w, dst_h)` in X11 little-endian BGRX 32bpp format,
    /// blending transparent corners against a neutral dark bar background.
    fn scale_rgba_to_bgrx(
        src: &[u8],
        src_w: u32,
        src_h: u32,
        dst_w: u16,
        dst_h: u16,
    ) -> Vec<u8> {
        let dw = dst_w.max(1) as u32;
        let dh = dst_h.max(1) as u32;
        let mut out = vec![0u8; (dw * dh * 4) as usize];

        let bg_r: u32 = 24;
        let bg_g: u32 = 24;
        let bg_b: u32 = 24;

        for y in 0..dh {
            let sy = (y * src_h / dh).min(src_h.saturating_sub(1));
            for x in 0..dw {
                let sx = (x * src_w / dw).min(src_w.saturating_sub(1));
                let s_idx = ((sy * src_w + sx) * 4) as usize;
                let r = src[s_idx] as u32;
                let g = src[s_idx + 1] as u32;
                let b = src[s_idx + 2] as u32;
                let a = src[s_idx + 3] as u32;
                let inv_a = 255 - a;

                let out_r = ((r * a + bg_r * inv_a) / 255) as u8;
                let out_g = ((g * a + bg_g * inv_a) / 255) as u8;
                let out_b = ((b * a + bg_b * inv_a) / 255) as u8;

                let d_idx = ((y * dw + x) * 4) as usize;
                out[d_idx] = out_b;
                out[d_idx + 1] = out_g;
                out[d_idx + 2] = out_r;
                out[d_idx + 3] = 255;
            }
        }
        out
    }
}

#[cfg(target_os = "windows")]
mod windows_impl {
    use super::{send_cmd, TrayCommand};
    use eframe::egui;
    use std::sync::mpsc::Sender;
    use std::thread;
    use std::time::Duration;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

    pub fn spawn_tray(tx: Sender<TrayCommand>, ctx: egui::Context) -> Option<TrayIcon> {
        let icon_data =
            eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).ok()?;
        let icon = Icon::from_rgba(icon_data.rgba, icon_data.width, icon_data.height).ok()?;

        let menu = Menu::new();
        let item_toggle = MenuItem::new("Show / Hide To-Do List", true, None);
        let item_cine = MenuItem::new("Cinematic View (@NextActions)", true, None);
        let item_gtd = MenuItem::new("Full GTD Matrix", true, None);
        let item_new = MenuItem::new("New Task...", true, None);
        let item_reload = MenuItem::new("Reload todo.txt", true, None);
        let item_quit = MenuItem::new("Quit NetTodo", true, None);

        let _ = menu.append(&item_toggle);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&item_cine);
        let _ = menu.append(&item_gtd);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&item_new);
        let _ = menu.append(&item_reload);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&item_quit);

        let id_toggle = item_toggle.id().clone();
        let id_cine = item_cine.id().clone();
        let id_gtd = item_gtd.id().clone();
        let id_new = item_new.id().clone();
        let id_reload = item_reload.id().clone();
        let id_quit = item_quit.id().clone();

        let tray = TrayIconBuilder::new()
            .with_tooltip("NetTodo - Left-click to Show / Hide")
            .with_icon(icon)
            .with_menu(Box::new(menu))
            .build()
            .ok()?;

        thread::spawn(move || {
            let menu_rx = MenuEvent::receiver();
            let tray_rx = TrayIconEvent::receiver();
            loop {
                while let Ok(ev) = menu_rx.try_recv() {
                    if ev.id == id_toggle {
                        send_cmd(&tx, &ctx, TrayCommand::ToggleVisible);
                    } else if ev.id == id_cine {
                        send_cmd(&tx, &ctx, TrayCommand::ShowCinematic);
                    } else if ev.id == id_gtd {
                        send_cmd(&tx, &ctx, TrayCommand::ShowGtdMatrix);
                    } else if ev.id == id_new {
                        send_cmd(&tx, &ctx, TrayCommand::NewTask);
                    } else if ev.id == id_reload {
                        send_cmd(&tx, &ctx, TrayCommand::Reload);
                    } else if ev.id == id_quit {
                        send_cmd(&tx, &ctx, TrayCommand::Quit);
                        return;
                    }
                }
                while let Ok(ev) = tray_rx.try_recv() {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = ev
                    {
                        send_cmd(&tx, &ctx, TrayCommand::ToggleVisible);
                    }
                }
                thread::sleep(Duration::from_millis(50));
            }
        });

        Some(tray)
    }
}
