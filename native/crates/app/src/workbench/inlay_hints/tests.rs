use super::*;

#[test]
fn labels_are_cut_at_the_maximum_length_per_line() {
    let mut total = 0;
    let first = rendered_parts(&json!({ "label": "abcdef" }), &mut total, 8, None);
    assert_eq!(first[0].text, "abcdef");
    let second = rendered_parts(&json!({ "label": [{ "label": "gh" }, { "label": "ij" }] }), &mut total, 8, None);
    // The running total passes 8 in the second part: it loses the excess and ends in an ellipsis, the rest goes.
    assert_eq!(second.iter().map(|part| (part.text.as_str(), part.index)).collect::<Vec<_>>(), [("gh", 0), ("\u{2026}", 1)]);
}

#[test]
fn spaces_become_no_break_spaces() {
    let parts = rendered_parts(&json!({ "label": "a b\tc" }), &mut 0, 0, None);
    assert_eq!(parts[0].text, "a\u{a0}b\u{a0}c");
}

#[test]
fn a_fixed_length_cuts_or_pads_the_label() {
    let cut = rendered_parts(&json!({ "label": "string" }), &mut 0, 0, Some(3));
    assert_eq!(cut[0].text, "st\u{2026}");
    let padded = rendered_parts(&json!({ "label": "x" }), &mut 0, 0, Some(3));
    assert_eq!(padded.iter().map(|part| part.text.as_str()).collect::<String>(), "x\u{200a}\u{200a}");
}

#[test]
fn a_hint_after_a_word_attaches_after_it() {
    let languages = Languages::new(&[]);
    let document = TextDocument::untitled(std::path::Path::new("Untitled-1"), "let value = f(arg);", Some("plaintext"), &languages, &crate::default_settings().lock().unwrap());
    let theme = dark_modern();
    let type_hint = hint_item(&document, &languages, &theme, 1, json!({ "label": ": number", "position": { "lineNumber": 1, "column": 10 } }));
    assert_eq!((type_hint.position, type_hint.after), (Position::new(0, 9), true));
    let parameter = hint_item(&document, &languages, &theme, 1, json!({ "label": "x:", "position": { "lineNumber": 1, "column": 15 } }));
    assert_eq!((parameter.position, parameter.after), (Position::new(0, 14), false));
}

/// `_getRangeAtPosition`: off a word the hint goes after the token it is in; plain text is one token.
#[test]
fn a_hint_off_a_word_attaches_after_the_start_of_its_token() {
    let languages = Languages::new(&[]);
    let document = TextDocument::untitled(std::path::Path::new("Untitled-1"), "let value = f(arg);", Some("plaintext"), &languages, &crate::default_settings().lock().unwrap());
    let at_equals = hint_item(&document, &languages, &dark_modern(), 1, json!({ "label": "x", "position": { "lineNumber": 1, "column": 11 } }));
    assert_eq!((at_equals.position, at_equals.after), (Position::new(0, 10), true));
}


fn dark_modern() -> Theme {
    let themes = exthost::scan::scan_extension(&std::path::Path::new(env!("VSCODE_SRC")).join("extensions/theme-defaults"), true).unwrap();
    crate::theme::load_theme(&[themes], "Dark Modern").unwrap()
}
