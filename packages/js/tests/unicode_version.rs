//! The generated identifier, property and case tables must use the same Unicode version as
//! `blib_unicode_normalization` (normalization and `Changes_When_NFKC_Casefolded`), so
//! version skew fails CI.

#[test]
fn unicode_versions_agree() {
    assert_eq!(
        blib_js::UNICODE_VERSION,
        blib_unicode_normalization::UNICODE_VERSION
    );
}
