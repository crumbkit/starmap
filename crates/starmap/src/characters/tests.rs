use std::borrow::Cow;

use super::{FORMAT, escaped, is_format, refused_in_path};

#[test]
fn text_with_ordinary_characters_is_borrowed_unchanged() {
    for text in ["", "config/environment.toml", "größe/設定 файл.toml", "🚀"] {
        assert!(matches!(escaped(text), Cow::Borrowed(same) if same == text));
        assert_eq!(refused_in_path(text), None, "{text}");
    }
}

#[test]
fn each_control_format_and_separator_character_shows_as_its_code() {
    for (character, code) in [
        ('\n', "\\n"),
        ('\t', "\\t"),
        ('\u{1b}', "\\u{1b}"),
        ('\u{85}', "\\u{85}"),
        ('\u{ad}', "\\u{ad}"),
        ('\u{200d}', "\\u{200d}"),
        ('\u{2028}', "\\u{2028}"),
        ('\u{2029}', "\\u{2029}"),
        ('\u{202e}', "\\u{202e}"),
    ] {
        assert_eq!(escaped(&format!("a{character}b")), format!("a{code}b"));
    }
}

#[test]
fn a_path_takes_the_two_joiners_and_no_other_escaped_character() {
    assert_eq!(refused_in_path("می\u{200c}خواهم/👩\u{200d}🚀.toml"), None);
    for character in [
        '\n', '\t', '\u{85}', '\u{ad}', '\u{200b}', '\u{200f}', '\u{2028}',
    ] {
        let path = format!("a\u{200d}{character}b");
        assert_eq!(refused_in_path(&path), Some(character));
    }
}

#[test]
fn the_format_ranges_are_sorted_and_do_not_overlap() {
    assert!(FORMAT.iter().all(|(first, last)| first <= last));
    assert!(
        FORMAT
            .windows(2)
            .all(|pair| matches!(pair, [(_, last), (first, _)] if last < first))
    );
}

#[test]
fn the_ends_of_each_format_range_are_format_characters_and_their_neighbours_are_not() {
    for &(first, last) in FORMAT {
        for (point, expected) in [
            (first - 1, false),
            (first, true),
            (last, true),
            (last + 1, false),
        ] {
            let character = char::from_u32(point).unwrap();
            assert_eq!(is_format(character), expected, "{point:x}");
        }
    }
}
