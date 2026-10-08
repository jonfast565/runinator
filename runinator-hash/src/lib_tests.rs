use super::*;

#[test]
fn hashes_bytes_and_renders_the_canonical_digest() {
    assert_eq!(sha256(b"hello").len(), 32);
    assert_eq!(
        sha256_hex(b"hello"),
        "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
    );
    assert_eq!(
        sha256_digest(b"hello"),
        digest_from_hex(&sha256_hex(b"hello"))
    );
}

#[test]
fn parses_and_validates_only_prefixed_sha256_values() {
    let digest = sha256_digest(b"hello");
    assert_eq!(parse_digest(&digest).unwrap().len(), 32);
    assert_eq!(hex_part(&digest), sha256_hex(b"hello"));
    assert!(is_valid_digest(&digest));
    assert!(!is_valid_digest(hex_part(&digest)));
    assert!(is_valid_hex(hex_part(&digest)));
    assert!(is_valid_lowercase_hex(hex_part(&digest)));
    assert!(!is_valid_lowercase_hex(
        &hex_part(&digest).to_ascii_uppercase()
    ));
    assert!(!is_valid_digest("sha256:short"));
}

#[test]
fn parses_hex_bytes_with_distinct_case_contracts() {
    let lowercase = "abcdef0123456789".repeat(4);
    let uppercase = lowercase.to_ascii_uppercase();
    let expected = [0xab, 0xcd, 0xef, 0x01, 0x23, 0x45, 0x67, 0x89].repeat(4);

    assert_eq!(parse_hex(&lowercase).unwrap().as_slice(), expected);
    assert_eq!(parse_hex(&uppercase), parse_hex(&lowercase));
    assert_eq!(parse_lowercase_hex(&lowercase), parse_hex(&lowercase));
    assert_eq!(parse_lowercase_hex(&uppercase), None);
    assert!(is_valid_hex(&uppercase));
    assert!(!is_valid_lowercase_hex(&uppercase));

    let digest = format!("sha256:{uppercase}");
    assert_eq!(parse_digest(&digest), parse_hex(&lowercase));
    assert!(is_valid_digest(&digest));
    assert_eq!(parse_lowercase_digest(&digest), None);
    assert_eq!(
        parse_lowercase_digest(&format!("sha256:{lowercase}")),
        parse_hex(&lowercase)
    );
}

#[test]
fn rejects_invalid_hex_lengths_characters_and_prefixes() {
    for value in [
        String::new(),
        "a".repeat(63),
        "a".repeat(65),
        format!("{}g", "a".repeat(63)),
        format!("{} ", "a".repeat(63)),
        "é".repeat(32),
    ] {
        assert_eq!(parse_hex(&value), None);
        assert_eq!(parse_lowercase_hex(&value), None);
        assert!(!is_valid_hex(&value));
        assert!(!is_valid_lowercase_hex(&value));
        let digest = format!("sha256:{value}");
        assert_eq!(parse_digest(&digest), None);
        assert_eq!(parse_lowercase_digest(&digest), None);
        assert!(!is_valid_digest(&digest));
    }

    let hex = "a".repeat(64);
    for value in [
        hex.clone(),
        format!("SHA256:{hex}"),
        format!("sha256:sha256:{hex}"),
    ] {
        assert_eq!(parse_digest(&value), None);
        assert_eq!(parse_lowercase_digest(&value), None);
        assert!(!is_valid_digest(&value));
    }
}

#[test]
fn formatting_and_prefix_removal_do_not_validate_hex() {
    assert_eq!(digest_from_hex("AB-invalid"), "sha256:ab-invalid");
    assert_eq!(digest_from_hex(""), "sha256:");
    assert_eq!(hex_part("sha256:invalid"), "invalid");
    assert_eq!(hex_part("SHA256:invalid"), "SHA256:invalid");
    assert_eq!(hex_part("sha256:sha256:invalid"), "sha256:invalid");
}

#[test]
fn incremental_and_bounded_reader_hashes_match_the_known_vector() {
    let mut hasher = Sha256Hasher::new();
    hasher.update(b"he");
    hasher.update(b"llo");
    assert_eq!(hasher.finalize(), sha256(b"hello"));
    let mut reader = std::io::Cursor::new(vec![b'a'; 200_000]);
    assert_eq!(
        sha256_reader(&mut reader).unwrap(),
        sha256(&vec![b'a'; 200_000])
    );
    assert_eq!(sha256_reader(&mut std::io::empty()).unwrap(), sha256(b""));
}
#[test]
fn hmac_rfc4231_and_unicode_signature_rejection() {
    let expected = "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7";
    let key = [0x0b; 20];
    assert_eq!(hex::encode(hmac_sha256(&key, b"Hi There")), expected);
    assert!(verify_hmac_sha256_hex(&key, b"Hi There", expected));
    assert!(verify_hmac_sha256_hex(
        &key,
        b"Hi There",
        &format!("sha256={}", expected.to_uppercase())
    ));
    for signature in ["aéa", "🙂", "a", "", "sha256=invalid"] {
        assert!(!verify_hmac_sha256_hex(&key, b"Hi There", signature));
    }
    assert!(!verify_hmac_sha256_hex(&key, b"different", expected));
    assert!(constant_time_eq(b"same", b"same"));
    assert!(!constant_time_eq(b"same", b"samf"));
    assert!(!constant_time_eq(b"a", b"aa"));
}
#[test]
fn digest_encodings_and_stable_fnv_match_existing_contracts() {
    let digest = sha256_hex(b"hello");
    let encoded = sha256_hex_to_base64(&digest).unwrap();
    assert_eq!(sha256_from_checksum_header(&encoded), Some(digest.clone()));
    assert_eq!(
        sha256_from_checksum_header(&digest.to_uppercase()),
        Some(digest)
    );
    assert_eq!(sha256_from_checksum_header("aGVsbG8="), None);
    assert_eq!(fnv1a_63("hello"), 0x2430_d846_80aa_bd0b);
}

#[test]
fn reader_budgets_and_writer_partial_writes_hash_exactly_the_bytes_processed() {
    let mut reader = std::io::Cursor::new(b"abcdef".to_vec());
    assert_eq!(crate::sha256_reader_bounded(&mut reader, 3).unwrap(), None);
    assert_eq!(reader.position(), 4);
    let mut reader = std::io::Cursor::new(b"abc".to_vec());
    assert_eq!(
        crate::sha256_reader_bounded(&mut reader, 3).unwrap(),
        Some(crate::sha256(b"abc"))
    );
    let mut output = [0u8; 2];
    let mut writer = crate::Sha256Writer::new(&mut output[..]);
    assert_eq!(std::io::Write::write(&mut writer, b"abc").unwrap(), 2);
    assert_eq!(writer.digest(), crate::sha256(b"ab"));
    assert_eq!(&output, b"ab");
    assert_eq!(
        crate::blake3(b"abc").to_hex().as_str(),
        "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85"
    );
}

#[test]
fn polynomial_hash_preserves_the_existing_rollout_vectors() {
    assert_eq!(crate::polynomial64(b"", 1099511628211), 0);
    assert_eq!(
        crate::polynomial64(b"abc", 1099511628211),
        0x014a08000118b972
    );
    assert_eq!(
        crate::polynomial64("é".as_bytes(), 1099511628211),
        0x0000c30000014c02
    );
    assert_eq!(
        crate::polynomial64(b"\"alice\"", 1099511628211),
        0x26d23f6378252900
    );
}
