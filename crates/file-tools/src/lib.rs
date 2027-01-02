use serde::Serialize;
#[derive(Serialize)]
pub struct TextStats {
    pub characters: usize,
    pub words: usize,
    pub lines: usize,
    pub bytes: usize,
}
pub fn analyze_text(text: &str) -> TextStats {
    TextStats {
        characters: text.chars().count(),
        words: text.split_whitespace().count(),
        lines: text.lines().count(),
        bytes: text.len(),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts_unicode_and_empty_text() {
        let x = analyze_text("สวัสดี world\nhello");
        assert_eq!(x.characters, 18);
        assert_eq!(x.words, 3);
        assert_eq!(x.lines, 2);
        let empty = analyze_text("");
        assert_eq!(empty.lines, 0);
    }
}

pub mod disk;

pub mod search;

pub mod cleanup;

pub mod temp_clean;

mod windows_drive;
pub mod windows_cleanup;
pub mod winfr;
pub mod recycle;
