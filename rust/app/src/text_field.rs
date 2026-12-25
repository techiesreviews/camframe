//! A single-line native text field. GPUI's input handler keeps IME composition and UTF-16
//! selection separate from committed text, including names entered with non-Latin keyboards.
use gpui::{prelude::*, *};
use std::ops::Range;

pub struct TextField {
    pub text: String,
    pub high_contrast: bool,
    focus: FocusHandle,
    selection: Range<usize>,
    marked: Option<Range<usize>>,
    label: &'static str,
    kind: Kind,
    line: Option<ShapedLine>,
    bounds: Option<Bounds<Pixels>>,
    /// How far the line is scrolled left, so the caret stays in view in a name wider than the field.
    scroll: Pixels,
}

/// What a field holds, which sets the characters it takes and how it looks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Text,
    /// `#` and hex digits only, at most 7 characters (0.9.0's `maxlength="7"`), shown upper case in a mono font.
    HexColor,
}

const HEX_COLOR_MAX: usize = 7;

impl Kind {
    fn font_size(self) -> Pixels {
        px(if self == Kind::HexColor { 10.0 } else { 11.0 })
    }
    /// The text as drawn. Only ASCII is upper-cased, which never changes a byte length, so the shaped
    /// line's byte offsets stay the same as the field's.
    fn display(self, text: &str) -> String {
        if self == Kind::HexColor { text.to_ascii_uppercase() } else { text.to_string() }
    }
    /// The part of `inserted` the field takes when it replaces `replaced` bytes of `current`.
    fn accept(self, current: &str, replaced: usize, inserted: &str) -> String {
        let inserted = inserted.replace(['\r', '\n'], "");
        match self {
            Kind::Text => inserted,
            Kind::HexColor => {
                let room = HEX_COLOR_MAX.saturating_sub(current.len().saturating_sub(replaced));
                inserted.chars().filter(|ch| *ch == '#' || ch.is_ascii_hexdigit()).take(room).collect()
            }
        }
    }
}

/// Replaces `range` (bytes) of `text` with what the field accepts of `inserted`; returns what went in.
fn replace(kind: Kind, text: &mut String, range: Range<usize>, inserted: &str) -> String {
    let accepted = kind.accept(text, range.len(), inserted);
    text.replace_range(range, &accepted);
    accepted
}

/// Input-method composing: replaces `range` (bytes) with what the field accepts of `inserted`, and
/// returns the new marked range and selection. `selected` is in UTF-16 units of `inserted` as the input
/// method sent it; it is clamped to what the field actually took (a clamp, not a remap: a filtered-out
/// letter before the caret moves it later), so the caret is never off a character boundary.
fn compose(
    kind: Kind,
    text: &mut String,
    range: Range<usize>,
    inserted: &str,
    selected: Option<Range<usize>>,
) -> (Option<Range<usize>>, Range<usize>) {
    let taken = replace(kind, text, range.clone(), inserted);
    let marked = (!taken.is_empty()).then_some(range.start..range.start + taken.len());
    let end = taken.encode_utf16().count();
    let selected = selected.unwrap_or(end..end);
    (marked, range.start + byte_offset(&taken, selected.start)..range.start + byte_offset(&taken, selected.end))
}

/// The scroll that keeps the caret at `caret` inside a field `width` wide, moving as little as it can,
/// and never past the end of a line `line` wide.
fn scroll_for_caret(scroll: f32, caret: f32, line: f32, width: f32) -> f32 {
    let width = width.max(1.0);
    let scroll = if caret < scroll {
        caret
    } else if caret > scroll + width - 1.0 {
        caret - width + 1.0
    } else {
        scroll
    };
    scroll.min((line - width + 1.0).max(0.0)).max(0.0)
}

pub struct Submitted(pub String);
pub struct Changed;
impl EventEmitter<Changed> for TextField {}
impl EventEmitter<Submitted> for TextField {}

fn byte_offset(text: &str, utf16: usize) -> usize {
    let mut units = 0;
    for (offset, ch) in text.char_indices() {
        if units + ch.len_utf16() > utf16 {
            return offset;
        }
        units += ch.len_utf16();
    }
    text.len()
}

