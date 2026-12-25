//! The schema helpers remain usable without arbitrary SQL execution.
#![cfg(not(feature = "raw-sql"))]

use blib_schema_test_utils::{
    assertions::assert_foreign_key_integrity,
    create_empty_in_memory,
    integration_tests::{
        demonstrate_complex_breakpoint_patterns, demonstrate_rollback_functionality,
    },
};

#[blib_async::test]
async fn foreign_key_inspection_preserves_unsupported_errors() {
    let db = create_empty_in_memory().await.unwrap();
    assert_foreign_key_integrity(&*db).await.unwrap();
    let unsupported = blib_schema::checksum_database::ChecksumDatabase::new();
    assert!(matches!(
        assert_foreign_key_integrity(&unsupported).await,
        Err(blib_database::DatabaseError::UnsupportedOperation(_))
    ));
}

#[blib_async::test]
async fn typed_migration_demonstrations_work_without_raw_sql() {
    demonstrate_rollback_functionality().await.unwrap();
    demonstrate_complex_breakpoint_patterns().await.unwrap();
}
