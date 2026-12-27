//! Physical disk performance counters, sampled over the same interval as CPU/network.
use serde::Serialize;
#[derive(Serialize, Debug)]
pub struct DiskPerformance {
    pub id: String, pub volumes: Vec<String>,
    pub active_percent: Option<f64>, pub read_bytes_per_second: Option<f64>,
    pub write_bytes_per_second: Option<f64>, pub response_time_ms: Option<f64>,
}
#[cfg(windows)]
mod platform {
    use super::DiskPerformance;
    use std::{collections::{BTreeMap,HashMap},ptr};
    use windows_sys::Win32::System::Performance::{PdhOpenQueryW,PdhAddEnglishCounterW,PdhCollectQueryData,PdhGetFormattedCounterArrayW,PdhCloseQuery,PDH_HQUERY,PDH_HCOUNTER,PDH_FMT_DOUBLE,PDH_FMT_COUNTERVALUE_ITEM_W};
    const MORE_DATA:u32=0x800007d2;
    pub struct Query { query:PDH_HQUERY, counters:[PDH_HCOUNTER;4] }
    impl Query {
        pub fn start()->Option<Self>{unsafe{
            let mut query=ptr::null_mut();if PdhOpenQueryW(ptr::null(),0,&mut query)!=0{return None}
            let mut counters=[ptr::null_mut();4];
            for (i,name) in ["% Idle Time","Disk Read Bytes/sec","Disk Write Bytes/sec","Avg. Disk sec/Transfer"].iter().enumerate(){
                let path:Vec<u16>=format!(r"\PhysicalDisk(*)\{name}").encode_utf16().chain(Some(0)).collect();
                if PdhAddEnglishCounterW(query,path.as_ptr(),0,&mut counters[i])!=0 {counters[i]=ptr::null_mut();}
            }
            if counters.iter().all(|c|c.is_null())||PdhCollectQueryData(query)!=0 {PdhCloseQuery(query);return None}
            Some(Self{query,counters})
        }}
        pub fn read(self)->Vec<DiskPerformance>{unsafe{
            if PdhCollectQueryData(self.query)!=0{return vec![]}
            let readings:Vec<_>=self.counters.iter().map(|&c|read_counter(c)).collect();
            let mut disks:BTreeMap<String,DiskPerformance>=BTreeMap::new();
            for map in &readings {for name in map.keys(){
                if name.eq_ignore_ascii_case("_total") {continue}
                disks.entry(name.clone()).or_insert_with(||DiskPerformance{id:name.clone(),volumes:volumes(name),active_percent:None,read_bytes_per_second:None,write_bytes_per_second:None,response_time_ms:None});
            }}
            for (name,disk) in &mut disks {
                disk.active_percent=readings[0].get(name).map(|v|(100.0-v).clamp(0.0,100.0));
                disk.read_bytes_per_second=readings[1].get(name).copied();disk.write_bytes_per_second=readings[2].get(name).copied();
                disk.response_time_ms=readings[3].get(name).map(|v|v*1000.0);
            }
            disks.into_values().collect()
        }}
    }
    impl Drop for Query {fn drop(&mut self){unsafe{PdhCloseQuery(self.query);}}}
    unsafe fn read_counter(counter:PDH_HCOUNTER)->HashMap<String,f64>{
        // SAFETY: The caller provides a live PDH counter; returned pointers belong to the initialized buffer.
        unsafe {
        let mut result=HashMap::new();if counter.is_null(){return result}
        let mut bytes=0;let mut count=0;
        if PdhGetFormattedCounterArrayW(counter,PDH_FMT_DOUBLE,&mut bytes,&mut count,ptr::null_mut())!=MORE_DATA||bytes==0||bytes>16*1024*1024{return result}
        let mut buffer=vec![0usize;(bytes as usize+std::mem::size_of::<usize>()-1)/std::mem::size_of::<usize>()];
        let items=buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        if PdhGetFormattedCounterArrayW(counter,PDH_FMT_DOUBLE,&mut bytes,&mut count,items)!=0{return result}
        for item in std::slice::from_raw_parts(items,count as usize){
            if item.szName.is_null()||item.FmtValue.CStatus>1 {continue}
            let mut len=0;while len<1024&&*item.szName.add(len)!=0{len+=1}if len==1024 {continue}
            let value=item.FmtValue.Anonymous.doubleValue;
            if value.is_finite()&&value>=0.0 {result.insert(String::from_utf16_lossy(std::slice::from_raw_parts(item.szName,len)),value);}
        }
        result
        }
    }
    fn volumes(name:&str)->Vec<String>{name.split_whitespace().filter(|s|s.len()==2&&s.as_bytes()[0].is_ascii_alphabetic()&&s.ends_with(':')).map(|s|format!("{}\\",s.to_ascii_uppercase())).collect()}
    #[cfg(test)] mod tests {#[test]fn extracts_only_drive_letters(){assert_eq!(super::volumes("0 D: E: F:"),vec!["D:\\","E:\\","F:\\"]);assert!(super::volumes("1").is_empty());}}
}
#[cfg(windows)] pub use platform::Query;
#[cfg(not(windows))] pub struct Query;
#[cfg(not(windows))] impl Query {pub fn start()->Option<Self>{None} pub fn read(self)->Vec<DiskPerformance>{vec![]}}
