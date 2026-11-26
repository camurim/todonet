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
    _inner: Option<ksni::blocking::Handle<linux_impl::NetTodoTray>>,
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
    use std::sync::mpsc::Sender;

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

        fn icon_name(&self) -> String {
            "nettodo".to_string()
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

    pub fn spawn_tray(
        tx: Sender<TrayCommand>,
        ctx: egui::Context,
    ) -> Option<ksni::blocking::Handle<NetTodoTray>> {
        let icon_pixmap = build_sni_icon().into_iter().collect();
        let tray = NetTodoTray {
            tx,
            ctx,
            icon_pixmap,
        };
        tray.assume_sni_available(true).spawn().ok()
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
