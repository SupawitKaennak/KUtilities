//! Extract the icon of the actual, identity-checked process executable.
#[tauri::command]
pub(crate) async fn process_icon(pid:u32, creation_time:String)->Option<String>{
    tauri::async_runtime::spawn_blocking(move || icon_for_process(pid,&creation_time)).await.ok().flatten()
}
fn icon_for_process(pid:u32,creation_time:&str)->Option<String>{
    let path=kutilities_system_monitor::boost::executable_path(pid,creation_time).ok()?;
    platform::icon_data_url(&path)
}

#[cfg(windows)]
mod platform {
    use std::{ffi::c_void,os::windows::ffi::OsStrExt,path::Path,ptr};
    use base64::{engine::general_purpose::STANDARD,Engine};
    use image::ImageEncoder;
    use windows_sys::Win32::{
        Graphics::Gdi::{BITMAP,BITMAPINFO,BITMAPINFOHEADER,RGBQUAD,BI_RGB,DIB_RGB_COLORS,CreateCompatibleDC,DeleteDC,DeleteObject,GetDIBits,GetObjectW,HBITMAP,HDC},
        UI::{Shell::{SHGetFileInfoW,SHFILEINFOW,SHGFI_ICON,SHGFI_SMALLICON},WindowsAndMessaging::{GetIconInfo,DestroyIcon,ICONINFO,HICON}},
        System::Com::{CoInitializeEx,CoUninitialize,COINIT_APARTMENTTHREADED},
    };
    struct Icon(HICON);impl Drop for Icon{fn drop(&mut self){unsafe{DestroyIcon(self.0);}}}
    struct Bitmap(HBITMAP);impl Drop for Bitmap{fn drop(&mut self){if !self.0.is_null(){unsafe{DeleteObject(self.0);}}}}
    struct Dc(HDC);impl Drop for Dc{fn drop(&mut self){unsafe{DeleteDC(self.0);}}}
    struct Com(bool);impl Drop for Com{fn drop(&mut self){if self.0{unsafe{CoUninitialize();}}}}
    #[repr(C)] struct MonoInfo { header:BITMAPINFOHEADER, colors:[RGBQUAD;2] }
    pub fn icon_data_url(path:&Path)->Option<String>{unsafe{
        let _com=Com(CoInitializeEx(ptr::null(),COINIT_APARTMENTTHREADED as u32)>=0);
        let wide:Vec<u16>=path.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut file=SHFILEINFOW::default();
        if SHGetFileInfoW(wide.as_ptr(),0,&mut file,std::mem::size_of::<SHFILEINFOW>() as u32,SHGFI_ICON|SHGFI_SMALLICON)==0||file.hIcon.is_null(){return None}
        let icon=Icon(file.hIcon);let mut info=ICONINFO::default();
        if GetIconInfo(icon.0,&mut info)==0{return None}
        let color=Bitmap(info.hbmColor);let mask=Bitmap(info.hbmMask);
        if color.0.is_null(){return None}
        let mut dimensions=BITMAP::default();
        if GetObjectW(color.0,std::mem::size_of::<BITMAP>() as i32,(&mut dimensions as *mut BITMAP).cast())==0{return None}
        let width=dimensions.bmWidth;let height=dimensions.bmHeight.abs();
        if !(1..=256).contains(&width)||!(1..=256).contains(&height){return None}
        let dc=Dc(CreateCompatibleDC(ptr::null_mut()));if dc.0.is_null(){return None}
        let mut bmi=BITMAPINFO::default();bmi.bmiHeader=BITMAPINFOHEADER{biSize:std::mem::size_of::<BITMAPINFOHEADER>() as u32,biWidth:width,biHeight:-height,biPlanes:1,biBitCount:32,biCompression:BI_RGB,..Default::default()};
        let mut pixels=vec![0u8;(width*height*4) as usize];
        if GetDIBits(dc.0,color.0,0,height as u32,pixels.as_mut_ptr().cast::<c_void>(),&mut bmi,DIB_RGB_COLORS)!=height{return None}
        if pixels.chunks_exact(4).all(|p|p[3]==0){
            if mask.0.is_null(){return None}
            let mut mono=MonoInfo{header:BITMAPINFOHEADER{biSize:std::mem::size_of::<BITMAPINFOHEADER>() as u32,biWidth:width,biHeight:-height,biPlanes:1,biBitCount:1,biCompression:BI_RGB,..Default::default()},colors:[RGBQUAD::default();2]};
            let stride=((width as usize+31)/32)*4;let mut bits=vec![0u8;stride*height as usize];
            if GetDIBits(dc.0,mask.0,0,height as u32,bits.as_mut_ptr().cast(),(&mut mono as *mut MonoInfo).cast(),DIB_RGB_COLORS)!=height{return None}
            for y in 0..height as usize {for x in 0..width as usize {let transparent=bits[y*stride+x/8]&(0x80>>(x%8))!=0;pixels[(y*width as usize+x)*4+3]=if transparent{0}else{255};}}
        }
        for p in pixels.chunks_exact_mut(4){p.swap(0,2);}
        let mut png=Vec::new();image::codecs::png::PngEncoder::new(&mut png).write_image(&pixels,width as u32,height as u32,image::ExtendedColorType::Rgba8).ok()?;
        Some(format!("data:image/png;base64,{}",STANDARD.encode(png)))
    }}
}
#[cfg(not(windows))] mod platform {pub fn icon_data_url(_: &std::path::Path)->Option<String>{None}}

#[cfg(all(test,windows))]
mod tests {
    use super::{platform,icon_for_process};
    use base64::{engine::general_purpose::STANDARD,Engine};
    #[test]
    fn rejects_incorrect_process_identity(){
        let sample=kutilities_system_monitor::process_snapshot();
        let process=sample.processes.iter().find(|p|p.pid==std::process::id()).unwrap();
        let token=process.creation_time.as_deref().unwrap();
        assert!(icon_for_process(process.pid,"1").is_none());
        assert!(icon_for_process(process.pid,token).is_some());
    }
    #[test]
    fn extracts_decodable_nonempty_icon_from_system_program(){
        let root=std::env::var_os("SystemRoot").unwrap();
        let path=std::path::PathBuf::from(root).join("System32").join("notepad.exe");
        let url=platform::icon_data_url(&path).expect("Windows icon unavailable");
        let data=STANDARD.decode(url.strip_prefix("data:image/png;base64,").unwrap()).unwrap();
        let image=image::load_from_memory(&data).unwrap().to_rgba8();
        assert!(image.width()>0&&image.height()>0&&image.pixels().any(|p|p[3]>0));
    }
}
