//! Tapping Shift is how Silver dodges, and five taps in a row is how Windows offers Sticky Keys.
//! The shortcut rests while the game has the focus; the feature itself, if in use, is not touched.

#[cfg(windows)]
mod system {
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct StickyKeys {
        size: u32,
        flags: u32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn SystemParametersInfoW(action: u32, size: u32, data: *mut StickyKeys, update: u32) -> i32;
    }

    const GET: u32 = 0x003A;
    const SET: u32 = 0x003B;
    const IN_USE: u32 = 0x1;
    const SHORTCUT: u32 = 0x4 | 0x8;
    const SIZE: u32 = size_of::<StickyKeys>() as u32;

    fn call(action: u32, keys: &mut StickyKeys) -> bool {
        // SAFETY: both actions take a pointer to a STICKYKEYS of the size it declares.
        unsafe { SystemParametersInfoW(action, SIZE, keys, 0) != 0 }
    }

    /// Turns the shortcut off and returns the flags to put back.
    pub fn rest() -> Option<u32> {
        let mut keys = StickyKeys { size: SIZE, flags: 0 };
        if !call(GET, &mut keys) || keys.flags & IN_USE != 0 || keys.flags & SHORTCUT == 0 {
            return None;
        }
        let before = keys.flags;
        keys.flags &= !SHORTCUT;
        call(SET, &mut keys).then_some(before)
    }

    pub fn restore(flags: u32) {
        call(SET, &mut StickyKeys { size: SIZE, flags });
    }
}

#[cfg(not(windows))]
mod system {
    pub fn rest() -> Option<u32> {
        None
    }
    pub fn restore(_: u32) {}
}

/// Puts the shortcut back when dropped, also while unwinding from a panic.
#[derive(Default)]
pub struct AccessKeys {
    before: Option<u32>,
}

impl AccessKeys {
    pub fn focus(&mut self, focused: bool) {
        if !focused {
            if let Some(flags) = self.before.take() {
                system::restore(flags);
            }
        } else if self.before.is_none() {
            self.before = system::rest();
        }
    }
}

impl Drop for AccessKeys {
    fn drop(&mut self) {
        self.focus(false);
    }
}
