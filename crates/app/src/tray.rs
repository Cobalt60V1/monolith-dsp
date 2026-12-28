use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    ShowWindow,
    ToggleOverdrive,
    ToggleBypass,
    StopSoundpad,
    Exit,
}

pub struct SystemTray {
    _tray: TrayIcon,
    id_show: MenuId,
    id_overdrive: MenuId,
    id_bypass: MenuId,
    id_stop_sp: MenuId,
    id_exit: MenuId,
}

impl SystemTray {
    pub fn try_new() -> Option<Self> {
        let menu = Menu::new();
        let item_show = MenuItem::new("MONOLITH // SHOW WINDOW", true, None);
        let item_overdrive = MenuItem::new("TOGGLE OVERDRIVE", true, None);
        let item_bypass = MenuItem::new("TOGGLE BYPASS", true, None);
        let item_stop_sp = MenuItem::new("STOP SOUNDPAD", true, None);
        let item_exit = MenuItem::new("EXIT", true, None);

        let _ = menu.append(&item_show);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&item_overdrive);
        let _ = menu.append(&item_bypass);
        let _ = menu.append(&item_stop_sp);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&item_exit);

        let icon = build_oled_icon()?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("MONOLITH // DSP")
            .with_icon(icon)
            .build()
            .ok()?;

        Some(Self {
            _tray: tray,
            id_show: item_show.id().clone(),
            id_overdrive: item_overdrive.id().clone(),
            id_bypass: item_bypass.id().clone(),
            id_stop_sp: item_stop_sp.id().clone(),
            id_exit: item_exit.id().clone(),
        })
    }

    pub fn poll_actions(&self) -> Vec<TrayAction> {
        let mut actions = Vec::new();

        while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
            match ev {
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
                | TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                } => {
                    actions.push(TrayAction::ShowWindow);
                }
                _ => {}
            }
        }

        while let Ok(ev) = MenuEvent::receiver().try_recv() {
            if ev.id == self.id_show {
                actions.push(TrayAction::ShowWindow);
            } else if ev.id == self.id_overdrive {
                actions.push(TrayAction::ToggleOverdrive);
            } else if ev.id == self.id_bypass {
                actions.push(TrayAction::ToggleBypass);
            } else if ev.id == self.id_stop_sp {
                actions.push(TrayAction::StopSoundpad);
            } else if ev.id == self.id_exit {
                actions.push(TrayAction::Exit);
            }
        }

        actions
    }
}

pub fn build_oled_rgba() -> Vec<u8> {
    const SIZE: usize = 32;
    let mut rgba = vec![0u8; SIZE * SIZE * 4];

    for y in 0..SIZE {
        for x in 0..SIZE {
            let idx = (y * SIZE + x) * 4;
            let border = x <= 1 || x >= SIZE - 2 || y <= 1 || y >= SIZE - 2;

            // Три вертикальных эквалайзер-столбца + фирменная красная точка Signal Red
            let col1 = (6..=9).contains(&x) && (12..=24).contains(&y);
            let col2 = (14..=17).contains(&x) && (7..=24).contains(&y);
            let col3 = (22..=25).contains(&x) && (15..=24).contains(&y);
            let red_dot = (21..=25).contains(&x) && (6..=10).contains(&y);

            let (r, g, b, a) = if border {
                (255u8, 255u8, 255u8, 255u8)
            } else if red_dot {
                (255u8, 18u8, 26u8, 255u8)
            } else if col1 || col2 || col3 {
                (255u8, 255u8, 255u8, 255u8)
            } else {
                (0u8, 0u8, 0u8, 255u8)
            };

            rgba[idx] = r;
            rgba[idx + 1] = g;
            rgba[idx + 2] = b;
            rgba[idx + 3] = a;
        }
    }

    rgba
}

fn build_oled_icon() -> Option<Icon> {
    Icon::from_rgba(build_oled_rgba(), 32, 32).ok()
}