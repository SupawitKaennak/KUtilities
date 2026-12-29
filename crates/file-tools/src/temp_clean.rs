use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::{SystemTime, UNIX_EPOCH},
};
const PAGE_SIZE:usize = 200;
#[derive(Clone, Serialize)]
pub struct Item {
    pub id: usize,
    pub path: String,
    pub size: u64,
    pub modified_ms: u64,
    pub status: String,
    pub error: Option<String>,
}
#[derive(Clone, Serialize)]
pub struct FolderItem {
    pub id:usize, pub path:String, pub files:usize, pub size:u64, pub status:String, pub error:Option<String>,
}
#[derive(Clone,Serialize)]
#[serde(tag="kind",rename_all="lowercase")]
pub enum CleanupEntry {
    File { #[serde(flatten)] item:Item },
    Folder { #[serde(flatten)] item:FolderItem },
}
enum EntryRef { File(usize), Folder(usize) }
#[derive(Serialize)]
pub struct FolderPage { pub items:Vec<FolderItem>, pub total:usize, pub generation:u64 }
#[derive(Clone)]
struct FolderRecord { item:FolderItem, path:PathBuf, parent:Option<usize>, created:Option<SystemTime>, identity:Option<(u32,u64)> }
#[derive(Clone, Serialize, Default)]
pub struct Snapshot {
    pub generation:u64,
    pub folder_revision:u64,
    pub folders_deleted:usize,
    pub folders_failed:usize,
    pub stage: String,
    pub root: String,
    #[serde(skip_serializing)]
    pub items: Vec<Item>,
    pub entries:Vec<CleanupEntry>,
    pub entry_count:usize,
    pub skipped: u64,
    pub total: usize,
    pub ready_count: usize,
    pub ready_folders: usize,
    pub ready_bytes: u64,
    pub deleted_count: usize,
    pub deleted_bytes: u64,
    pub failed_count: usize,
    pub limited: bool,
    pub error: Option<String>,
}
#[derive(Clone)]
struct Candidate {
    path: PathBuf,
    size: u64,
    modified: SystemTime,
    created:Option<SystemTime>,
    identity:Option<(u32,u64)>,
}
#[derive(Default)]
struct Data {
    snapshot: Snapshot,
    candidates: Vec<Candidate>,
    file_parents:Vec<Option<usize>>,
    folders:Vec<FolderRecord>,
    order:Vec<EntryRef>,
    root: PathBuf,
}
struct Job {
    cancel: Arc<AtomicBool>,
    handle: JoinHandle<()>,
}
#[derive(Default)]
pub struct Manager {
    data: Arc<Mutex<Data>>,
    job: Mutex<Option<Job>>,
    generation:AtomicU64,
}
fn is_link(meta: &std::fs::Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    false
}
#[cfg(windows)]
fn identity_for_file(file:&std::fs::File)->Option<(u32,u64)>{
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{BY_HANDLE_FILE_INFORMATION,GetFileInformationByHandle};
    let mut info=BY_HANDLE_FILE_INFORMATION::default();
    if unsafe{GetFileInformationByHandle(file.as_raw_handle() as _,&mut info)}==0{return None}
    let index=((info.nFileIndexHigh as u64)<<32)|info.nFileIndexLow as u64;
    if index==0{return None}Some((info.dwVolumeSerialNumber,index))
}
#[cfg(windows)]
fn identity_for_path(path:&Path,directory:bool)->Option<(u32,u64)>{
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::{FILE_READ_ATTRIBUTES,FILE_SHARE_READ,FILE_SHARE_WRITE,FILE_SHARE_DELETE,FILE_FLAG_OPEN_REPARSE_POINT,FILE_FLAG_BACKUP_SEMANTICS};
    let file=std::fs::OpenOptions::new().access_mode(FILE_READ_ATTRIBUTES).share_mode(FILE_SHARE_READ|FILE_SHARE_WRITE|FILE_SHARE_DELETE).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT|if directory{FILE_FLAG_BACKUP_SEMANTICS}else{0}).open(path).ok()?;
    identity_for_file(&file)
}
#[cfg(not(windows))]
fn identity_for_path(_path:&Path,_directory:bool)->Option<(u32,u64)>{None}
fn temp_root() -> Result<PathBuf, String> {
    let root = std::env::var_os("TEMP")
        .map(PathBuf::from)
        .ok_or("TEMP is not configured")?;
    let meta = std::fs::symlink_metadata(&root).map_err(|e| e.to_string())?;
    if is_link(&meta) || !meta.is_dir() {
        return Err("TEMP is not a regular directory".into());
    }
    let canonical = std::fs::canonicalize(root).map_err(|e| e.to_string())?;
    if !allowed_root(&canonical) {
        return Err("TEMP must be a dedicated Temp or Tmp directory outside Downloads, Windows, and Recycle Bin".into());
    }
    Ok(canonical)
}
fn allowed_root(root: &Path) -> bool {
    if root.parent().is_none() || root.parent().is_some_and(|p| p.parent().is_none()) {
        return false;
    }
    let Some(name) = root.file_name().and_then(|s| s.to_str()) else {
        return false;
    };
    if !name.eq_ignore_ascii_case("temp") && !name.eq_ignore_ascii_case("tmp") {
        return false;
    }
    !root.components().any(|c| {
        let s = c.as_os_str().to_string_lossy();
        s.eq_ignore_ascii_case("downloads")
            || s.eq_ignore_ascii_case("$recycle.bin")
            || s.eq_ignore_ascii_case("windows")
    })
}
fn walk(root: &Path, flag: &AtomicBool, data: &Arc<Mutex<Data>>) {
    let mut stack = vec![(root.to_path_buf(),None)];
    while let Some((dir,parent)) = stack.pop() {
        if flag.load(Ordering::Acquire) {
            break;
        }
        let entries = match std::fs::read_dir(dir) {
            Ok(v) => v,
            Err(_) => {
                data.lock().unwrap().snapshot.skipped += 1;
                continue;
            }
        };
        for entry in entries {
            if flag.load(Ordering::Acquire) {
                break;
            }
            let entry = match entry {
                Ok(v) => v,
                Err(_) => {
                    data.lock().unwrap().snapshot.skipped += 1;
                    continue;
                }
            };
            let path = entry.path();
            let meta = match std::fs::symlink_metadata(&path) {
                Ok(m) => m,
                Err(_) => {
                    data.lock().unwrap().snapshot.skipped += 1;
                    continue;
                }
            };
            if is_link(&meta) {
                data.lock().unwrap().snapshot.skipped += 1;
                continue;
            }
            if meta.is_dir() {
                let identity=identity_for_path(&path,true);
                let mut d=data.lock().unwrap();
                let id=d.folders.len();
                d.folders.push(FolderRecord{item:FolderItem{id,path:path.to_string_lossy().into_owned(),files:0,size:0,status:"ready".into(),error:None},path:path.clone(),parent,created:meta.created().ok(),identity});
                d.order.push(EntryRef::Folder(id));
                d.snapshot.ready_folders += 1;
                stack.push((path,Some(id)));
                continue;
            }
            if !meta.is_file() {
                continue;
            }
            let modified = match meta.modified() {
                Ok(t) => t,
                Err(_) => { data.lock().unwrap().snapshot.skipped += 1; continue },
            };
            let size = meta.len();
            let identity=identity_for_path(&path,false);
            let mut d = data.lock().unwrap();
            let id = d.candidates.len();
            d.candidates.push(Candidate {
                path: path.clone(),
                size,
                modified,
                created:meta.created().ok(),
                identity,
            });
            d.file_parents.push(parent);
            if let Some(parent)=parent {let folder=&mut d.folders[parent].item;folder.files+=1;folder.size=folder.size.saturating_add(size);}
            d.snapshot.items.push(Item {
                id,
                path: path.to_string_lossy().into_owned(),
                size,
                modified_ms: modified
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis()
                    .min(u64::MAX as u128) as u64,
                status: "ready".into(),
                error: None,
            });
            d.order.push(EntryRef::File(id));
            d.snapshot.total += 1;
            d.snapshot.ready_count += 1;
            d.snapshot.ready_bytes = d.snapshot.ready_bytes.saturating_add(size);
        }
    }
    let mut d = data.lock().unwrap();
    for id in (0..d.folders.len()).rev(){
        if let Some(parent)=d.folders[id].parent {let size=d.folders[id].item.size;let files=d.folders[id].item.files;let p=&mut d.folders[parent].item;p.size=p.size.saturating_add(size);p.files+=files;}
    }
    d.snapshot.stage = if flag.load(Ordering::Acquire) {
        "cancelled"
    } else {
        "ready"
    }
    .into();
}
fn safe_path(root: &Path, path: &Path) -> bool {
    let Ok(relative) = path.strip_prefix(root) else {
        return false;
    };
    let mut current = root.to_path_buf();
    for part in relative.components() {
        current.push(part);
        let Ok(meta) = std::fs::symlink_metadata(&current) else {
            return false;
        };
        if is_link(&meta) {
            return false;
        }
    }
    std::fs::canonicalize(path)
        .ok()
        .is_some_and(|p| p.starts_with(root))
}
fn matches_candidate(meta:&std::fs::Metadata,item:&Candidate)->bool{
    meta.is_file() && !is_link(meta) && meta.len()==item.size && meta.modified().ok()==Some(item.modified) && item.created.is_none_or(|created|meta.created().ok()==Some(created))
}
#[cfg(windows)]
fn open_exclusive(path:&Path,directory:bool)->Result<std::fs::File,String>{
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::{Foundation::{ERROR_SHARING_VIOLATION,ERROR_LOCK_VIOLATION},Storage::FileSystem::{DELETE,FILE_READ_ATTRIBUTES,FILE_FLAG_OPEN_REPARSE_POINT,FILE_FLAG_BACKUP_SEMANTICS}};
    // An exclusive handle detects existing read/write/delete users and prevents new ones
    // from appearing between validation and deletion. Never use POSIX delete semantics.
    std::fs::OpenOptions::new().access_mode(DELETE|FILE_READ_ATTRIBUTES).share_mode(0).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT|if directory{FILE_FLAG_BACKUP_SEMANTICS}else{0}).open(path).map_err(|e|{
        match e.raw_os_error().map(|x|x as u32){Some(ERROR_SHARING_VIOLATION|ERROR_LOCK_VIOLATION)=>"File is in use".to_string(),_=>e.to_string()}
    })
}
#[cfg(windows)]
fn finish_delete(root:&Path,path:&Path,file:std::fs::File)->Result<(),String>{
    use std::os::windows::{io::AsRawHandle,ffi::OsStringExt};
    use windows_sys::Win32::{Foundation::{ERROR_INVALID_PARAMETER,ERROR_NOT_SUPPORTED,ERROR_DIR_NOT_EMPTY},Storage::FileSystem::{FILE_DISPOSITION_INFO,FILE_DISPOSITION_INFO_EX,FILE_DISPOSITION_FLAG_DELETE,FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE,FileDispositionInfo,FileDispositionInfoEx,GetFinalPathNameByHandleW,SetFileInformationByHandle}};
    if !safe_path(root,path){return Err("File or parent changed, or is a link".into())}
    let handle=file.as_raw_handle() as windows_sys::Win32::Foundation::HANDLE;
    let needed=unsafe{GetFinalPathNameByHandleW(handle,std::ptr::null_mut(),0,0)};
    if needed==0{return Err(std::io::Error::last_os_error().to_string())}
    let mut buf=vec![0u16;needed as usize+1];
    let written=unsafe{GetFinalPathNameByHandleW(handle,buf.as_mut_ptr(),buf.len() as u32,0)};
    if written==0||written as usize>=buf.len(){return Err("Unable to verify file location".into())}
    let resolved=PathBuf::from(std::ffi::OsString::from_wide(&buf[..written as usize]));
    if !resolved.starts_with(root){return Err("File or parent changed, or is a link".into())}
    let disposition=FILE_DISPOSITION_INFO_EX{Flags:FILE_DISPOSITION_FLAG_DELETE|FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE};
    let ok=unsafe{SetFileInformationByHandle(handle,FileDispositionInfoEx,(&disposition as *const FILE_DISPOSITION_INFO_EX).cast(),std::mem::size_of::<FILE_DISPOSITION_INFO_EX>() as u32)};
    if ok==0{
        let error=std::io::Error::last_os_error();
        if error.raw_os_error().map(|x|x as u32)==Some(ERROR_DIR_NOT_EMPTY){return Err("Folder contains files that could not be removed".into())}
        if !matches!(error.raw_os_error().map(|x|x as u32),Some(ERROR_INVALID_PARAMETER|ERROR_NOT_SUPPORTED)){return Err(error.to_string())}
        let fallback=FILE_DISPOSITION_INFO{DeleteFile:true};
        if unsafe{SetFileInformationByHandle(handle,FileDispositionInfo,(&fallback as *const FILE_DISPOSITION_INFO).cast(),std::mem::size_of::<FILE_DISPOSITION_INFO>() as u32)}==0{let e=std::io::Error::last_os_error();return Err(if e.raw_os_error().map(|x|x as u32)==Some(ERROR_DIR_NOT_EMPTY){"Folder contains files that could not be removed".into()}else{e.to_string()})}
    }
    drop(file);
    Ok(())
}
#[cfg(windows)]
fn delete_candidate(root:&Path,item:&Candidate)->Result<(),String>{
    if !item.path.starts_with(root){return Err("File or parent changed, or is a link".into())}
    let file=open_exclusive(&item.path,false)?;
    let meta=file.metadata().map_err(|e|e.to_string())?;
    if item.identity.is_none(){return Err("File identity unavailable; scan again".into())}
    if !matches_candidate(&meta,item)||item.identity.is_some_and(|id|identity_for_file(&file)!=Some(id)){return Err("File changed since the scan".into())}
    finish_delete(root,&item.path,file)
}
fn folder_identity(root:&Path,folder:&FolderRecord)->Result<(),String>{
    if folder.path==root||!folder.path.starts_with(root)||!safe_path(root,&folder.path){return Err("Folder or parent changed, or is a link".into())}
    let meta=std::fs::symlink_metadata(&folder.path).map_err(|e|e.to_string())?;
    if !meta.is_dir()||is_link(&meta)||(folder.created.is_none()&&folder.identity.is_none())||folder.created.is_some_and(|created|meta.created().ok()!=Some(created))||folder.identity.is_some_and(|id|identity_for_path(&folder.path,true)!=Some(id)){return Err("Folder changed since the scan".into())}
    Ok(())
}
#[cfg(windows)]
fn probe_folder(root:&Path,folder:&FolderRecord)->Result<(),String>{
    folder_identity(root,folder)?;
    let file=open_exclusive(&folder.path,true)?;let meta=file.metadata().map_err(|e|e.to_string())?;
    if folder.identity.is_none(){return Err("Folder identity unavailable; scan again".into())}
    if !meta.is_dir()||is_link(&meta)||folder.created.is_some_and(|created|meta.created().ok()!=Some(created))||folder.identity.is_some_and(|id|identity_for_file(&file)!=Some(id)){return Err("Folder changed since the scan".into())}
    Ok(())
}
#[cfg(not(windows))]
fn probe_folder(root:&Path,folder:&FolderRecord)->Result<(),String>{folder_identity(root,folder)}
#[cfg(windows)]
fn delete_folder_candidate(root:&Path,folder:&FolderRecord)->Result<(),String>{
    folder_identity(root,folder)?;
    let file=open_exclusive(&folder.path,true)?;
    let meta=file.metadata().map_err(|e|e.to_string())?;
    if folder.identity.is_none(){return Err("Folder identity unavailable; scan again".into())}
    if !meta.is_dir()||is_link(&meta)||folder.created.is_some_and(|created|meta.created().ok()!=Some(created))||folder.identity.is_some_and(|id|identity_for_file(&file)!=Some(id)){return Err("Folder changed since the scan".into())}
    finish_delete(root,&folder.path,file)
}
#[cfg(not(windows))]
fn delete_folder_candidate(root:&Path,folder:&FolderRecord)->Result<(),String>{
    folder_identity(root,folder)?;
    std::fs::remove_dir(&folder.path).map_err(|e|e.to_string())
}
#[cfg(not(windows))]
fn delete_candidate(root:&Path,item:&Candidate)->Result<(),String>{
    if !safe_path(root,&item.path){return Err("File or parent changed, or is a link".into())}
    let meta=std::fs::symlink_metadata(&item.path).map_err(|e|e.to_string())?;
    if !matches_candidate(&meta,item){return Err("File changed since the scan".into())}
    std::fs::remove_file(&item.path).map_err(|e|e.to_string())
}
fn process_file(root:&Path,id:usize,data:&Arc<Mutex<Data>>){
    let item={let d=data.lock().unwrap();d.candidates[id].clone()};
    let result=delete_candidate(root,&item);
    let mut d=data.lock().unwrap();
    d.snapshot.ready_count=d.snapshot.ready_count.saturating_sub(1);
    d.snapshot.ready_bytes=d.snapshot.ready_bytes.saturating_sub(item.size);
    match result{
        Ok(())=>{
            d.snapshot.items[id].status="deleted".into();d.snapshot.deleted_count+=1;d.snapshot.deleted_bytes=d.snapshot.deleted_bytes.saturating_add(item.size);
            let mut parent=d.file_parents[id];
            while let Some(folder)=parent {let record=&mut d.folders[folder];record.item.files=record.item.files.saturating_sub(1);record.item.size=record.item.size.saturating_sub(item.size);parent=record.parent;}
        },
        Err(e)=>{d.snapshot.items[id].status="skipped".into();d.snapshot.items[id].error=Some(e);d.snapshot.failed_count+=1;}
    }
}
impl Manager {
    pub fn snapshot(&self) -> Result<Snapshot, String> {
        self.snapshot_page(0)
    }
    pub fn snapshot_page(&self,offset:usize)->Result<Snapshot,String>{
        let d=self.data.lock().map_err(|e|e.to_string())?;
        let s=&d.snapshot;
        let entries=d.order.iter().skip(offset).take(PAGE_SIZE).map(|entry|match entry{EntryRef::File(id)=>CleanupEntry::File{item:s.items[*id].clone()},EntryRef::Folder(id)=>CleanupEntry::Folder{item:d.folders[*id].item.clone()}}).collect();
        Ok(Snapshot{generation:s.generation,folder_revision:s.folder_revision,folders_deleted:s.folders_deleted,folders_failed:s.folders_failed,stage:s.stage.clone(),root:s.root.clone(),items:s.items.iter().skip(offset).take(PAGE_SIZE).cloned().collect(),entries,entry_count:d.order.len(),skipped:s.skipped,total:s.total,ready_count:s.ready_count,ready_folders:s.ready_folders,ready_bytes:s.ready_bytes,deleted_count:s.deleted_count,deleted_bytes:s.deleted_bytes,failed_count:s.failed_count,limited:s.limited,error:s.error.clone()})
    }
    pub fn folders_page(&self,offset:usize)->Result<FolderPage,String>{
        let d=self.data.lock().map_err(|e|e.to_string())?;
        Ok(FolderPage{items:d.folders.iter().skip(offset).take(PAGE_SIZE).map(|v|v.item.clone()).collect(),total:d.folders.len(),generation:d.snapshot.generation})
    }
    fn replace_job(&self) -> Result<std::sync::MutexGuard<'_, Option<Job>>, String> {
        let mut job = self.job.lock().map_err(|e| e.to_string())?;
        if job.as_ref().is_some_and(|j| !j.handle.is_finished()) {
            return Err("Another cleanup operation is running".into());
        }
        if let Some(old) = job.take() {
            old.handle
                .join()
                .map_err(|_| "Cleanup worker failed".to_string())?;
        }
        Ok(job)
    }
    pub fn scan(&self) -> Result<(), String> {
        let mut job = self.replace_job()?;
        let root = temp_root()?;
        {
            let mut d = self.data.lock().map_err(|e| e.to_string())?;
            *d = Data {
                snapshot: Snapshot {
                    generation:self.generation.fetch_add(1,Ordering::Relaxed)+1,
                    stage: "scanning".into(),
                    root: root.to_string_lossy().into_owned(),
                    ..Snapshot::default()
                },
                candidates: Vec::new(),
                file_parents:Vec::new(),
                folders:Vec::new(),
                order:Vec::new(),
                root: root.clone(),
            };
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let data = self.data.clone();
        let handle = thread::spawn(move || walk(&root, &flag, &data));
        *job = Some(Job { cancel, handle });
        Ok(())
    }
    pub fn delete(&self, ids: Vec<usize>, all:bool, generation:Option<u64>) -> Result<(), String> {
        let mut job = self.replace_job()?;
        let (root, chosen) = {
            let mut d = self.data.lock().map_err(|e| e.to_string())?;
            if generation.is_some_and(|v|v!=d.snapshot.generation){return Err("Scan changed; scan again".into())}
            if d.snapshot.stage != "ready" && d.snapshot.stage != "finished" {
                return Err("Scan before cleaning".into());
            }
            if ids.is_empty() && !all {
                return Err("Select files to clean".into());
            }
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                if !seen.insert(id) { continue; }
                if d.candidates.get(id).is_none() || d.snapshot.items[id].status != "ready" {
                    return Err("Selection contains a file already processed".into());
                }
            }
            let chosen:Vec<usize>=if all {d.snapshot.items.iter().filter(|item|item.status=="ready"&&!seen.contains(&item.id)).map(|item|item.id).collect()} else {let mut result:Vec<_>=seen.into_iter().collect();result.sort_unstable();result};
            if chosen.is_empty(){return Err("Select files to clean".into())}
            d.snapshot.stage = "deleting".into();
            (d.root.clone(), chosen)
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let data = self.data.clone();
        let handle = thread::spawn(move || {
            for id in chosen {
                if flag.load(Ordering::Acquire) {
                    break;
                }
                process_file(&root,id,&data);
            }
            let mut d = data.lock().unwrap();
            d.snapshot.stage = if flag.load(Ordering::Acquire) {
                "cancelled"
            } else {
                "finished"
            }
            .into();
        });
        *job = Some(Job { cancel, handle });
        Ok(())
    }
    /// Delete a mixed snapshot selection in one job. Folder selections include their scanned descendants.
    pub fn delete_mixed(&self, file_ids: Vec<usize>, folder_ids: Vec<usize>, all: bool, generation: u64) -> Result<(), String> {
        use std::collections::HashSet;
        let mut job = self.replace_job()?;
        let (root, files, folders, roots, root_for) = {
            let mut d = self.data.lock().map_err(|e| e.to_string())?;
            if generation != d.snapshot.generation { return Err("Scan changed; scan again".into()); }
            if d.snapshot.stage != "ready" && d.snapshot.stage != "finished" { return Err("Scan before cleaning".into()); }
            let file_set: HashSet<_> = file_ids.into_iter().collect();
            let folder_set: HashSet<_> = folder_ids.into_iter().collect();
            if file_set.iter().any(|&id| d.snapshot.items.get(id).is_none_or(|item| item.status != "ready")) { return Err("Selection contains a file already processed".into()); }
            if folder_set.iter().any(|&id| d.folders.get(id).is_none_or(|folder| folder.item.status != "ready")) { return Err("Selection contains a folder already processed".into()); }
            let mut included = vec![false; d.folders.len()];
            let mut roots = HashSet::new();
            let mut root_for = vec![None; d.folders.len()];
            for (id, folder) in d.folders.iter().enumerate() {
                if folder.item.status != "ready" { continue; }
                let inherited = folder.parent.is_some_and(|parent| included[parent]);
                included[id] = if all { !folder_set.contains(&id) } else { inherited || folder_set.contains(&id) };
                if included[id] {
                    root_for[id] = if inherited { folder.parent.and_then(|parent| root_for[parent]) } else { roots.insert(id); Some(id) };
                }
            }
            let folders: Vec<_> = (0..d.folders.len()).rev().filter(|&id| included[id]).collect();
            let files: Vec<_> = d.snapshot.items.iter().filter(|item| {
                if item.status != "ready" { return false; }
                if all { !file_set.contains(&item.id) }
                else { file_set.contains(&item.id) || d.file_parents[item.id].is_some_and(|parent| included[parent]) }
            }).map(|item| item.id).collect();
            if files.is_empty() && folders.is_empty() { return Err("Select files or folders to clean".into()); }
            d.snapshot.stage = "deleting".into();
            (d.root.clone(), files, folders, roots, root_for)
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let data = self.data.clone();
        let handle = thread::spawn(move || {
            let mut blocked = Vec::new();
            let mut checked_roots = std::collections::HashMap::new();
            let mut to_probe = folders.clone();
            to_probe.reverse();
            for id in to_probe {
                if flag.load(Ordering::Acquire) { break; }
                let folder = { data.lock().unwrap().folders[id].clone() };
                if blocked.iter().any(|p| folder.path.starts_with(p)) { continue; }
                if let Err(error) = probe_folder(&root, &folder) {
                    blocked.push(folder.path.clone());
                    let mut d = data.lock().unwrap();
                    let item = &mut d.folders[id].item;
                    item.status = "skipped".into(); item.error = Some(error);
                    d.snapshot.folders_failed += 1;
                    d.snapshot.ready_folders = d.snapshot.ready_folders.saturating_sub(1);
                    d.snapshot.folder_revision = d.snapshot.folder_revision.saturating_add(1);
                } else if roots.contains(&id) { checked_roots.insert(id, folder); }
            }
            for id in files {
                if flag.load(Ordering::Acquire) { break; }
                let (path, parent) = { let d = data.lock().unwrap(); (d.candidates[id].path.clone(), d.file_parents[id]) };
                if blocked.iter().any(|p| path.starts_with(p)) { continue; }
                if parent.and_then(|p| root_for[p]).and_then(|id| checked_roots.get(&id)).is_some_and(|f| folder_identity(&root, f).is_err()) { continue; }
                process_file(&root, id, &data);
            }
            for id in folders {
                if flag.load(Ordering::Acquire) { break; }
                let folder = { data.lock().unwrap().folders[id].clone() };
                if folder.item.status != "ready" || blocked.iter().any(|p| folder.path.starts_with(p)) { continue; }
                let result = delete_folder_candidate(&root, &folder);
                let mut d = data.lock().unwrap();
                let item = &mut d.folders[id].item;
                match result { Ok(()) => { item.status = "deleted".into(); d.snapshot.folders_deleted += 1; }, Err(e) => { item.status = "skipped".into(); item.error = Some(e); d.snapshot.folders_failed += 1; } }
                d.snapshot.ready_folders = d.snapshot.ready_folders.saturating_sub(1);
                d.snapshot.folder_revision = d.snapshot.folder_revision.saturating_add(1);
            }
            data.lock().unwrap().snapshot.stage = if flag.load(Ordering::Acquire) { "cancelled" } else { "finished" }.into();
        });
        *job = Some(Job { cancel, handle });
        Ok(())
    }
    pub fn delete_folder(&self,id:usize,generation:u64)->Result<(),String>{
        let mut job=self.replace_job()?;
        let (root,top,files,folders)={
            let mut d=self.data.lock().map_err(|e|e.to_string())?;
            if generation!=d.snapshot.generation{return Err("Scan changed; scan again".into())}
            if d.snapshot.stage!="ready"&&d.snapshot.stage!="finished"{return Err("Scan before cleaning".into())}
            let top=d.folders.get(id).ok_or("Invalid folder selection")?.clone();
            if top.item.status!="ready"{return Err("Folder already processed; scan again".into())}
            probe_folder(&d.root,&top)?;
            let files=d.candidates.iter().enumerate().filter(|(i,c)|c.path.starts_with(&top.path)&&d.snapshot.items[*i].status=="ready").map(|(i,_)|i).collect::<Vec<_>>();
            // Parents are discovered before descendants, so reverse discovery order removes children first.
            let folders=d.folders.iter().enumerate().rev().filter(|(_,f)|f.path.starts_with(&top.path)&&f.item.status=="ready").map(|(i,_)|i).collect::<Vec<_>>();
            d.snapshot.stage="deleting".into();(d.root.clone(),top,files,folders)
        };
        let cancel=Arc::new(AtomicBool::new(false));let flag=cancel.clone();let data=self.data.clone();
        let handle=thread::spawn(move||{
            let mut identity_error=None;
            for file in files{
                if flag.load(Ordering::Acquire){break}
                if let Err(error)=folder_identity(&root,&top){identity_error=Some(error);break}
                process_file(&root,file,&data);
            }
            if !flag.load(Ordering::Acquire)&&identity_error.is_none(){
                for folder_id in folders{
                    if flag.load(Ordering::Acquire){break}
                    let folder={let d=data.lock().unwrap();d.folders[folder_id].clone()};
                    let result=delete_folder_candidate(&root,&folder);
                    let mut d=data.lock().unwrap();let item=&mut d.folders[folder_id].item;
                    match result{Ok(())=>{item.status="deleted".into();d.snapshot.folders_deleted+=1},Err(e)=>{item.status="skipped".into();item.error=Some(e);d.snapshot.folders_failed+=1}}
                    d.snapshot.ready_folders=d.snapshot.ready_folders.saturating_sub(1);d.snapshot.folder_revision=d.snapshot.folder_revision.saturating_add(1);
                }
            }
            let mut d=data.lock().unwrap();
            if let Some(error)=identity_error {let item=&mut d.folders[id].item;item.status="skipped".into();item.error=Some(error);d.snapshot.folders_failed+=1;d.snapshot.ready_folders=d.snapshot.ready_folders.saturating_sub(1);d.snapshot.folder_revision=d.snapshot.folder_revision.saturating_add(1);}
            d.snapshot.stage=if flag.load(Ordering::Acquire){"cancelled"}else{"finished"}.into();
        });
        *job=Some(Job{cancel,handle});Ok(())
    }
    pub fn cancel(&self) -> Result<(), String> {
        if let Some(job) = self.job.lock().map_err(|e| e.to_string())?.as_ref() {
            job.cancel.store(true, Ordering::Release)
        }
        Ok(())
    }
    pub fn cancel_and_wait(&self) -> Result<(), String> {
        if let Some(job) = self.job.lock().map_err(|e| e.to_string())?.take() {
            job.cancel.store(true, Ordering::Release);
            job.handle
                .join()
                .map_err(|_| "Cleanup worker failed".to_string())?
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests;
