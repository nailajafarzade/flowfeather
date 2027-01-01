//! Windows API qatı. Qeyri-Windows platformalarda stub-dır (yalnız saf məntiqi test etmək üçün).

#[derive(Debug, Clone)]
pub struct ActiveWindow {
    pub process_name: String,
    pub window_title: String,
}

#[cfg(windows)]
mod imp {
    use super::ActiveWindow;
    use tracing::warn;
    use windows::core::PWSTR;
    use windows::Win32::Foundation::{CloseHandle, BOOL, HANDLE};
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
    };

    use crate::logic::idle_ms_from_ticks;

    const UNKNOWN: &str = "unknown";

    /// Handle-ı hər çıxış yolunda bağlayan RAII qoruyucu.
    struct HandleGuard(HANDLE);

    impl Drop for HandleGuard {
        fn drop(&mut self) {
            // SAFETY: handle OpenProcess ilə alınıb və yalnız bir dəfə bağlanır.
            if let Err(e) = unsafe { CloseHandle(self.0) } {
                warn!("CloseHandle failed: {e}");
            }
        }
    }

    /// BOOL və Result<()> qaytaran API-ləri eyni cür yoxlamaq üçün.
    trait CallOk {
        fn call_ok(&self) -> bool;
    }
    impl CallOk for BOOL {
        fn call_ok(&self) -> bool {
            self.as_bool()
        }
    }
    impl<T> CallOk for windows::core::Result<T> {
        fn call_ok(&self) -> bool {
            self.is_ok()
        }
    }

    /// Aktiv pəncərə yoxdursa (null HWND) None qaytarır.
    pub fn get_active_window() -> Option<ActiveWindow> {
        // SAFETY: bütün çağırışlar etibarlı arqumentlərlə aparılır.
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_invalid() {
                return None;
            }

            let window_title = read_title(hwnd);

            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let process_name = if pid == 0 {
                UNKNOWN.to_string()
            } else {
                read_process_name(pid).unwrap_or_else(|| UNKNOWN.to_string())
            };

            Some(ActiveWindow {
                process_name,
                window_title,
            })
        }
    }

    unsafe fn read_title(hwnd: windows::Win32::Foundation::HWND) -> String {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; len as usize + 1];
        let copied = GetWindowTextW(hwnd, &mut buf);
        if copied <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..copied as usize])
    }

    unsafe fn read_process_name(pid: u32) -> Option<String> {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let _guard = HandleGuard(handle);

        let mut buf = vec![0u16; 4096];
        let mut size: u32 = buf.len() as u32;
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        )
        .ok()?;

        let full = String::from_utf16_lossy(&buf[..size as usize]);
        let name = full.rsplit(['\\', '/']).next().unwrap_or("");
        if name.is_empty() {
            None
        } else {
            Some(name.to_string())
        }
    }

    /// Son girişdən keçən müddət (ms). Oxuna bilmirsə None.
    pub fn get_idle_duration_ms() -> Option<u64> {
        let mut info = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        // SAFETY: info düzgün başlanğıc olunub, cbSize doldurulub.
        let ok = unsafe { GetLastInputInfo(&mut info) }.call_ok();
        if !ok {
            return None;
        }
        // SAFETY: arqumentsiz təhlükəsiz sistem çağırışı.
        let now_tick = unsafe { GetTickCount() };
        Some(idle_ms_from_ticks(now_tick, info.dwTime))
    }
}

#[cfg(windows)]
pub use imp::{get_active_window, get_idle_duration_ms};

#[cfg(not(windows))]
pub fn get_active_window() -> Option<ActiveWindow> {
    None
}

#[cfg(not(windows))]
pub fn get_idle_duration_ms() -> Option<u64> {
    None
}

/// Öndəki pəncərəni kiçildir (yalnız Windows).
pub fn minimize_foreground() {
    #[cfg(windows)]
    {
        use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, ShowWindow, SW_MINIMIZE};
        // SAFETY: null HWND yoxlanılır; ShowWindow yalnız pəncərəni kiçildir.
        unsafe {
            let hwnd = GetForegroundWindow();
            if !hwnd.is_invalid() {
                let _ = ShowWindow(hwnd, SW_MINIMIZE);
            }
        }
    }
}