impl TextField {
    pub fn set_text(&mut self, text: String, cx: &mut Context<Self>) {
        self.text = text;
        self.selection = 0..self.text.len();
        self.marked = None;
        cx.notify();
    }
    pub fn new(text: String, label: &'static str, kind: Kind, cx: &mut Context<Self>) -> Self {
        let end = text.len();
        Self {
            text,
            high_contrast: false,
            label,
            kind,
            focus: cx.focus_handle().tab_stop(true),
            selection: 0..end,
            marked: None,
            line: None,
            bounds: None,
            scroll: Pixels::ZERO,
        }
    }
    fn bytes(&self, range: Range<usize>) -> Range<usize> {
        byte_offset(&self.text, range.start)..byte_offset(&self.text, range.end)
    }
    fn units(&self, range: Range<usize>) -> Range<usize> {
        self.text[..range.start].encode_utf16().count()..self.text[..range.end].encode_utf16().count()
    }
    fn changed(&self, window: &mut Window, cx: &mut Context<Self>) {
        cx.emit(Changed);
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }
    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let command = event.keystroke.modifiers.control || event.keystroke.modifiers.platform;
        match key {
            "enter" if self.marked.is_none() => cx.emit(Submitted(self.text.clone())),
            "a" if command => self.selection = 0..self.text.len(),
            "c" | "x" if command => {
                cx.write_to_clipboard(ClipboardItem::new_string(self.text[self.selection.clone()].into()));
                if key == "x" {
                    self.replace_text_in_range(None, "", window, cx);
                }
            }
            "v" if command => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    self.replace_text_in_range(None, &text, window, cx);
                }
            }
            "backspace" | "delete" => {
                if self.selection.is_empty() {
                    if key == "backspace" {
                        self.selection.start =
                            self.text[..self.selection.start].char_indices().next_back().map_or(0, |(i, _)| i);
                    } else {
                        self.selection.end += self.text[self.selection.end..].chars().next().map_or(0, char::len_utf8);
                    }
                }
                self.replace_text_in_range(None, "", window, cx);
            }
            "left" | "right" | "home" | "end" => {
                let cursor = match key {
                    "left" => self.text[..self.selection.start].char_indices().next_back().map_or(0, |(i, _)| i),
                    "right" => {
                        self.selection.end + self.text[self.selection.end..].chars().next().map_or(0, char::len_utf8)
                    }
                    "home" => 0,
                    _ => self.text.len(),
                };
                self.selection = cursor..cursor;
            }
            _ => return,
        }
        cx.stop_propagation();
        self.changed(window, cx);
    }
}

impl EntityInputHandler for TextField {
    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.text.encode_utf16().count())
    }
    fn set_selected_text_range(&mut self, range: Range<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.selection = self.bytes(range);
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.bytes(range);
        *actual = Some(self.units(range.clone()));
        Some(self.text[range].into())
    }
    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        Some(UTF16Selection { range: self.units(self.selection.clone()), reversed: false })
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.clone().map(|r| self.units(r))
    }
    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        self.changed(window, cx);
    }
    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range.map(|r| self.bytes(r)).or(self.marked.clone()).unwrap_or(self.selection.clone());
        let start = range.start;
        let end = start + replace(self.kind, &mut self.text, range, text).len();
        self.selection = end..end;
        self.marked = None;
        self.changed(window, cx);
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range.map(|r| self.bytes(r)).or(self.marked.clone()).unwrap_or(self.selection.clone());
        (self.marked, self.selection) = compose(self.kind, &mut self.text, range, text, selected);
        self.changed(window, cx);
    }
    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let range = self.bytes(range);
        let line = self.line.as_ref()?;
        let left = bounds.left() - self.scroll;
        Some(Bounds::from_corners(
            point(left + line.x_for_index(range.start), bounds.top()),
            point(left + line.x_for_index(range.end), bounds.bottom()),
        ))
    }
    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let index = self.line.as_ref()?.closest_index_for_x(point.x - self.bounds?.left() + self.scroll);
        Some(self.text[..index].encode_utf16().count())
    }
}

