//! streamed upload verification and temporary-file cleanup.

use super::*;

#[tokio::test]
async fn verifies_digest_without_losing_spool_cleanup() {
    let client = S3BlobClient::new(BlobClientConfig {
        endpoint: "http://127.0.0.1:1/".into(),
        region: "us-east-1".into(),
        credential: None,
    })
    .unwrap();
    let mut body = std::io::Cursor::new(b"upload".to_vec());
    let spool = client.spool(&mut body, Some(6)).await.unwrap();
    let path = spool.path.to_path_buf();
    let actual = runinator_blob_core::sha256_hex(b"upload");
    assert_eq!(spool.size, 6);
    assert_eq!(spool.sha256, actual);
    spool.verify_digest(None).unwrap();
    spool
        .verify_digest(Some(&actual.to_ascii_uppercase()))
        .unwrap();
    assert!(matches!(
        spool.verify_digest(Some("wrong")),
        Err(BlobError::DigestMismatch { expected, actual: digest })
            if expected == "wrong" && digest == actual
    ));
    assert!(path.exists());
    drop(spool);
    assert!(!path.exists());
}
