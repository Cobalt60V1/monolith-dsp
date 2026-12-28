use monolith_mixer::KeyBind;

#[cfg(windows)]
#[link(name = "user32")]
extern "system" {
    fn GetAsyncKeyState(v_key: i32) -> i16;
}

const VK_BACK: u16 = 0x08;
const VK_SHIFT: u16 = 0x10;
const VK_CONTROL: u16 = 0x11;
const VK_MENU: u16 = 0x12;
const VK_ESCAPE: u16 = 0x1B;
const VK_DELETE: u16 = 0x2E;

const SCAN_VKS: &[u16] = &[
    // F1–F12
    0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7A, 0x7B,
    // 0–9
    0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39,
    // A–Z
    0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4A, 0x4B, 0x4C, 0x4D, 0x4E, 0x4F,
    0x50, 0x51, 0x52, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5A,
    // Numpad 0–9 + операторы
    0x60, 0x61, 0x62, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A, 0x6B, 0x6D, 0x6E, 0x6F,
    // Навигация и символы
    0x2D, 0x24, 0x21, 0x22, 0x23, 0xC0, 0xBD, 0xBB, 0xDB, 0xDD,
];

#[derive(Debug, Clone)]
pub enum HotkeyPollResult {
    Triggers(Vec<usize>),
    Captured(KeyBind),
    ClearBind,
    CancelCapture,
}

pub struct GlobalHotkeyPoller {
    prev_down: [bool; 256],
}

impl Default for GlobalHotkeyPoller {
    fn default() -> Self {
        Self {
            prev_down: [false; 256],
        }
    }
}

impl GlobalHotkeyPoller {
    #[cfg(windows)]
    #[inline]
    fn is_vk_down(vk: u16) -> bool {
        unsafe { ((GetAsyncKeyState(vk as i32) as u16) & 0x8000) != 0 }
    }

    #[cfg(not(windows))]
    #[inline]
    fn is_vk_down(_vk: u16) -> bool {
        false
    }

    #[inline]
    fn sample_rising(&mut self, vk: u16) -> bool {
        let idx = vk as usize;
        let down = Self::is_vk_down(vk);
        let rising = down && !self.prev_down[idx];
        self.prev_down[idx] = down;
        rising
    }

    pub fn poll(&mut self, capturing: bool, binds: &[Option<KeyBind>]) -> HotkeyPollResult {
        let ctrl = Self::is_vk_down(VK_CONTROL);
        let alt = Self::is_vk_down(VK_MENU);
        let shift = Self::is_vk_down(VK_SHIFT);

        let esc_rising = self.sample_rising(VK_ESCAPE);
        let back_rising = self.sample_rising(VK_BACK);
        let del_rising = self.sample_rising(VK_DELETE);

        let mut rising_vks = Vec::new();
        for &vk in SCAN_VKS {
            if self.sample_rising(vk) {
                rising_vks.push(vk);
            }
        }

        if capturing {
            if esc_rising {
                return HotkeyPollResult::CancelCapture;
            }
            if back_rising || del_rising {
                return HotkeyPollResult::ClearBind;
            }
            if let Some(&vk) = rising_vks.first() {
                return HotkeyPollResult::Captured(KeyBind {
                    vk,
                    ctrl,
                    alt,
                    shift,
                });
            }
            return HotkeyPollResult::Triggers(Vec::new());
        }

        let mut triggered = Vec::new();
        if !rising_vks.is_empty() {
            for (pad_idx, bind_opt) in binds.iter().enumerate() {
                if let Some(b) = bind_opt {
                    if b.ctrl == ctrl
                        && b.alt == alt
                        && b.shift == shift
                        && rising_vks.contains(&b.vk)
                    {
                        triggered.push(pad_idx);
                    }
                }
            }
        }

        HotkeyPollResult::Triggers(triggered)
    }
}