impl Focusable for TextField {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
impl Render for TextField {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        div()
            .id("text-input")
            .role(Role::TextInput)
            .aria_label(self.label)
            .aria_value(self.text.clone())
            .track_focus(&self.focus)
            .border_1()
            .border_color(rgb(if self.high_contrast { 0xffffff } else { 0x343438 }))
            .rounded(px(7.0))
            .bg(rgb(0x202023))
            .text_color(rgb(0xf4f4f5))
            .text_size(self.kind.font_size())
            .when(self.kind == Kind::HexColor, |field| {
                field.font_family(if cfg!(target_os = "windows") { "Cascadia Mono" } else { "Menlo" })
            })
            .px(px(7.0))
            .h(px(if self.kind == Kind::HexColor { 30.0 } else { 28.0 }))
            .flex()
            .items_center()
            .overflow_hidden()
            .focus(|s| s.border_color(rgb(crate::overlay::keyboard_control::FOCUS_COLOR)))
            .cursor_text()
            .on_click(|_, _, cx| cx.stop_propagation())
            .on_key_down(cx.listener(Self::key))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.focus.focus(window, cx);
                    if let (Some(line), Some(bounds)) = (&this.line, this.bounds) {
                        let index = line.closest_index_for_x(event.position.x - bounds.left() + this.scroll);
                        this.selection = index..index;
                    }
                    if event.click_count == 2 {
                        this.selection = 0..this.text.len();
                    }
                    cx.notify();
                }),
            )
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, cx| {
                        let field = entity.read(cx);
                        let focus = field.focus.clone();
                        let text = field.kind.display(&field.text);
                        let selection = field.selection.clone();
                        let font_size = field.kind.font_size();
                        let style = window.text_style();
                        let run = TextRun {
                            len: text.len(),
                            font: style.font(),
                            color: style.color,
                            background_color: None,
                            underline: None,
                            strikethrough: None,
                        };
                        let line = window.text_system().shape_line(text.into(), font_size, &[run], None);
                        let scroll = px(scroll_for_caret(
                            field.scroll.as_f32(),
                            line.x_for_index(selection.end).as_f32(),
                            line.width().as_f32(),
                            bounds.size.width.as_f32(),
                        ));
                        let left = bounds.left() - scroll;
                        window.handle_input(&focus, ElementInputHandler::new(bounds, entity.clone()), cx);
                        // Clip to the text area, so a scrolled long name never draws into the field's padding.
                        window.with_content_mask(Some(ContentMask { bounds }), |window| {
                            if focus.is_focused(window) {
                                let x = line.x_for_index(selection.start);
                                let end = line.x_for_index(selection.end);
                                window.paint_quad(fill(
                                    Bounds::new(
                                        point(left + x, bounds.top()),
                                        size((end - x).max(px(1.0)), bounds.size.height),
                                    ),
                                    rgba(0xffffff55),
                                ));
                            }
                            let _ = line.paint(point(left, bounds.top()), px(16.0), TextAlign::Left, None, window, cx);
                        });
                        entity.update(cx, |this, _| {
                            this.line = Some(line);
                            this.bounds = Some(bounds);
                            this.scroll = scroll;
                        });
                    },
                )
                .w_full()
                .h(px(16.0)),
            )
    }
}

#[cfg(test)]
mod tests {
    // Named imports: `super::*` brings in gpui's own `test` attribute, which shadows the std one.
    use super::{Kind, byte_offset, compose, replace, scroll_for_caret};

    #[test]
    fn composing_into_the_color_field_keeps_the_caret_on_a_character() {
        for (inserted, selected) in [("ｆ", Some(1..1)), ("あい", Some(0..2)), ("ｆ", None), ("éa", Some(2..2))] {
            let mut text = String::from("#ab");
            let (marked, selection) = compose(Kind::HexColor, &mut text, 1..1, inserted, selected.clone());
            assert!(text.is_char_boundary(selection.start) && text.is_char_boundary(selection.end), "{inserted:?}");
            assert!(selection.start <= selection.end && selection.end <= text.len(), "{inserted:?}");
            if inserted == "éa" {
                assert_eq!((text.as_str(), marked), ("#aab", Some(1..2)));
            } else {
                assert_eq!((text.as_str(), marked), ("#ab", None), "{inserted:?}");
            }
        }
        let mut name = String::from("ab");
        let (marked, selection) = compose(Kind::Text, &mut name, 1..1, "あい", Some(1..1));
        assert_eq!((name.as_str(), marked, selection), ("aあいb", Some(1..7), 4..4));
    }

