//! Tests for the masking of secret references in an excerpt.

use super::masked;

#[test]
fn a_masked_span_keeps_its_line_breaks_and_its_length() {
    let text = "a = \"\"\"\nsecret\r\n\"\"\"\nb = 1\n";
    let masked = masked(text.to_owned(), std::slice::from_ref(&(4..19))).unwrap();

    assert_eq!(masked, "a = ***\n******\r\n***\nb = 1\n");
}

#[test]
fn a_span_off_a_character_boundary_drops_the_excerpt() {
    assert_eq!(
        masked("x = \"é\"".to_owned(), std::slice::from_ref(&(0..6))),
        None
    );
    assert_eq!(
        masked("x = 1".to_owned(), std::slice::from_ref(&(3..9))),
        None
    );
}

#[test]
fn a_span_on_character_boundaries_masks_each_byte() {
    assert_eq!(
        masked("x = \"é\"".to_owned(), std::slice::from_ref(&(4..8))).as_deref(),
        Some("x = ****")
    );
}

#[test]
fn a_reference_with_no_span_is_masked_up_to_the_quote_that_opened_it() {
    let text =
        "bind = \"op://Ops' vault/item/field\" # note\nnext = 'op://a/b/c'\nlast op://x/y/z\n";

    let masked = masked(text.to_owned(), &[]).unwrap();

    assert_eq!(
        masked,
        "bind = \"**************************\" # note\nnext = '**********'\nlast **********\n"
    );
}

#[test]
fn text_without_a_reference_is_left_as_it_is() {
    let text = "purpose = \"op is not a reference: op:/x\"\n";

    assert_eq!(masked(text.to_owned(), &[]).as_deref(), Some(text));
}
