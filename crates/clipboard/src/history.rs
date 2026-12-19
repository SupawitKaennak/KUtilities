use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::{borrow::Cow, path::Path, time::Duration};
const MAX_IMAGE: usize = 8 * 1024 * 1024;
const MAX_TEXT: usize = 1024 * 1024;
#[derive(Serialize)]
pub struct Item {
    pub id: i64,
    pub kind: String,
    pub text: String,
    pub width: i64,
    pub height: i64,
    pub created_at: String,
    pub category: String,
}
fn db(path: &Path) -> Result<Connection, String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?
    }
    let conn = Connection::open(path).map_err(|e| e.to_string())?;
    conn.busy_timeout(Duration::from_secs(2))
        .map_err(|e| e.to_string())?;
    conn.execute_batch("CREATE TABLE IF NOT EXISTS entries(id INTEGER PRIMARY KEY, kind TEXT NOT NULL, content TEXT, pixels BLOB, width INTEGER NOT NULL DEFAULT 0, height INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL DEFAULT (datetime('now','localtime')), category TEXT NOT NULL DEFAULT 'general');").map_err(|e|e.to_string())?;
    let has_category: bool = conn
        .prepare("PRAGMA table_info(entries)")
        .map_err(|e| e.to_string())?
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .any(|name| name == "category");
    if !has_category {
        if let Err(error) = conn.execute(
            "ALTER TABLE entries ADD COLUMN category TEXT NOT NULL DEFAULT 'general'",
            [],
        ) {
            let exists: bool = conn
                .prepare("PRAGMA table_info(entries)")
                .map_err(|e| e.to_string())?
                .query_map([], |row| row.get::<_, String>(1))
                .map_err(|e| e.to_string())?
                .filter_map(Result::ok)
                .any(|name| name == "category");
            if !exists {
                return Err(error.to_string());
            }
        }
    }
    Ok(conn)
}
fn insert(
    path: &Path,
    kind: &str,
    text: &str,
    pixels: &[u8],
    width: usize,
    height: usize,
) -> Result<bool, String> {
    let conn = db(path)?;
    let duplicate=conn.query_row("SELECT 1 FROM entries WHERE id=(SELECT MAX(id) FROM entries) AND kind=?1 AND COALESCE(content,'')=?2 AND COALESCE(pixels,X'')=?3 AND width=?4 AND height=?5",params![kind,text,pixels,width as i64,height as i64], |_|Ok(())).optional().map_err(|e|e.to_string())?.is_some();
    if duplicate {
        return Ok(false);
    }
    conn.execute(
        "INSERT INTO entries(kind,content,pixels,width,height) VALUES (?1,?2,?3,?4,?5)",
        params![kind, text, pixels, width as i64, height as i64],
    )
    .map_err(|e| e.to_string())?;
    conn.execute(
        "DELETE FROM entries WHERE id NOT IN (SELECT id FROM entries ORDER BY id DESC LIMIT 50)",
        [],
    )
    .map_err(|e| e.to_string())?;
    Ok(true)
}
pub fn save_text(path: &Path, text: &str) -> Result<bool, String> {
    if text.is_empty() {
        return Ok(false);
    }
    if text.len() > MAX_TEXT {
        return Err("Text exceeds 1 MB".into());
    }
    insert(path, "text", text, &[], 0, 0)
}
pub fn capture(path: &Path) -> Result<bool, String> {
    let mut clipboard = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    if let Ok(image) = clipboard.get_image() {
        let expected = image
            .width
            .checked_mul(image.height)
            .and_then(|n| n.checked_mul(4))
            .ok_or("Image dimensions too large")?;
        if expected > MAX_IMAGE {
            return Err("Image exceeds 8 MB of RGBA data".into());
        }
        if image.bytes.len() != expected {
            return Err("Invalid image dimensions".into());
        }
        return insert(
            path,
            "image",
            "",
            image.bytes.as_ref(),
            image.width,
            image.height,
        );
    }
    match clipboard.get_text() {
        Ok(text) => save_text(path, &text),
        Err(_) => Ok(false),
    }
}
pub fn list(path: &Path, query: &str) -> Result<Vec<Item>, String> {
    let conn = db(path)?;
    let mut stmt=conn.prepare("SELECT id,kind,COALESCE(content,''),width,height,created_at,category FROM entries WHERE kind='image' OR instr(lower(COALESCE(content,'')),lower(?1)) > 0 ORDER BY id DESC LIMIT 50").map_err(|e|e.to_string())?;
    let result = stmt
        .query_map([query], |row| {
            Ok(Item {
                id: row.get(0)?,
                kind: row.get(1)?,
                text: row.get(2)?,
                width: row.get(3)?,
                height: row.get(4)?,
                created_at: row.get(5)?,
                category: row.get(6)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(result)
}
pub fn restore(path: &Path, id: i64) -> Result<(), String> {
    let conn = db(path)?;
    let (kind,text,pixels,width,height):(String,String,Vec<u8>,i64,i64)=conn.query_row("SELECT kind,COALESCE(content,''),COALESCE(pixels,X''),width,height FROM entries WHERE id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).map_err(|e|e.to_string())?;
    let mut clipboard = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    match kind.as_str() {
        "text" => clipboard.set_text(text).map_err(|e| e.to_string()),
        "image" => {
            let width = usize::try_from(width).map_err(|e| e.to_string())?;
            let height = usize::try_from(height).map_err(|e| e.to_string())?;
            let expected = width
                .checked_mul(height)
                .and_then(|n| n.checked_mul(4))
                .ok_or("Invalid image")?;
            if expected != pixels.len() || expected > MAX_IMAGE {
                return Err("Invalid stored image".into());
            }
            clipboard
                .set_image(arboard::ImageData {
                    width,
                    height,
                    bytes: Cow::Owned(pixels),
                })
                .map_err(|e| e.to_string())
        }
        _ => Err("Unknown item type".into()),
    }
}
pub fn delete(path: &Path, id: i64) -> Result<(), String> {
    db(path)?
        .execute("DELETE FROM entries WHERE id=?1", [id])
        .map_err(|e| e.to_string())?;
    Ok(())
}
pub fn set_category(path: &Path, id: i64, category: &str) -> Result<(), String> {
    if !["general", "work", "personal"].contains(&category) {
        return Err("Unknown category".into());
    }
    db(path)?
        .execute(
            "UPDATE entries SET category=?1 WHERE id=?2",
            params![category, id],
        )
        .map_err(|e| e.to_string())?;
    Ok(())
}
pub fn clear(path: &Path) -> Result<(), String> {
    db(path)?
        .execute("DELETE FROM entries", [])
        .map_err(|e| e.to_string())?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn image_entries_keep_dimensions_and_category() {
        let p = std::env::temp_dir().join(format!(
            "kutils-image-{}-{}.db",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        assert!(insert(&p, "image", "", &[255u8; 16], 2, 2).unwrap());
        let items = list(&p, "").unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!((items[0].width, items[0].height), (2, 2));
        set_category(&p, items[0].id, "personal").unwrap();
        assert_eq!(list(&p, "").unwrap()[0].category, "personal");
        drop(items);
        std::fs::remove_file(p).unwrap();
    }
    #[test]
    fn history_deduplicates_searches_and_clears() {
        let p = std::env::temp_dir().join(format!(
            "kutils-history-{}-{}.db",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        assert!(save_text(&p, "hello world").unwrap());
        assert!(!save_text(&p, "hello world").unwrap());
        let items = list(&p, "world").unwrap();
        assert_eq!(items.len(), 1);
        set_category(&p, items[0].id, "work").unwrap();
        assert_eq!(list(&p, "world").unwrap()[0].category, "work");
        assert!(list(&p, "missing").unwrap().is_empty());
        clear(&p).unwrap();
        assert!(list(&p, "").unwrap().is_empty());
        std::fs::remove_file(p).unwrap();
    }
}
