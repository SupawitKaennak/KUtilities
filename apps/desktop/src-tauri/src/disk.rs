#[derive(Default)]
pub(crate) struct DiskManager {
    current: std::sync::Mutex<Option<(u64, std::sync::Arc<kutilities_file_tools::disk::Scan>)>>,
    path: std::sync::Mutex<Option<String>>,
    next: std::sync::atomic::AtomicU64,
    retired: std::sync::Mutex<Vec<std::sync::Arc<kutilities_file_tools::disk::Scan>>>,
}
impl DiskManager {
    fn retire(
        &self,
        scan: std::sync::Arc<kutilities_file_tools::disk::Scan>,
    ) -> Result<(), String> {
        scan.cancel();
        let mut retired = self.retired.lock().map_err(|e| e.to_string())?;
        retired.retain(|old| old.progress().stage != 2);
        retired.push(scan);
        Ok(())
    }
    pub(crate) fn cancel_all(
        &self,
    ) -> Result<Vec<std::sync::Arc<kutilities_file_tools::disk::Scan>>, String> {
        use std::sync::atomic::Ordering;
        self.next.fetch_add(1, Ordering::Relaxed);
        let mut current = self.current.lock().map_err(|e| e.to_string())?;
        let mut retired = self.retired.lock().map_err(|e| e.to_string())?;
        let mut scans = std::mem::take(&mut *retired);
        if let Some((_, scan)) = current.take() {
            scans.push(scan);
        }
        for scan in &scans {
            scan.cancel();
        }
        Ok(scans)
    }
    pub(crate) fn is_running(&self) -> Result<bool, String> {
        Ok(self
            .current
            .lock()
            .map_err(|e| e.to_string())?
            .as_ref()
            .is_some_and(|(_, scan)| scan.progress().stage != 2))
    }
    #[cfg(test)]
    pub(crate) fn set_test_scan(&self, scan: std::sync::Arc<kutilities_file_tools::disk::Scan>) {
        *self.current.lock().unwrap() = Some((1, scan));
    }
    #[cfg(test)]
    pub(crate) fn has_current(&self) -> bool {
        self.current.lock().unwrap().is_some()
    }
    fn get(&self, id: u64) -> Result<std::sync::Arc<kutilities_file_tools::disk::Scan>, String> {
        let state = self.current.lock().map_err(|e| e.to_string())?;
        state
            .as_ref()
            .filter(|(current, _)| *current == id)
            .map(|(_, scan)| scan.clone())
            .ok_or_else(|| "Scan no longer active".to_string())
    }
}
#[tauri::command]
pub(crate) async fn list_disks() -> Result<Vec<kutilities_system_monitor::DiskInfo>, String> {
    tauri::async_runtime::spawn_blocking(kutilities_system_monitor::mounted_disks)
        .await
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub(crate) async fn start_disk_scan(
    path: String,
    state: tauri::State<'_, DiskManager>,
) -> Result<u64, String> {
    let id = state
        .next
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        + 1;
    let requested = path.clone();
    let valid = tauri::async_runtime::spawn_blocking(move || {
        kutilities_system_monitor::mounted_disks()
            .iter()
            .any(|d| d.mount.eq_ignore_ascii_case(&requested))
    })
    .await
    .map_err(|e| e.to_string())?;
    if !valid {
        return Err("Drive is no longer available".into());
    }
    let mut current = state.current.lock().map_err(|e| e.to_string())?;
    if state.next.load(std::sync::atomic::Ordering::Relaxed) != id {
        return Err("Scan superseded".into());
    }
    if let Some((_, old)) = current.take() {
        state.retire(old)?;
    }
    *state.path.lock().map_err(|e| e.to_string())? = Some(path.clone());
    let scan = kutilities_file_tools::disk::Scan::start(std::path::PathBuf::from(path));
    *current = Some((id, scan));
    Ok(id)
}
#[derive(serde::Serialize)]
pub(crate) struct CurrentDiskScan {
    id: u64,
    path: String,
}
#[tauri::command]
pub(crate) fn current_disk_scan(
    state: tauri::State<'_, DiskManager>,
) -> Result<Option<CurrentDiskScan>, String> {
    let current = state.current.lock().map_err(|e| e.to_string())?;
    let path = state.path.lock().map_err(|e| e.to_string())?;
    Ok(current.as_ref().and_then(|(id, _)| {
        path.as_ref().map(|path| CurrentDiskScan {
            id: *id,
            path: path.clone(),
        })
    }))
}
#[tauri::command]
pub(crate) fn disk_scan_progress(
    id: u64,
    state: tauri::State<'_, DiskManager>,
) -> Result<kutilities_file_tools::disk::Progress, String> {
    Ok(state.get(id)?.progress())
}
#[tauri::command]
pub(crate) fn disk_scan_page(
    id: u64,
    node: usize,
    offset: usize,
    include_tiles: Option<bool>,
    state: tauri::State<'_, DiskManager>,
) -> Result<kutilities_file_tools::disk::Page, String> {
    state
        .get(id)?
        .page_with_tiles(node, offset, 100, include_tiles.unwrap_or(true))
}
#[tauri::command]
pub(crate) fn cancel_disk_scan(
    id: u64,
    state: tauri::State<'_, DiskManager>,
) -> Result<(), String> {
    state.get(id)?.cancel();
    Ok(())
}
#[tauri::command]
pub(crate) fn release_disk_scan(
    id: u64,
    state: tauri::State<'_, DiskManager>,
) -> Result<(), String> {
    let mut current = state.current.lock().map_err(|e| e.to_string())?;
    if current.as_ref().is_some_and(|(active, _)| *active == id) {
        if let Some((_, scan)) = current.take() {
            state.retire(scan)?;
        }
    }
    Ok(())
}
