//! Small executable icons, read only after validating the process identity.
#[derive(Clone)]
pub struct ProcessIcon {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}
impl std::fmt::Debug for ProcessIcon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProcessIcon")
            .field("width", &self.width)
            .field("height", &self.height)
            .finish_non_exhaustive()
    }
}
/// The creation token prevents a recycled PID from returning another program's icon.
pub fn for_process(pid: u32, token: &str) -> Option<(std::path::PathBuf, ProcessIcon)> {
    let path = crate::boost::executable_path(pid, token).ok()?;
    let image = platform::icon(&path)?;
    Some((path, image))
}
#[cfg(windows)]
mod platform {
    use super::ProcessIcon;
    use std::{ffi::c_void, os::windows::ffi::OsStrExt, path::Path, ptr};
    use windows_sys::Win32::{
        Graphics::Gdi::{
            BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS,
            DeleteDC, DeleteObject, GetDIBits, GetObjectW, HBITMAP, HDC, RGBQUAD,
        },
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
        UI::{
            Shell::{SHFILEINFOW, SHGFI_ICON, SHGFI_SMALLICON, SHGetFileInfoW},
            WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO},
        },
    };
    struct Icon(HICON);
    impl Drop for Icon {
        fn drop(&mut self) {
            unsafe {
                DestroyIcon(self.0);
            }
        }
    }
    struct Bitmap(HBITMAP);
    impl Drop for Bitmap {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    DeleteObject(self.0);
                }
            }
        }
    }
    struct Dc(HDC);
    impl Drop for Dc {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    DeleteDC(self.0);
                }
            }
        }
    }
    struct Com(bool);
    impl Drop for Com {
        fn drop(&mut self) {
            if self.0 {
                unsafe {
                    CoUninitialize();
                }
            }
        }
    }
    #[repr(C)]
    struct MonoInfo {
        header: BITMAPINFOHEADER,
        colors: [RGBQUAD; 2],
    }
    pub fn icon(path: &Path) -> Option<ProcessIcon> {
        unsafe {
            let _com = Com(CoInitializeEx(ptr::null(), COINIT_APARTMENTTHREADED as u32) >= 0);
            let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
            let mut file = SHFILEINFOW::default();
            if SHGetFileInfoW(
                wide.as_ptr(),
                0,
                &mut file,
                std::mem::size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_SMALLICON,
            ) == 0
                || file.hIcon.is_null()
            {
                return None;
            }
            let icon = Icon(file.hIcon);
            let mut info = ICONINFO::default();
            if GetIconInfo(icon.0, &mut info) == 0 {
                return None;
            }
            let color = Bitmap(info.hbmColor);
            let mask = Bitmap(info.hbmMask);
            if color.0.is_null() {
                return None;
            }
            let mut dim = BITMAP::default();
            if GetObjectW(
                color.0,
                std::mem::size_of::<BITMAP>() as i32,
                (&mut dim as *mut BITMAP).cast(),
            ) == 0
            {
                return None;
            }
            let width = dim.bmWidth;
            let height = dim.bmHeight.checked_abs()?;
            if !(1..=256).contains(&width) || !(1..=256).contains(&height) {
                return None;
            }
            let dc = Dc(CreateCompatibleDC(ptr::null_mut()));
            if dc.0.is_null() {
                return None;
            }
            let mut bmi = BITMAPINFO::default();
            bmi.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            };
            let mut pixels = vec![0u8; (width * height * 4) as usize];
            if GetDIBits(
                dc.0,
                color.0,
                0,
                height as u32,
                pixels.as_mut_ptr().cast::<c_void>(),
                &mut bmi,
                DIB_RGB_COLORS,
            ) != height
            {
                return None;
            }
            if pixels.chunks_exact(4).all(|p| p[3] == 0) {
                if mask.0.is_null() {
                    return None;
                }
                let mut mono = MonoInfo {
                    header: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: width,
                        biHeight: -height,
                        biPlanes: 1,
                        biBitCount: 1,
                        biCompression: BI_RGB,
                        ..Default::default()
                    },
                    colors: [RGBQUAD::default(); 2],
                };
                let stride = ((width as usize + 31) / 32) * 4;
                let mut bits = vec![0u8; stride * height as usize];
                if GetDIBits(
                    dc.0,
                    mask.0,
                    0,
                    height as u32,
                    bits.as_mut_ptr().cast(),
                    (&mut mono as *mut MonoInfo).cast(),
                    DIB_RGB_COLORS,
                ) != height
                {
                    return None;
                }
                for y in 0..height as usize {
                    for x in 0..width as usize {
                        let transparent = bits[y * stride + x / 8] & (0x80 >> (x % 8)) != 0;
                        pixels[(y * width as usize + x) * 4 + 3] =
                            if transparent { 0 } else { 255 };
                    }
                }
            }
            for p in pixels.chunks_exact_mut(4) {
                p.swap(0, 2);
            }
            Some(ProcessIcon {
                width: width as u32,
                height: height as u32,
                rgba: pixels,
            })
        }
    }
    #[cfg(test)]
    mod tests {
        #[test]
        fn reads_a_system_executable_icon() {
            let Some(root) = std::env::var_os("SystemRoot") else {
                return;
            };
            let path = std::path::PathBuf::from(root)
                .join("System32")
                .join("notepad.exe");
            if !path.exists() {
                return;
            }
            let icon = super::icon(&path).expect("Windows icon unavailable");
            assert_eq!(icon.rgba.len(), (icon.width * icon.height * 4) as usize);
            assert!(icon.rgba.chunks_exact(4).any(|p| p[3] > 0));
        }
    }
}
#[cfg(not(windows))]
mod platform {
    pub fn icon(_: &std::path::Path) -> Option<super::ProcessIcon> {
        None
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn rejects_invalid_identity() {
        assert!(super::for_process(std::process::id(), "invalid").is_none());
    }
}
