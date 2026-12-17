use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn copy_image_to_clipboard(
    width: usize,
    height: usize,
    rgba_bytes: &[u8],
) -> Result<(), String> {
    let mut clipboard =
        arboard::Clipboard::new().map_err(|e| format!("Clipboard unavailable: {e}"))?;
    let img_data = arboard::ImageData {
        width,
        height,
        bytes: Cow::Borrowed(rgba_bytes),
    };
    clipboard
        .set_image(img_data)
        .map_err(|e| format!("Failed to copy image: {e}"))
}

pub fn move_to_recycle_bin(path: &Path) -> Result<(), String> {
    trash::delete(path).map_err(|e| format!("Recycle Bin failed: {e}"))
}

pub fn reveal_in_explorer(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let cleaned = strip_verbatim_prefix(&canonical);
        Command::new("explorer.exe")
            .arg(format!("/select,{}", cleaned.display()))
            .spawn()
            .map_err(|e| format!("Failed to open Explorer: {e}"))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("Reveal in Explorer is only supported on Windows".to_owned())
    }
}

pub fn set_as_wallpaper(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows::Win32::UI::WindowsAndMessaging::{
            SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_SETDESKWALLPAPER,
        };

        // Windows natively accepts JPG/PNG/BMP directly; convert WebP/GIF/ICO/TIFF to a cached BMP.
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();

        let target_path = if matches!(ext.as_str(), "bmp" | "jpg" | "jpeg" | "png") {
            let canon = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
            strip_verbatim_prefix(&canon)
        } else {
            let cache_dir = std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(std::env::temp_dir)
                .join("Photac");
            let _ = std::fs::create_dir_all(&cache_dir);
            let bmp_path = cache_dir.join("wallpaper.bmp");
            let img = image::ImageReader::open(path)
                .map_err(|e| format!("Failed to open image for wallpaper: {e}"))?
                .with_guessed_format()
                .map_err(|e| format!("Failed to detect format: {e}"))?
                .decode()
                .map_err(|e| format!("Failed to decode image for wallpaper: {e}"))?;
            img.to_rgb8()
                .save(&bmp_path)
                .map_err(|e| format!("Failed to save wallpaper BMP: {e}"))?;
            bmp_path
        };

        let wide: Vec<u16> = OsStr::new(&target_path)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        unsafe {
            SystemParametersInfoW(
                SPI_SETDESKWALLPAPER,
                0,
                Some(wide.as_ptr() as *mut _),
                SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
            )
            .map_err(|e| format!("SystemParametersInfoW failed: {e}"))?;
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("Set as Wallpaper is only supported on Windows".to_owned())
    }
}

