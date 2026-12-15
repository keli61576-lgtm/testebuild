//! The Windows per-executable GPU preference, for hybrid-graphics notebooks
//! (Optimus): without it, Windows may run the game on the integrated GPU
//! even though the launcher's hardware detection reports the RTX card.
//!
//! Windows Graphics Settings keeps one registry value per executable under
//! `HKCU\SOFTWARE\Microsoft\DirectX\UserGpuPreferences`, read at process
//! creation. Play and Prepare Shaders write `GpuPreference=2;` (high
//! performance) for the runtime executable and the game's executable, and
//! leave a value the user set themselves alone. Nothing is written on a
//! single-adapter desktop.

/// The value Windows Graphics Settings writes for a high-performance GPU
/// preference.
#[cfg(windows)]
const HIGH_PERFORMANCE: &str = "GpuPreference=2;";

/// What the launcher does with an executable's GPU preference.
#[cfg(windows)]
pub(crate) enum Action {
    /// No value yet: write the high-performance one.
    Set,
    /// The high-performance value is already there: nothing to do.
    Kept,
    /// A different value is set (by the user or another program): left
    /// alone, and said in the console.
    LeftAlone(String),
}

/// The action for an executable whose registry value is `existing` (`None`
/// where there is none).
#[cfg(windows)]
pub(crate) fn action(existing: Option<&str>) -> Action {
    match existing {
        None => Action::Set,
        Some(value) if value == HIGH_PERFORMANCE => Action::Kept,
        Some(value) => Action::LeftAlone(value.to_owned()),
    }
}

/// Writes the high-performance GPU preference for each executable in `exes`
/// (skipping empty paths) on a hybrid-graphics system, and returns the
/// console notes for what was done or refused. A note is only written when
/// something happened: a first write, or a preference left alone.
#[cfg(windows)]
pub(crate) fn ensure_high_performance(exes: &[&std::path::Path]) -> Vec<String> {
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
    };
    use windows::core::{PCWSTR, w};

    const SUBKEY: PCWSTR = w!("SOFTWARE\\Microsoft\\DirectX\\UserGpuPreferences");

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// The registry value's data as text (a REG_SZ's UTF-16, up to its nul).
    fn text_of(data: &[u8]) -> String {
        let units: Vec<u16> = data
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .take_while(|&unit| unit != 0)
            .collect();
        let text = String::from_utf16_lossy(&units);
        text.chars().take(80).collect()
    }

    let mut notes = Vec::new();
    if !crate::hardware::hybrid_graphics() {
        return notes;
    }
    // SAFETY: plain per-user registry reads and writes; the key handle is
    // closed below and the buffers outlive the calls.
    unsafe {
        let mut key = HKEY::default();
        let opened = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            SUBKEY,
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_QUERY_VALUE | KEY_SET_VALUE,
            None,
            &mut key,
            None,
        );
        if opened != ERROR_SUCCESS {
            notes.push(
                "GPU preference: the Windows registry key could not be opened; the game may run on the integrated GPU"
                    .to_owned(),
            );
            return notes;
        }
        for exe in exes {
            if !exe.is_file() {
                continue;
            }
            let path = exe.to_string_lossy().into_owned();
            let name = wide(&path);
            let mut kind = REG_SZ;
            let mut data = [0u8; 512];
            let mut size = data.len() as u32;
            let read = RegQueryValueExW(
                key,
                PCWSTR(name.as_ptr()),
                None,
                Some(&mut kind),
                Some(data.as_mut_ptr()),
                Some(&mut size),
            );
            let existing = match read {
                ERROR_SUCCESS => {
                    let end = (size as usize).min(data.len());
                    Some(text_of(&data[..end]))
                }
                ERROR_FILE_NOT_FOUND => None,
                _ => None,
            };
            match action(existing.as_deref()) {
                Action::Kept => {}
                Action::LeftAlone(value) => notes.push(format!(
                    "GPU preference: Windows has '{value}' for {path}; leaving it as set in Graphics Settings"
                )),
                Action::Set => {
                    let value: Vec<u8> = wide(HIGH_PERFORMANCE)
                        .iter()
                        .flat_map(|unit| unit.to_le_bytes())
                        .collect();
                    let written = RegSetValueExW(
                        key,
                        PCWSTR(name.as_ptr()),
                        None,
                        REG_SZ,
                        Some(&value),
                    );
                    if written == ERROR_SUCCESS {
                        notes.push(format!(
                            "GPU preference: high performance set in Windows for {path}"
                        ));
                    } else {
                        notes.push(format!(
                            "GPU preference: Windows refused the high-performance setting for {path}; the game may run on the integrated GPU"
                        ));
                    }
                }
            }
        }
        let _ = RegCloseKey(key);
    }
    notes
}

#[cfg(all(test, windows))]
mod tests {
    use super::action;
    use super::Action;

    #[test]
    fn a_missing_preference_is_set_and_a_foreign_one_is_left_alone() {
        assert!(matches!(action(None), Action::Set));
        assert!(matches!(action(Some("GpuPreference=2;")), Action::Kept));
        assert!(matches!(
            action(Some("GpuPreference=0;")),
            Action::LeftAlone(value) if value == "GpuPreference=0;"
        ));
    }
}
