//! Launcher UI sound. The only sound in the launcher is the powerful launch
//! sound of the "Запустить" button: the MiStrike startup-splash sound
//! (`Startup Logo.ogg` from the game's Shooter/Audio resources, played by
//! ShooterStartupLogo), prepared as WAV and played through the Windows
//! multimedia API.

#[cfg(target_os = "windows")]
mod imp {
    use core::ffi::c_void;

    #[link(name = "winmm")]
    extern "system" {
        fn PlaySoundW(sound: *const u16, module: *mut c_void, flags: u32) -> i32;
    }

    const SND_MEMORY: u32 = 0x0004;
    const SND_NODEFAULT: u32 = 0x0002;
    const SND_SYNC: u32 = 0x0000;

    static LAUNCH_WAV: &[u8] = include_bytes!("../assets/sounds/launch.wav");

    pub fn play_launch() {
        // Playing from memory is synchronous in winmm, so play on a short-lived
        // thread to keep the UI responsive. A new launch interrupts the previous one.
        std::thread::spawn(|| unsafe {
            PlaySoundW(
                LAUNCH_WAV.as_ptr() as *const u16,
                core::ptr::null_mut(),
                SND_MEMORY | SND_NODEFAULT | SND_SYNC,
            );
        });
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    pub fn play_launch() {}
}

/// Plays the game's startup-splash sound as the «Запустить» button sound (non-blocking).
pub fn play_launch() {
    imp::play_launch();
}
