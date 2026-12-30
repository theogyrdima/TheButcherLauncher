//! Launcher UI sounds: the powerful launch sound of the "Запустить" button
//! (MiStrike startup-splash sound prepared as WAV) and short notification
//! chimes for incoming friend requests and play-together invites, played
//! through the Windows multimedia API.

#[cfg(target_os = "windows")]
mod imp {
    use core::ffi::c_void;
    use std::sync::Mutex;

    #[link(name = "winmm")]
    extern "system" {
        fn PlaySoundW(sound: *const u16, module: *mut c_void, flags: u32) -> i32;
    }

    const SND_MEMORY: u32 = 0x0004;
    const SND_NODEFAULT: u32 = 0x0002;
    const SND_SYNC: u32 = 0x0000;

    static LAUNCH_WAV: &[u8] = include_bytes!("../assets/sounds/launch.wav");
    static FRIEND_REQUEST_WAV: &[u8] = include_bytes!("../assets/sounds/friend_request.wav");
    static PLAY_INVITE_WAV: &[u8] = include_bytes!("../assets/sounds/play_invite.wav");
    static NOTIFY_LOCK: Mutex<()> = Mutex::new(());

    fn play_thread(wav: &'static [u8], serialize: bool) {
        std::thread::spawn(move || {
            let _guard = if serialize {
                NOTIFY_LOCK.lock().ok()
            } else {
                None
            };
            unsafe {
                PlaySoundW(
                    wav.as_ptr() as *const u16,
                    core::ptr::null_mut(),
                    SND_MEMORY | SND_NODEFAULT | SND_SYNC,
                );
            }
        });
    }

    pub fn play_launch() {
        // Playing from memory is synchronous in winmm, so play on a short-lived
        // thread to keep the UI responsive. A new launch interrupts the previous one.
        play_thread(LAUNCH_WAV, false);
    }

    pub fn play_friend_request() {
        play_thread(FRIEND_REQUEST_WAV, true);
    }

    pub fn play_play_invite() {
        play_thread(PLAY_INVITE_WAV, true);
    }

}

#[cfg(not(target_os = "windows"))]
mod imp {
    pub fn play_launch() {}
    pub fn play_friend_request() {}
    pub fn play_play_invite() {}
}

/// Plays the game's startup-splash sound as the "Запустить" button sound (non-blocking).
pub fn play_launch() {
    imp::play_launch();
}

/// Short chime for an incoming TheButcherID friend request.
pub fn play_friend_request() {
    imp::play_friend_request();
}

/// Short chime for an incoming MiStrike play-together invite.
pub fn play_play_invite() {
    imp::play_play_invite();
}


#[cfg(test)]
mod tests {
    #[test]
    fn notification_sounds_are_valid_wav_files() {
        for bytes in [
            &include_bytes!("../assets/sounds/friend_request.wav")[..],
            &include_bytes!("../assets/sounds/play_invite.wav")[..],
        ] {
            assert_eq!(&bytes[0..4], b"RIFF");
            assert_eq!(&bytes[8..12], b"WAVE");
            assert!(bytes.len() > 20_000);
        }
    }
}
