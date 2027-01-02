//! Recycle Bin listing and restoration through the Windows Shell COM API.
use serde::Serialize;
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Serialize)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub original_folder: String,
    pub size: Option<u64>,
    pub deleted: String,
    pub is_folder: bool,
}
#[derive(Clone, Serialize)]
pub struct Listing {
    pub items: Vec<Item>,
    pub limited: bool,
}

fn destination(folder: &str, name: &str) -> Result<PathBuf, String> {
    let root = Path::new(folder);
    if !root.is_absolute()
        || name.is_empty()
        || name.chars().any(|c| {
            c.is_control() || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|' | '/' | '\\')
        })
    {
        return Err("Original destination is unavailable or invalid".into());
    }
    let mut parts = Path::new(name).components();
    if !matches!(parts.next(), Some(Component::Normal(_))) || parts.next().is_some() {
        return Err("Invalid original filename".into());
    }
    Ok(root.join(name))
}
#[cfg(windows)]
mod platform {
    use super::*;
    use windows::{
        Win32::{
            System::{
                Com::{
                    CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED,
                    CoCreateInstance, CoInitializeEx, CoUninitialize,
                },
                Variant::VARIANT,
            },
            UI::Shell::{Folder, FolderItem, FolderItem2, IShellDispatch, Shell},
        },
        core::{BSTR, Interface},
    };
    struct Apartment;
    impl Apartment {
        fn new() -> Result<Self, String> {
            unsafe {
                CoInitializeEx(None, COINIT_APARTMENTTHREADED)
                    .ok()
                    .map_err(|e| format!("Cannot initialize Windows Shell: {e}"))?;
            }
            Ok(Self)
        }
    }
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe {
                CoUninitialize();
            }
        }
    }
    fn with_bin<T>(f: impl FnOnce(&Folder) -> Result<T, String>) -> Result<T, String> {
        let _apartment = Apartment::new()?;
        let shell: IShellDispatch =
            unsafe { CoCreateInstance(&Shell, None, CLSCTX_INPROC_SERVER | CLSCTX_LOCAL_SERVER) }
                .map_err(|e| format!("Cannot open Windows Shell: {e}"))?;
        let bin = unsafe { shell.NameSpace(&VARIANT::from(10i32)) }
            .map_err(|e| format!("Recycle Bin unavailable: {e}"))?;
        f(&bin)
    }
    fn property(item: &FolderItem2, name: &str) -> Option<VARIANT> {
        unsafe { item.ExtendedProperty(&BSTR::from(name)).ok() }
    }
    fn string_property(item: &FolderItem2, name: &str) -> String {
        property(item, name)
            .and_then(|v| BSTR::try_from(&v).ok())
            .map(|v| v.to_string())
            .unwrap_or_default()
    }
    fn info(item: &FolderItem) -> Result<Item, String> {
        let extra: FolderItem2 = item
            .cast()
            .map_err(|e| format!("Cannot read Recycle Bin item: {e}"))?;
        let path = unsafe { item.Path() }
            .map_err(|e| e.to_string())?
            .to_string();
        let mut name = string_property(&extra, "System.FileName");
        if name.trim().is_empty() {
            name = unsafe { item.Name() }
                .map_err(|e| e.to_string())?
                .to_string();
        }
        let is_folder = unsafe { item.IsFolder() }.map_err(|e| e.to_string())?.0 != 0;
        let size = if is_folder {
            None
        } else {
            property(&extra, "System.Size").and_then(|v| u64::try_from(&v).ok())
        };
        Ok(Item {
            id: path,
            name,
            original_folder: string_property(&extra, "System.Recycle.DeletedFrom"),
            size,
            deleted: string_property(&extra, "System.Recycle.DateDeleted"),
            is_folder,
        })
    }
    fn find(bin: &Folder, id: &str) -> Result<Option<FolderItem>, String> {
        let items = unsafe { bin.Items() }.map_err(|e| e.to_string())?;
        let count = unsafe { items.Count() }.map_err(|e| e.to_string())?.max(0);
        for i in 0..count {
            let item = unsafe { items.Item(&VARIANT::from(i)) }.map_err(|e| e.to_string())?;
            if unsafe { item.Path() }
                .map_err(|e| e.to_string())?
                .to_string()
                .eq_ignore_ascii_case(id)
            {
                return Ok(Some(item));
            }
        }
        Ok(None)
    }
    pub fn list() -> Result<Listing, String> {
        with_bin(|bin| {
            let items = unsafe { bin.Items() }.map_err(|e| e.to_string())?;
            let count = unsafe { items.Count() }.map_err(|e| e.to_string())?.max(0);
            let mut found = Vec::new();
            for i in 0..count.min(500) {
                let item = unsafe { items.Item(&VARIANT::from(i)) }.map_err(|e| e.to_string())?;
                found.push(info(&item)?);
            }
            Ok(Listing {
                items: found,
                limited: count > 500,
            })
        })
    }
    pub fn restore(id: &str) -> Result<String, String> {
        if id.is_empty() || id.len() > 32768 || id.contains('\0') {
            return Err("Invalid item identifier".into());
        }
        with_bin(|bin| {
            let item = find(bin, id)?.ok_or("Item is no longer in the Recycle Bin")?;
            let row = info(&item)?;
            let dest = destination(&row.original_folder, &row.name)?;
            if dest
                .try_exists()
                .map_err(|e| format!("Cannot check destination: {e}"))?
            {
                return Err("The original location already contains an item with that name".into());
            }
            unsafe { item.InvokeVerb(&VARIANT::from("undelete")) }
                .map_err(|e| format!("Windows could not restore this item: {e}"))?;
            let started = std::time::Instant::now();
            while started.elapsed() < std::time::Duration::from_secs(5) {
                if dest
                    .try_exists()
                    .map_err(|e| format!("Cannot check destination: {e}"))?
                    && find(bin, id)?.is_none()
                {
                    return Ok(dest.to_string_lossy().into_owned());
                }
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            Err(
                "Windows did not confirm restoration. Check the Recycle Bin and original folder."
                    .into(),
            )
        })
    }
}
#[cfg(windows)]
pub use platform::{list, restore};
#[cfg(not(windows))]
pub fn list() -> Result<Listing, String> {
    Err("This feature requires Windows".into())
}
#[cfg(not(windows))]
pub fn restore(_: &str) -> Result<String, String> {
    Err("This feature requires Windows".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn destination_rejects_invalid_or_nested_names() {
        let root = std::env::temp_dir();
        let root = root.to_string_lossy();
        assert!(destination(&root, "example.txt").is_ok());
        for invalid in ["", "..", "a/b", "a\\b", "file:stream", "a?b"] {
            assert!(destination(&root, invalid).is_err());
        }
        assert!(destination("relative", "file.txt").is_err());
    }
    #[cfg(windows)]
    #[test]
    #[ignore = "reads current Recycle Bin; does not restore or delete anything"]
    fn lists_current_bin_without_modifying_it() {
        let list = super::list().unwrap();
        assert!(list.items.len() <= 500);
    }
}
