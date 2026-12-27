//! Windows engine counters are matched to a unique NVIDIA DXGI adapter by LUID.
//! Ambiguous adapters and unavailable counters stay absent rather than becoming zero.
#[cfg(windows)]
mod windows_impl {
    use std::{collections::HashMap, ptr};
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
    use windows_sys::Win32::System::Performance::{PdhOpenQueryW,PdhAddEnglishCounterW,PdhCollectQueryData,PdhGetFormattedCounterArrayW,PdhCloseQuery,PDH_HQUERY,PDH_HCOUNTER,PDH_FMT_DOUBLE,PDH_FMT_COUNTERVALUE_ITEM_W};
    const MORE_DATA:u32=0x800007d2;
    pub struct EngineQuery { query:PDH_HQUERY, counter:PDH_HCOUNTER, shared:PDH_HCOUNTER, luid:String }
    impl EngineQuery {
        pub fn start()->Option<Self> {
            let luid=nvidia_luid()?;
            unsafe {
                let mut query=ptr::null_mut();
                if PdhOpenQueryW(ptr::null(),0,&mut query)!=0 { return None; }
                let mut counter=ptr::null_mut();
                let path:Vec<u16>=r"\GPU Engine(*)\Utilization Percentage".encode_utf16().chain(Some(0)).collect();
                if PdhAddEnglishCounterW(query,path.as_ptr(),0,&mut counter)!=0 { PdhCloseQuery(query);return None; }
                let mut shared=ptr::null_mut();
                let shared_path:Vec<u16>=r"\GPU Adapter Memory(*)\Shared Usage".encode_utf16().chain(Some(0)).collect();
                if PdhAddEnglishCounterW(query,shared_path.as_ptr(),0,&mut shared)!=0 { shared=ptr::null_mut(); }
                if PdhCollectQueryData(query)!=0 { PdhCloseQuery(query);return None; }
                Some(Self{query,counter,shared,luid})
            }
        }
        pub fn read(self)->Option<(Option<f64>,Option<f64>,Option<u64>)> {
            unsafe {
                if PdhCollectQueryData(self.query)!=0 {return None}
                let mut bytes=0u32;let mut count=0u32;
                if PdhGetFormattedCounterArrayW(self.counter,PDH_FMT_DOUBLE,&mut bytes,&mut count,ptr::null_mut())!=MORE_DATA || bytes==0 || bytes>16*1024*1024 {return None}
                let mut buffer=vec![0usize;(bytes as usize+std::mem::size_of::<usize>()-1)/std::mem::size_of::<usize>()];
                let data=buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
                if PdhGetFormattedCounterArrayW(self.counter,PDH_FMT_DOUBLE,&mut bytes,&mut count,data)!=0{return None}
                let items=std::slice::from_raw_parts(data,count as usize);
                let mut engines:HashMap<(String,String),f64>=HashMap::new();
                for item in items {
                    if item.szName.is_null() || item.FmtValue.CStatus>1 {continue}
                    let mut len=0;while len<1024 && *item.szName.add(len)!=0 {len+=1}
                    if len==1024 {continue}
                    let name=String::from_utf16_lossy(std::slice::from_raw_parts(item.szName,len));
                    if !name.to_ascii_lowercase().contains(&self.luid) {continue}
                    let Some((prefix,kind))=name.rsplit_once("_engtype_") else {continue};
                    if kind!="3D" && kind!="Copy" {continue}
                    let Some((_,id))=prefix.rsplit_once("_eng_") else {continue};
                    let v=item.FmtValue.Anonymous.doubleValue;
                    if v.is_finite() && v>=0.0 {*engines.entry((kind.into(),id.into())).or_default()+=v;}
                }
                let maximum=|kind:&str| engines.iter().filter(|((k,_),_)|k==kind).map(|(_,v)|v.clamp(0.0,100.0)).reduce(f64::max);
                let shared = if self.shared.is_null() { None } else { read_shared(self.shared,&self.luid) };
                Some((maximum("3D"),maximum("Copy"),shared))
            }
        }
    }
    impl Drop for EngineQuery {fn drop(&mut self){unsafe{PdhCloseQuery(self.query);}}}
    unsafe fn read_shared(counter:PDH_HCOUNTER,luid:&str)->Option<u64> {
        // SAFETY: The caller provides a live PDH counter; returned pointers belong to the initialized buffer.
        unsafe {
        let mut bytes=0;let mut count=0;
        if PdhGetFormattedCounterArrayW(counter,PDH_FMT_DOUBLE,&mut bytes,&mut count,ptr::null_mut())!=MORE_DATA || bytes==0 || bytes>16*1024*1024 {return None}
        let mut buffer=vec![0usize;(bytes as usize+std::mem::size_of::<usize>()-1)/std::mem::size_of::<usize>()];
        let data=buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        if PdhGetFormattedCounterArrayW(counter,PDH_FMT_DOUBLE,&mut bytes,&mut count,data)!=0 {return None}
        let mut total=0f64;let mut found=false;
        for item in std::slice::from_raw_parts(data,count as usize) {
            if item.szName.is_null()||item.FmtValue.CStatus>1 {continue}
            let mut len=0;while len<1024 && *item.szName.add(len)!=0 {len+=1} if len==1024 {continue}
            let name=String::from_utf16_lossy(std::slice::from_raw_parts(item.szName,len)).to_ascii_lowercase();
            let v=item.FmtValue.Anonymous.doubleValue;
            if name.contains(luid)&&v.is_finite()&&v>=0.0 {total+=v;found=true;}
        }
        if found {Some(total as u64)} else {None}
        }
    }
    pub fn shared_memory_total()->Option<u64> {
        unsafe {
            let factory:IDXGIFactory1=CreateDXGIFactory1().ok()?;
            let mut matches=Vec::new();let mut index=0;
            while let Ok(adapter)=factory.EnumAdapters1(index) {
                let desc=adapter.GetDesc1().ok()?;
                if desc.VendorId==0x10de {matches.push(desc.SharedSystemMemory as u64);}
                index+=1;
            }
            if matches.len()==1 {matches.pop()} else {None}
        }
    }
    fn nvidia_luid()->Option<String>{
        unsafe {
            let factory:IDXGIFactory1=CreateDXGIFactory1().ok()?;
            let mut matches=Vec::new();let mut index=0;
            while let Ok(adapter)=factory.EnumAdapters1(index) {
                let desc=adapter.GetDesc1().ok()?;
                if desc.VendorId==0x10de {matches.push(desc.AdapterLuid);}
                index+=1;
            }
            if matches.len()!=1 {return None}
            let l=matches[0];Some(format!("luid_0x{:08x}_0x{:08x}",l.HighPart as u32,l.LowPart))
        }
    }
}
#[cfg(windows)] pub use windows_impl::{EngineQuery,shared_memory_total};
#[cfg(not(windows))] pub fn shared_memory_total()->Option<u64>{None}
#[cfg(not(windows))] pub struct EngineQuery;
#[cfg(not(windows))] impl EngineQuery { pub fn start()->Option<Self>{None} pub fn read(self)->Option<(Option<f64>,Option<f64>,Option<u64>)>{None} }