/// Invokes the native Windows Print Pictures dialog for `path`.
pub fn print_image(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let canon = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let cleaned = strip_verbatim_prefix(&canon);

        let verb: Vec<u16> = OsStr::new("print")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let file: Vec<u16> = OsStr::new(&cleaned)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        let res = unsafe {
            ShellExecuteW(
                None,
                PCWSTR(verb.as_ptr()),
                PCWSTR(file.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        if (res.0 as isize) <= 32 {
            return Err(format!(
                "Windows Print dialog failed (code {})",
                res.0 as isize
            ));
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("Print Pictures is only supported on Windows".to_owned())
    }
}

#[cfg(windows)]
fn strip_verbatim_prefix(path: &Path) -> PathBuf {
    let s = path.to_string_lossy();
    if let Some(stripped) = s.strip_prefix(r"\\?\") {
        PathBuf::from(stripped)
    } else {
        path.to_path_buf()
    }
}

/// Checks whether Photac is currently registered in HKCU RegisteredApplications.
pub fn is_registered_default_viewer() -> bool {
    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::System::Registry::{
            RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
        };

        let subkey: Vec<u16> = OsStr::new(r"Software\RegisteredApplications")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let val_name: Vec<u16> = OsStr::new("Photac")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        unsafe {
            let mut hkey = HKEY::default();
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                Some(0),
                KEY_READ,
                &mut hkey,
            )
            .is_err()
            {
                return false;
            }
            let exists =
                RegQueryValueExW(hkey, PCWSTR(val_name.as_ptr()), None, None, None, None).is_ok();
            let _ = RegCloseKey(hkey);
            exists
        }
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Registers the running Photac `.exe` in HKCU (no admin required) for Windows "Open with"
/// and Default Apps, refreshes shell associations, and opens Windows Default Apps settings.
pub fn register_as_default_photo_viewer() -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::System::Registry::{
            RegCloseKey, RegCreateKeyW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, REG_DWORD, REG_SZ,
        };
        use windows::Win32::UI::Shell::{
            SHChangeNotify, ShellExecuteW, SHCNE_ASSOCCHANGED, SHCNF_IDLIST,
        };
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let exe = std::env::current_exe()
            .map_err(|e| format!("Failed to locate current executable: {e}"))?;
        let exe_clean = strip_verbatim_prefix(&exe);
        let exe_str = exe_clean.to_string_lossy();
        let exe_name = exe_clean
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("photac.exe");

        let open_cmd = format!("\"{exe_str}\" \"%1\"");
        let icon_val = format!("\"{exe_str}\",0");

        let to_wide = |s: &str| -> Vec<u16> {
            OsStr::new(s)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect()
        };

        let set_sz = |subkey: &str, name: Option<&str>, value: &str| -> Result<(), String> {
            let subkey_w = to_wide(subkey);
            let name_w = name.map(&to_wide);
            let val_w = to_wide(value);
            let val_bytes =
                unsafe { std::slice::from_raw_parts(val_w.as_ptr() as *const u8, val_w.len() * 2) };

            unsafe {
                let mut hkey = HKEY::default();
                RegCreateKeyW(HKEY_CURRENT_USER, PCWSTR(subkey_w.as_ptr()), &mut hkey)
                    .ok()
                    .map_err(|e| format!("Registry create failed ({subkey}): {e}"))?;

                let name_ptr = name_w
                    .as_ref()
                    .map(|w| PCWSTR(w.as_ptr()))
                    .unwrap_or(PCWSTR::null());

                let res = RegSetValueExW(hkey, name_ptr, Some(0), REG_SZ, Some(val_bytes))
                    .ok()
                    .map_err(|e| format!("Registry write failed ({subkey}): {e}"));
                let _ = RegCloseKey(hkey);
                res
            }
        };

        let set_dword = |subkey: &str, name: &str, value: u32| -> Result<(), String> {
            let subkey_w = to_wide(subkey);
            let name_w = to_wide(name);
            let bytes = value.to_le_bytes();

            unsafe {
                let mut hkey = HKEY::default();
                RegCreateKeyW(HKEY_CURRENT_USER, PCWSTR(subkey_w.as_ptr()), &mut hkey)
                    .ok()
                    .map_err(|e| format!("Registry create failed ({subkey}): {e}"))?;

                let res = RegSetValueExW(
                    hkey,
                    PCWSTR(name_w.as_ptr()),
                    Some(0),
                    REG_DWORD,
                    Some(&bytes),
                )
                .ok()
                .map_err(|e| format!("Registry write failed ({subkey}): {e}"));
                let _ = RegCloseKey(hkey);
                res
            }
        };

        let extensions = [
            ".png", ".jpg", ".jpeg", ".webp", ".gif", ".bmp", ".tif", ".tiff", ".ico",
        ];
        let prog_id = "Photac.Image";

        // 1. ProgID
        set_sz(
            &format!(r"Software\Classes\{prog_id}"),
            None,
            "Photac Image",
        )?;
        set_sz(
            &format!(r"Software\Classes\{prog_id}\DefaultIcon"),
            None,
            &icon_val,
        )?;
        set_sz(
            &format!(r"Software\Classes\{prog_id}\shell\open\command"),
            None,
            &open_cmd,
        )?;

        // 2. Applications\<exe> for "Open with"
        let app_key = format!(r"Software\Classes\Applications\{exe_name}");
        set_sz(&app_key, Some("FriendlyAppName"), "Photac")?;
        set_sz(&format!(r"{app_key}\DefaultIcon"), None, &icon_val)?;
        set_sz(&format!(r"{app_key}\shell\open\command"), None, &open_cmd)?;

        // 3. Capabilities for Windows Default Apps
        let cap_key = r"Software\Photac\Capabilities";
        set_sz(cap_key, Some("ApplicationName"), "Photac")?;
        set_sz(
            cap_key,
            Some("ApplicationDescription"),
            "Lightweight cozy Windows Photo Viewer for cat lovers",
        )?;

        for ext in extensions {
            set_sz(&format!(r"{app_key}\SupportedTypes"), Some(ext), "")?;
            set_sz(&format!(r"{cap_key}\FileAssociations"), Some(ext), prog_id)?;
        }

        set_sz(r"Software\RegisteredApplications", Some("Photac"), cap_key)?;

        // 4. Register in Control Panel -> Programs and Features (HKCU Uninstall, no admin)
        let uninstall_key = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Photac";
        let install_dir = exe_clean
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let uninstall_cmd = format!("\"{exe_str}\" --uninstall");
        let size_kb = std::fs::metadata(&exe_clean)
            .map(|m| ((m.len() / 1024).max(1)) as u32)
            .unwrap_or(2048);

        set_sz(uninstall_key, Some("DisplayName"), "Photac")?;
        set_sz(
            uninstall_key,
            Some("DisplayVersion"),
            env!("CARGO_PKG_VERSION"),
        )?;
        set_sz(uninstall_key, Some("Publisher"), "fuukyun")?;
        set_sz(uninstall_key, Some("DisplayIcon"), &icon_val)?;
        set_sz(uninstall_key, Some("InstallLocation"), &install_dir)?;
        set_sz(uninstall_key, Some("UninstallString"), &uninstall_cmd)?;
        set_sz(
            uninstall_key,
            Some("URLInfoAbout"),
            "https://github.com/fuukyun/Photac",
        )?;
        set_dword(uninstall_key, "EstimatedSize", size_kb)?;
        set_dword(uninstall_key, "NoModify", 1)?;
        set_dword(uninstall_key, "NoRepair", 1)?;

        // Notify Windows Explorer to refresh associations & icons
        unsafe {
            SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
        }

        // Open Windows Default Apps Settings so user can pick Photac immediately
        let verb_w = to_wide("open");
        let uri_w = to_wide("ms-settings:defaultapps");
        unsafe {
            ShellExecuteW(
                None,
                PCWSTR(verb_w.as_ptr()),
                PCWSTR(uri_w.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
        }

        Ok(())
    }
    #[cfg(not(windows))]
    {
        Err("Registering as Default Photo Viewer is only supported on Windows".to_owned())
    }
}

/// Removes Photac's HKCU file associations and Control Panel Uninstall entry.
pub fn unregister_photac() -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::System::Registry::{
            RegCloseKey, RegDeleteTreeW, RegDeleteValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER,
            KEY_SET_VALUE,
        };
        use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
        use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, MB_OK};

        let to_wide = |s: &str| -> Vec<u16> {
            OsStr::new(s)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect()
        };

        let exe_name = std::env::current_exe()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "photac.exe".to_owned());

        let app_key = format!(r"Software\Classes\Applications\{exe_name}");
        for subkey in [
            r"Software\Classes\Photac.Image",
            &app_key,
            r"Software\Classes\Applications\photac.exe",
            r"Software\Photac",
            r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Photac",
        ] {
            let subkey_w = to_wide(subkey);
            unsafe {
                let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(subkey_w.as_ptr()));
            }
        }

        let reg_apps_w = to_wide(r"Software\RegisteredApplications");
        let val_w = to_wide("Photac");
        unsafe {
            let mut hkey = HKEY::default();
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(reg_apps_w.as_ptr()),
                Some(0),
                KEY_SET_VALUE,
                &mut hkey,
            )
            .is_ok()
            {
                let _ = RegDeleteValueW(hkey, PCWSTR(val_w.as_ptr()));
                let _ = RegCloseKey(hkey);
            }

            SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);

            let title = to_wide("Photac Uninstalled");
            let msg = to_wide(
                "Photac has been unregistered from Windows Programs and file associations.\n\nYou can now delete photac.exe if you no longer need it.",
            );
            MessageBoxW(
                None,
                PCWSTR(msg.as_ptr()),
                PCWSTR(title.as_ptr()),
                MB_OK | MB_ICONINFORMATION,
            );
        }

        Ok(())
    }
    #[cfg(not(windows))]
    {
        Err("Unregistering is only supported on Windows".to_owned())
    }
}
