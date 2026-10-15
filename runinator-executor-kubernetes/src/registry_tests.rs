use super::*;
#[test]
fn image_references_follow_oci_registry_defaults() {
    assert_eq!(
        reference("python:3.14").unwrap(),
        (
            "registry-1.docker.io".into(),
            "library/python".into(),
            "3.14".into()
        )
    );
    assert_eq!(
        reference("library/python").unwrap(),
        (
            "registry-1.docker.io".into(),
            "library/python".into(),
            "latest".into()
        )
    );
    assert_eq!(
        reference("localhost:5000/prepared:v1").unwrap(),
        ("localhost:5000".into(), "prepared".into(), "v1".into())
    );
    assert!(reference("python@sha256:bad").is_err());
}

#[test]
fn references_reject_url_path_and_dockerfile_injection() {
    for value in [
        "",
        "https://registry.example/image",
        "registry.example/a/../b",
        "registry.example/%2fsecrets",
        "registry.example/repo:tag\nRUN evil",
        "registry.example/repo:tag?secret",
        "registry.example/repo:tag#fragment",
        "registry.example/repo:",
        "localhost:0/repo",
        "registry.example/repo@sha256:bad",
        "registry.example/repo//child",
        "registry.example/repo:tag@sha256:abc@evil",
    ] {
        assert!(reference(value).is_err(), "{value:?}");
    }
}

#[test]
fn authentication_does_not_forward_credentials_to_arbitrary_https_realms() {
    let registry = "https://registry.example/v2/image/manifests/latest";
    assert!(authentication_realm("https://registry.example/token", registry, true).is_ok());
    assert!(authentication_realm("https://attacker.example/token", registry, true).is_err());
    assert!(authentication_realm("https://registry.example:8443/token", registry, true).is_err());
    assert!(
        authentication_realm("https://user:pass@registry.example/token", registry, true).is_err()
    );
    assert!(authentication_realm("http://registry.example/token", registry, true).is_err());
    assert!(
        authentication_realm(
            "https://auth.docker.io/token",
            "https://registry-1.docker.io/v2/python/manifests/latest",
            true
        )
        .is_ok()
    );
    assert!(
        authentication_realm(
            "http://localhost:5000/token",
            "http://localhost:5000/v2/image/manifests/latest",
            true
        )
        .is_ok()
    );
    assert!(
        authentication_realm(
            "http://localhost:5001/token",
            "http://localhost:5000/v2/image/manifests/latest",
            true
        )
        .is_err()
    );
}

#[tokio::test]
async fn manifest_bytes_must_match_the_returned_digest() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    for valid in [true, false] {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let bytes = br#"{"schemaVersion":2}"#;
        let digest = if valid {
            runinator_hash::sha256_digest(bytes)
        } else {
            format!("sha256:{}", "0".repeat(64))
        };
        let expected = digest.clone();
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buffer = [0u8; 4096];
            let mut length = 0;
            while !buffer[..length]
                .windows(4)
                .any(|bytes| bytes == b"\r\n\r\n")
            {
                assert!(length < buffer.len());
                let count = stream.read(&mut buffer[length..]).await.unwrap();
                assert!(count > 0);
                length += count;
            }
            stream.write_all(format!("HTTP/1.1 200 OK\r\nDocker-Content-Digest: {digest}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",bytes.len()).as_bytes()).await.unwrap();
            stream.write_all(bytes).await.unwrap();
        });
        let mut config = crate::test_support::config();
        config.registry = format!("{address}/prepared");
        config.registry_http = true;
        let result = image_digest(&config, &format!("{address}/prepared:latest")).await;
        server.await.unwrap();
        if valid {
            assert_eq!(result.unwrap(), format!("{address}/prepared@{expected}"));
        } else {
            assert!(result.unwrap_err().to_string().contains("manifest bytes"));
        }
    }
}
