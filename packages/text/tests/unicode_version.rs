//! Every owned Unicode table in the text stack must use the same Unicode version as
//! `blib_unicode_normalization` (and `blib_url`), so version skew fails CI.

#[test]
fn unicode_versions_agree() {
    let expected = blib_unicode_normalization::UNICODE_VERSION;
    assert_eq!(blib_text::UNICODE_VERSION, expected, "blib_text");
    assert_eq!(
        blib_unicode_segmentation::UNICODE_VERSION,
        expected,
        "blib_unicode_segmentation"
    );
    assert_eq!(
        blib_cell_geometry::UNICODE_VERSION,
        expected,
        "blib_cell_geometry"
    );
}
