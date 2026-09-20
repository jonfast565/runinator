use std::{fs, io::Write, path::Path};

use ed25519_dalek::pkcs8::{EncodePrivateKey, EncodePublicKey};
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use rand::rngs::OsRng;
use runinator_models::licensing::LicenseClaims;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [command, private, public] if command == "generate" => generate(private, public),
        [command, private, key_id, claims] if command == "issue" => {
            issue(private, key_id, claims)
        }
        _ => Err(
            "usage: runinator-license generate <private.pem> <public.pem>\n       runinator-license issue <private.pem> <key-id> <claims.json>"
                .into(),
        ),
    }
}

fn generate(private_path: &str, public_path: &str) -> Result<(), Box<dyn std::error::Error>> {
    let signing = ed25519_dalek::SigningKey::generate(&mut OsRng);
    let private = signing.to_pkcs8_pem(Default::default())?;
    let public = signing
        .verifying_key()
        .to_public_key_pem(Default::default())?;
    write_new(Path::new(private_path), private.as_bytes(), true)?;
    write_new(Path::new(public_path), public.as_bytes(), false)?;
    Ok(())
}

fn issue(
    private_path: &str,
    key_id: &str,
    claims_path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let private = fs::read(private_path)?;
    let claims: LicenseClaims = serde_json::from_slice(&fs::read(claims_path)?)?;
    let mut header = Header::new(Algorithm::EdDSA);
    header.kid = Some(key_id.into());
    println!(
        "{}",
        encode(&header, &claims, &EncodingKey::from_ed_pem(&private)?)?
    );
    Ok(())
}

fn write_new(path: &Path, bytes: &[u8], private: bool) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(bytes)?;
    Ok(())
}
