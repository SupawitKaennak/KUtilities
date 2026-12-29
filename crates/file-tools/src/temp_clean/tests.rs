use super::*;
use std::time::Duration;
fn wait_for(manager: &Manager) {
    let until = std::time::Instant::now() + Duration::from_secs(10);
    while !manager
        .job
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .handle
        .is_finished()
    {
        assert!(std::time::Instant::now() < until);
        std::thread::sleep(Duration::from_millis(10))
    }
}
fn test_root(label: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "kutilities-folder-{label}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&path).unwrap();
    std::fs::canonicalize(path).unwrap()
}
fn scanned_manager(root: &Path) -> Manager {
    let manager = Manager::default();
    manager.data.lock().unwrap().root = root.to_path_buf();
    walk(root, &AtomicBool::new(false), &manager.data);
    manager
}
#[test]
fn roots_must_be_dedicated_temporary_directories() {
    assert!(allowed_root(Path::new(
        r"C:\Users\person\AppData\Local\Temp"
    )));
    assert!(!allowed_root(Path::new(r"C:\Users\person\Downloads\Temp")));
    assert!(!allowed_root(Path::new(r"C:\Windows\Temp")));
    assert!(!allowed_root(Path::new(r"C:\Users\person\Documents")));
}
#[test]
fn rejects_changed_files_and_links() {
    let root = std::env::temp_dir().join(format!("kutilities-cleanup-test-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let root = std::fs::canonicalize(root).unwrap();
    let path = root.join("sample.tmp");
    std::fs::write(&path, b"test").unwrap();
    let meta = std::fs::metadata(&path).unwrap();
    let candidate = Candidate {
        path: path.clone(),
        size: meta.len(),
        modified: meta.modified().unwrap(),
        created: meta.created().ok(),
        identity: identity_for_path(&path, false),
    };
    std::fs::write(&path, b"changed").unwrap();
    assert!(delete_candidate(&root, &candidate).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"changed");
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(root).unwrap();
}
#[test]
fn removes_unchanged_file_regardless_of_age() {
    let root = std::env::temp_dir().join(format!("kutilities-cleanup-aged-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let root = std::fs::canonicalize(root).unwrap();
    let path = root.join("aged.tmp");
    std::fs::write(&path, b"fixture").unwrap();
    let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    file.set_modified(SystemTime::now() - Duration::from_secs(172800))
        .unwrap();
    drop(file);
    let meta = std::fs::metadata(&path).unwrap();
    let candidate = Candidate {
        path: path.clone(),
        size: meta.len(),
        modified: meta.modified().unwrap(),
        created: meta.created().ok(),
        identity: identity_for_path(&path, false),
    };
    assert!(delete_candidate(&root, &candidate).is_ok());
    assert!(!path.exists());
    let fresh = root.join("fresh.tmp");
    std::fs::write(&fresh, b"new").unwrap();
    let meta = std::fs::metadata(&fresh).unwrap();
    let candidate = Candidate {
        path: fresh.clone(),
        size: meta.len(),
        modified: meta.modified().unwrap(),
        created: meta.created().ok(),
        identity: identity_for_path(&fresh, false),
    };
    assert!(delete_candidate(&root, &candidate).is_ok());
    assert!(!fresh.exists());
    std::fs::remove_dir(root).unwrap();
}
#[test]
fn scan_includes_fresh_old_and_deep_files_without_old_limits() {
    let root = std::env::temp_dir().join(format!(
        "kutilities-scan-all-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    struct Cleanup(PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Cleanup(root.clone());
    for i in 0..5005 {
        std::fs::write(root.join(format!("{i}.tmp")), b"x").unwrap()
    }
    let old = root.join("old.tmp");
    std::fs::write(&old, b"old").unwrap();
    let f = std::fs::OpenOptions::new().write(true).open(old).unwrap();
    f.set_modified(SystemTime::now() - Duration::from_secs(172800))
        .unwrap();
    drop(f);
    let mut nested = root.clone();
    for _ in 0..15 {
        nested.push("d");
        std::fs::create_dir(&nested).unwrap()
    }
    std::fs::write(nested.join("deep.tmp"), b"deep").unwrap();
    let data = Arc::new(Mutex::new(Data::default()));
    walk(&root, &AtomicBool::new(false), &data);
    let d = data.lock().unwrap();
    assert_eq!(d.snapshot.total, 5007);
    assert_eq!(d.snapshot.ready_count, 5007);
    assert!(!d.snapshot.limited);
    assert!(
        d.snapshot
            .items
            .iter()
            .any(|item| item.path.ends_with("deep.tmp"))
    );
    assert!(
        d.snapshot
            .items
            .iter()
            .any(|item| item.path.ends_with("old.tmp"))
    );
    drop(d);
    let manager = Manager {
        data,
        ..Manager::default()
    };
    let first = manager.snapshot_page(0).unwrap();
    let last = manager.snapshot_page(5000).unwrap();
    assert_eq!(first.items.len(), 200);
    assert_eq!(last.items.len(), 7);
    assert_eq!(last.total, 5007);
    assert_eq!(first.entry_count, 5022);
    assert_eq!(first.entries.len(), 200);
    assert_eq!(last.entries.len(), 22);
}
#[cfg(windows)]
#[test]
fn skips_an_open_file_even_when_the_owner_allows_shared_delete() {
    use std::os::windows::fs::OpenOptionsExt;
    let root = std::env::temp_dir().join(format!(
        "kutilities-locked-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let root = std::fs::canonicalize(root).unwrap();
    let path = root.join("open.tmp");
    std::fs::write(&path, b"active").unwrap();
    let meta = std::fs::metadata(&path).unwrap();
    let candidate = Candidate {
        path: path.clone(),
        size: meta.len(),
        modified: meta.modified().unwrap(),
        created: meta.created().ok(),
        identity: identity_for_path(&path, false),
    };
    let handle = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(7)
        .open(&path)
        .unwrap();
    assert_eq!(
        delete_candidate(&root, &candidate).unwrap_err(),
        "File is in use"
    );
    assert!(path.exists());
    drop(handle);
    assert!(delete_candidate(&root, &candidate).is_ok());
    assert!(!path.exists());
    std::fs::remove_dir(root).unwrap();
}
#[cfg(windows)]
#[test]
fn deletes_read_only_file_without_changing_unrelated_files() {
    let root = std::env::temp_dir().join(format!(
        "kutilities-readonly-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let root = std::fs::canonicalize(root).unwrap();
    let path = root.join("readonly.tmp");
    std::fs::write(&path, b"read only").unwrap();
    let mut perms = std::fs::metadata(&path).unwrap().permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&path, perms).unwrap();
    let meta = std::fs::metadata(&path).unwrap();
    let candidate = Candidate {
        path: path.clone(),
        size: meta.len(),
        modified: meta.modified().unwrap(),
        created: meta.created().ok(),
        identity: identity_for_path(&path, false),
    };
    assert!(delete_candidate(&root, &candidate).is_ok());
    assert!(!path.exists());
    std::fs::remove_dir(root).unwrap();
}
#[test]
fn select_all_deletes_all_scanned_files_except_exclusions() {
    let root = std::env::temp_dir().join(format!(
        "kutilities-all-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let root = std::fs::canonicalize(root).unwrap();
    for i in 0..3 {
        std::fs::write(root.join(format!("{i}.tmp")), b"new").unwrap()
    }
    let manager = Manager::default();
    {
        let mut d = manager.data.lock().unwrap();
        d.root = root.clone();
    }
    walk(&root, &AtomicBool::new(false), &manager.data);
    let before = manager.snapshot().unwrap();
    let excluded = before.items[1].id;
    let remaining = PathBuf::from(&before.items[1].path);
    manager
        .delete(vec![excluded], true, Some(before.generation))
        .unwrap();
    let until = std::time::Instant::now() + Duration::from_secs(10);
    while !manager
        .job
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .handle
        .is_finished()
    {
        assert!(std::time::Instant::now() < until);
        std::thread::sleep(Duration::from_millis(10))
    }
    let after = manager.snapshot().unwrap();
    assert_eq!(after.deleted_count, 2);
    assert_eq!(after.ready_count, 1);
    assert_eq!(after.failed_count, 0);
    assert!(remaining.exists());
    std::fs::remove_file(remaining).unwrap();
    std::fs::remove_dir(root).unwrap();
}
#[test]
fn mixed_results_select_all_deletes_files_but_not_folders() {
    let root = test_root("mixed-select");
    let folder = root.join("folder");
    std::fs::create_dir(&folder).unwrap();
    let a = root.join("a.tmp");
    let b = folder.join("b.tmp");
    std::fs::write(&a, b"a").unwrap();
    std::fs::write(&b, b"b").unwrap();
    let manager = scanned_manager(&root);
    let before = manager.snapshot().unwrap();
    assert_eq!(before.entry_count, 3);
    assert_eq!(before.total, 2);
    manager
        .delete(vec![], true, Some(before.generation))
        .unwrap();
    wait_for(&manager);
    let after = manager.snapshot().unwrap();
    assert_eq!(after.deleted_count, 2);
    assert_eq!(after.folders_deleted, 0);
    assert!(!a.exists() && !b.exists() && folder.exists());
    std::fs::remove_dir(folder).unwrap();
    std::fs::remove_dir(root).unwrap();
}
#[test]
fn lists_nested_and_empty_folders_and_deletes_only_selected_tree() {
    let root = test_root("tree");
    let target = root.join("target");
    let nested = target.join("nested");
    let empty = target.join("empty");
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::create_dir(&empty).unwrap();
    std::fs::write(target.join("one.tmp"), b"one").unwrap();
    std::fs::write(nested.join("two.tmp"), b"22").unwrap();
    let other = root.join("other.tmp");
    std::fs::write(&other, b"keep").unwrap();
    let manager = scanned_manager(&root);
    let page = manager.folders_page(0).unwrap();
    let top = page
        .items
        .iter()
        .find(|x| Path::new(&x.path) == target)
        .unwrap();
    assert_eq!(top.files, 2);
    assert_eq!(top.size, 5);
    assert_eq!(page.total, 3);
    let id = top.id;
    let combined = manager.snapshot().unwrap();
    assert_eq!(combined.entry_count, 6);
    assert_eq!(
        combined
            .entries
            .iter()
            .filter(|v| matches!(v, CleanupEntry::File { .. }))
            .count(),
        3
    );
    assert_eq!(
        combined
            .entries
            .iter()
            .filter(|v| matches!(v, CleanupEntry::Folder { .. }))
            .count(),
        3
    );
    manager.delete_folder(id, 0).unwrap();
    wait_for(&manager);
    let page = manager.folders_page(0).unwrap();
    let top = page.items.iter().find(|x| x.id == id).unwrap();
    assert_eq!(top.status, "deleted", "{:?}", top.error);
    assert!(!target.exists());
    assert!(other.exists());
    let after = manager.snapshot().unwrap();
    assert_eq!(after.deleted_count, 2);
    assert_eq!(after.folders_deleted, 3);
    std::fs::remove_file(other).unwrap();
    std::fs::remove_dir(root).unwrap();
}
#[test]
fn consecutive_empty_folder_deletions_advance_folder_revision() {
    let root = test_root("empty-revision");
    std::fs::create_dir(root.join("a")).unwrap();
    std::fs::create_dir(root.join("b")).unwrap();
    let manager = scanned_manager(&root);
    let page = manager.folders_page(0).unwrap();
    let first = page.items[0].id;
    let second = page.items[1].id;
    let before = manager.snapshot().unwrap().folder_revision;
    manager.delete_folder(first, 0).unwrap();
    wait_for(&manager);
    let middle = manager.snapshot().unwrap().folder_revision;
    assert!(middle > before);
    manager.delete_folder(second, 0).unwrap();
    wait_for(&manager);
    assert!(manager.snapshot().unwrap().folder_revision > middle);
    std::fs::remove_dir(root).unwrap();
}
#[cfg(windows)]
#[test]
fn folder_delete_preserves_locked_and_new_files_and_keeps_folder() {
    use std::os::windows::fs::OpenOptionsExt;
    let root = test_root("locked");
    let target = root.join("target");
    std::fs::create_dir(&target).unwrap();
    let locked = target.join("locked.tmp");
    let removable = target.join("remove.tmp");
    std::fs::write(&locked, b"active").unwrap();
    std::fs::write(&removable, b"remove").unwrap();
    let manager = scanned_manager(&root);
    let id = manager.folders_page(0).unwrap().items[0].id;
    let handle = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(7)
        .open(&locked)
        .unwrap();
    let new = target.join("new-after-scan.tmp");
    std::fs::write(&new, b"new").unwrap();
    manager.delete_folder(id, 0).unwrap();
    wait_for(&manager);
    let row = manager
        .folders_page(0)
        .unwrap()
        .items
        .into_iter()
        .find(|x| x.id == id)
        .unwrap();
    assert_eq!(row.status, "skipped");
    assert_eq!(
        row.error.as_deref(),
        Some("Folder contains files that could not be removed")
    );
    assert!(locked.exists() && new.exists() && target.exists());
    assert!(!removable.exists());
    assert_eq!(manager.snapshot().unwrap().failed_count, 1);
    drop(handle);
    std::fs::remove_file(locked).unwrap();
    std::fs::remove_file(new).unwrap();
    std::fs::remove_dir(target).unwrap();
    std::fs::remove_dir(root).unwrap();
}
#[cfg(windows)]
#[test]
fn open_folder_is_skipped_before_its_files_are_removed() {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_BACKUP_SEMANTICS;
    let root = test_root("open-folder");
    let target = root.join("target");
    std::fs::create_dir(&target).unwrap();
    let content = target.join("item.tmp");
    std::fs::write(&content, b"keep").unwrap();
    let manager = scanned_manager(&root);
    let id = manager.folders_page(0).unwrap().items[0].id;
    let handle = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(7)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(&target)
        .unwrap();
    assert!(manager.delete_folder(id, 0).is_err());
    assert!(content.exists());
    drop(handle);
    std::fs::remove_file(content).unwrap();
    std::fs::remove_dir(target).unwrap();
    std::fs::remove_dir(root).unwrap();
}
#[test]
fn folder_delete_rejects_invalid_selection_and_outside_root() {
    let root = test_root("outside");
    let target = root.join("folder");
    std::fs::create_dir(&target).unwrap();
    let manager = scanned_manager(&root);
    assert!(manager.delete_folder(9999, 0).is_err());
    assert!(manager.delete_folder(0, 1).is_err());
    assert!(manager.delete(vec![], true, Some(1)).is_err());
    let fake = FolderRecord {
        item: FolderItem {
            id: 0,
            path: root.to_string_lossy().into_owned(),
            files: 0,
            size: 0,
            status: "ready".into(),
            error: None,
        },
        path: root.clone(),
        parent: None,
        created: std::fs::metadata(&root).unwrap().created().ok(),
        identity: identity_for_path(&root, true),
    };
    assert!(folder_identity(&root, &fake).is_err());
    assert!(target.exists());
    std::fs::remove_dir(target).unwrap();
    std::fs::remove_dir(root).unwrap();
}
#[test]
fn folder_replaced_after_scan_is_not_deleted() {
    let root = test_root("replaced");
    let target = root.join("folder");
    let old = root.join("original");
    std::fs::create_dir(&target).unwrap();
    std::fs::write(target.join("before.tmp"), b"old").unwrap();
    let manager = scanned_manager(&root);
    let id = manager.folders_page(0).unwrap().items[0].id;
    std::fs::rename(&target, &old).unwrap();
    std::thread::sleep(Duration::from_millis(20));
    std::fs::create_dir(&target).unwrap();
    let new = target.join("new.tmp");
    std::fs::write(&new, b"new").unwrap();
    assert!(manager.delete_folder(id, 0).is_err());
    assert!(new.exists() && old.join("before.tmp").exists());
    std::fs::remove_file(new).unwrap();
    std::fs::remove_dir(target).unwrap();
    std::fs::remove_file(old.join("before.tmp")).unwrap();
    std::fs::remove_dir(old).unwrap();
    std::fs::remove_dir(root).unwrap();
}
#[test]
fn replacement_file_with_same_size_and_modified_time_is_not_deleted() {
    let root = test_root("file-replaced");
    let target = root.join("folder");
    std::fs::create_dir(&target).unwrap();
    let path = target.join("item.tmp");
    let old = root.join("original.tmp");
    std::fs::write(&path, b"old").unwrap();
    let meta = std::fs::metadata(&path).unwrap();
    let original_time = meta.modified().unwrap();
    let original_created = meta.created().unwrap();
    let manager = scanned_manager(&root);
    let id = manager.folders_page(0).unwrap().items[0].id;
    std::fs::rename(&path, &old).unwrap();
    std::thread::sleep(Duration::from_millis(20));
    std::fs::write(&path, b"new").unwrap();
    let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    file.set_modified(original_time).unwrap();
    drop(file);
    if identity_for_path(&path, false).is_some()
        || std::fs::metadata(&path).unwrap().created().unwrap() != original_created
    {
        manager.delete_folder(id, 0).unwrap();
        wait_for(&manager);
        assert_eq!(std::fs::read(&path).unwrap(), b"new");
        assert!(target.exists());
    }
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(target).unwrap();
    std::fs::remove_file(old).unwrap();
    std::fs::remove_dir(root).unwrap();
}

#[test]
fn mixed_delete_removes_selected_files_and_folder_trees_once() {
    let root = test_root("mixed-batch");
    let folder = root.join("folder");
    std::fs::create_dir_all(folder.join("nested")).unwrap();
    let outside = root.join("selected.tmp");
    let keep = root.join("keep.tmp");
    std::fs::write(&outside, b"a").unwrap();
    std::fs::write(&keep, b"keep").unwrap();
    std::fs::write(folder.join("nested").join("child.tmp"), b"bb").unwrap();
    let manager = scanned_manager(&root);
    let before = manager.snapshot().unwrap();
    let file = before.items.iter().find(|i| Path::new(&i.path) == outside).unwrap().id;
    let nested_file = before.items.iter().find(|i| i.path.ends_with("child.tmp")).unwrap().id;
    let dir = manager.folders_page(0).unwrap().items.into_iter().find(|i| Path::new(&i.path) == folder).unwrap().id;
    manager.delete_mixed(vec![file, nested_file], vec![dir], false, before.generation).unwrap();
    wait_for(&manager);
    let after = manager.snapshot().unwrap();
    assert_eq!((after.deleted_count, after.folders_deleted, after.deleted_bytes), (2, 2, 3));
    assert!(!outside.exists() && !folder.exists() && keep.exists());
    std::fs::remove_file(keep).unwrap();
    std::fs::remove_dir(root).unwrap();
}
#[test]
fn mixed_select_all_respects_file_exclusion_and_keeps_nonempty_folder() {
    let root = test_root("mixed-excluded");
    let folder = root.join("folder");
    std::fs::create_dir(&folder).unwrap();
    let keep = folder.join("keep.tmp");
    std::fs::write(&keep, b"keep").unwrap();
    std::fs::write(root.join("remove.tmp"), b"remove").unwrap();
    let manager = scanned_manager(&root);
    let before = manager.snapshot().unwrap();
    let excluded = before.items.iter().find(|i| Path::new(&i.path) == keep).unwrap().id;
    manager.delete_mixed(vec![excluded], vec![], true, before.generation).unwrap();
    wait_for(&manager);
    let after = manager.snapshot().unwrap();
    assert_eq!((after.deleted_count, after.folders_failed), (1, 1));
    assert!(keep.exists() && folder.exists());
    std::fs::remove_file(keep).unwrap();
    std::fs::remove_dir(folder).unwrap();
    std::fs::remove_dir(root).unwrap();
}
#[test]
fn mixed_delete_rejects_stale_generation_and_invalid_folder() {
    let root = test_root("mixed-invalid");
    std::fs::create_dir(root.join("folder")).unwrap();
    let manager = scanned_manager(&root);
    assert!(manager.delete_mixed(vec![], vec![0], false, 1).is_err());
    assert!(manager.delete_mixed(vec![], vec![999], false, 0).is_err());
    assert!(root.join("folder").exists());
    std::fs::remove_dir(root.join("folder")).unwrap();
    std::fs::remove_dir(root).unwrap();
}
#[cfg(windows)]
#[test]
fn mixed_delete_skips_locked_file_and_retains_parent() {
    use std::os::windows::fs::OpenOptionsExt;
    let root = test_root("mixed-locked");
    let folder = root.join("folder");
    std::fs::create_dir(&folder).unwrap();
    let locked = folder.join("locked.tmp");
    let removable = folder.join("remove.tmp");
    std::fs::write(&locked, b"locked").unwrap();
    std::fs::write(&removable, b"remove").unwrap();
    let manager = scanned_manager(&root);
    let id = manager.folders_page(0).unwrap().items[0].id;
    let handle = std::fs::OpenOptions::new().read(true).share_mode(7).open(&locked).unwrap();
    manager.delete_mixed(vec![], vec![id], false, 0).unwrap();
    wait_for(&manager);
    let after = manager.snapshot().unwrap();
    assert_eq!((after.deleted_count, after.failed_count, after.folders_failed), (1, 1, 1));
    assert!(locked.exists() && folder.exists() && !removable.exists());
    drop(handle);
    std::fs::remove_file(locked).unwrap();
    std::fs::remove_dir(folder).unwrap();
    std::fs::remove_dir(root).unwrap();
}
