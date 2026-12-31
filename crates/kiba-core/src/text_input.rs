use unicode_segmentation::UnicodeSegmentation;
#[derive(Default, Debug)]
pub struct TextBuffer {
    text: String,
    cursor: usize,
}
impl TextBuffer {
    pub fn new(text: String, cursor: usize) -> Self {
        let cursor = text
            .grapheme_indices(true)
            .map(|(i, _)| i)
            .find(|&i| i >= cursor)
            .unwrap_or(text.len());
        Self { text, cursor }
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn cursor(&self) -> usize {
        self.cursor
    }
    pub fn into_string(self) -> String {
        self.text
    }
    pub fn move_left(&mut self) {
        self.cursor = self.text[..self.cursor]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |p| p.0)
    }
    pub fn move_right(&mut self) {
        self.cursor += self.text[self.cursor..]
            .graphemes(true)
            .next()
            .map_or(0, str::len)
    }
    pub fn move_home(&mut self) {
        self.cursor = 0
    }
    pub fn move_end(&mut self) {
        self.cursor = self.text.len()
    }
    pub fn move_word_left(&mut self) {
        self.cursor = self.text[..self.cursor]
            .unicode_word_indices()
            .next_back()
            .map_or(0, |p| p.0)
    }
    pub fn move_word_right(&mut self) {
        self.cursor = self.text[self.cursor..]
            .unicode_word_indices()
            .next()
            .map_or(self.text.len(), |(i, w)| self.cursor + i + w.len())
    }
    fn replace(&mut self, range: std::ops::Range<usize>, s: &str) {
        let pos = range.start + s.len();
        self.text.replace_range(range, s);
        *self = Self::new(std::mem::take(&mut self.text), pos);
    }
    pub fn insert_str(&mut self, s: &str) {
        self.replace(self.cursor..self.cursor, s)
    }
    pub fn backspace(&mut self) {
        let end = self.cursor;
        self.move_left();
        self.replace(self.cursor..end, "")
    }
    pub fn delete(&mut self) {
        let start = self.cursor;
        self.move_right();
        self.replace(start..self.cursor, "")
    }
    pub fn clear(&mut self) {
        self.text.clear();
        self.cursor = 0
    }
    pub fn backspace_word(&mut self) {
        let end = self.cursor;
        self.move_word_left();
        self.replace(self.cursor..end, "")
    }
}
#[test]
fn text_input_cursor_navigation_backspace_delete_with_accents_nfd_and_zwj_emoji() {
    let mut b = TextBuffer::new("cafe\u{301}👨‍👩‍👧!".into(), usize::MAX);
    b.move_left();
    b.move_left();
    assert_eq!(b.cursor(), "cafe\u{301}".len());
    b.backspace();
    assert_eq!(b.text(), "caf👨‍👩‍👧!");
    b.delete();
    assert_eq!(b.text(), "caf!");
    b.insert_str("é aqui");
    b.move_home();
    b.move_word_right();
    assert_eq!(b.cursor(), 5);
    b.move_end();
    b.move_word_left();
    assert_eq!(b.cursor(), 6);
    b.clear();
    assert_eq!(b.cursor(), 0);
}