    fn boundaries(text: &str) -> Vec<usize> {
        text.char_indices().map(|(i, _)| i).chain([text.len()]).collect()
    }

    /// Backspace as `TextField::key` does it: the previous char boundary, then an empty replace.
    fn backspace(kind: Kind, text: &mut String, caret: usize) -> usize {
        let start = text[..caret].char_indices().next_back().map_or(0, |(i, _)| i);
        replace(kind, text, start..caret, "");
        start
    }

    #[test]
    fn odd_letters_never_split_a_char() {
        for kind in [Kind::Text, Kind::HexColor] {
            for seed in ["#ı", "ﬀ", "#ıﬀ", "ß#a", "İ"] {
                let mut text = String::new();
                replace(kind, &mut text, 0..0, seed);
                let shown = kind.display(&text);
                assert_eq!(shown.len(), text.len(), "{kind:?} {seed:?}");
                for at in boundaries(&shown) {
                    assert!(text.is_char_boundary(at), "{kind:?} {seed:?} at {at}");
                }
                for units in 0..=text.encode_utf16().count() + 1 {
                    let caret = byte_offset(&text, units);
                    assert!(text.is_char_boundary(caret));
                    let mut typed = text.clone();
                    replace(kind, &mut typed, caret..caret, "a");
                    let caret = caret + kind.accept(&text, 0, "a").len();
                    let caret = caret.min(typed.len());
                    backspace(kind, &mut typed, caret);
                    assert!(kind.display(&typed).len() == typed.len());
                }
            }
        }
    }

    #[test]
    fn hex_field_takes_only_a_hash_and_hex_digits_up_to_seven() {
        let mut text = String::new();
        replace(Kind::HexColor, &mut text, 0..0, "#ıFb9ﬀ23cz88");
        assert_eq!(text, "#Fb923c");
        assert_eq!(replace(Kind::HexColor, &mut text, 7..7, "1"), "");
        assert_eq!(text, "#Fb923c");
        replace(Kind::HexColor, &mut text, 1..7, "00ff00\n");
        assert_eq!(text, "#00ff00");
        assert_eq!(Kind::HexColor.display("#fb923c"), "#FB923C");
        let mut name = String::new();
        replace(Kind::Text, &mut name, 0..0, "Scène\r\n二");
        assert_eq!(name, "Scène二");
    }

    /// A line of `count` glyphs `glyph` wide, typed one at a time, then End: the caret stays in a field
    /// 120 wide the whole way.
    fn caret_stays_inside(count: usize, glyph: f32) {
        let width = 120.0;
        let mut scroll = 0.0;
        for typed in 1..=count {
            let line = typed as f32 * glyph;
            scroll = scroll_for_caret(scroll, line, line, width);
            assert!((0.0..=width).contains(&(line - scroll)), "after {typed}: caret {line} scroll {scroll}");
        }
        let line = count as f32 * glyph;
        scroll = scroll_for_caret(0.0, 0.0, line, width);
        assert_eq!(scroll, 0.0, "Home shows the start");
        scroll = scroll_for_caret(scroll, line, line, width);
        assert!((0.0..=width).contains(&(line - scroll)), "End: caret {line} scroll {scroll}");
        for caret in (0..=count).rev() {
            let x = caret as f32 * glyph;
            scroll = scroll_for_caret(scroll, x, line, width);
            assert!((0.0..=width).contains(&(x - scroll)), "left to {caret}: scroll {scroll}");
        }
    }

    #[test]
    fn long_scene_names_keep_the_caret_in_view() {
        caret_stays_inside(40, 11.0); // 40 × "W"
        caret_stays_inside(40, 16.0); // 40 CJK characters
        assert_eq!(scroll_for_caret(0.0, 30.0, 60.0, 120.0), 0.0, "a short name never scrolls");
    }
}
