//! Strict drive-root availability checks shared by Windows disk services.
#[cfg(windows)]
pub(crate) fn available(root: &str) -> bool {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = std::ffi::OsStr::new(root)
        .encode_wide()
        .chain(Some(0))
        .collect();
    matches!(
        unsafe { windows_sys::Win32::Storage::FileSystem::GetDriveTypeW(wide.as_ptr()) },
        2..=6
    )
}
#[cfg(not(windows))]
pub(crate) fn available(_: &str) -> bool {
    false
}
