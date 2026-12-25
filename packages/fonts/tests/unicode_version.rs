//! The shaper's Unicode property tables must use the same Unicode version as the
//! normalization data from `blib_unicode_normalization` (and as `blib_text`'s tables,
//! which `blib_text`'s own `unicode_version` test ties to the rest of the stack).

#[test]
fn shaping_tables_match_normalization() {
    assert_eq!(
        blib_fonts::shape::UNICODE_VERSION,
        blib_unicode_normalization::UNICODE_VERSION
    );
}

#[cfg(feature = "text")]
#[test]
fn shaping_tables_match_bmux_text() {
    assert_eq!(
        blib_fonts::shape::UNICODE_VERSION,
        blib_text::UNICODE_VERSION
    );
}
