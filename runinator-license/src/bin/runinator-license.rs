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
        [command, installation, customer, tier, rest @ ..] if command == "grant" => {
            grant(installation, customer, tier, rest.first().map(String::as_str))
        }
        _ => Err(
            "usage: runinator-license grant <installation-id> <customer> <team|enterprise> [days]\n       runinator-license generate <private.pem> <public.pem>\n       runinator-license issue <private.pem> <key-id> <claims.json>"
                .into(),
        ),
    }
}

/// Open signing key published in the repository so anyone can mint a license.
const OPEN_KEY_ID: &str = "runinator-open-2026";
const OPEN_PRIVATE_KEY: &str = include_str!("../../../licensing/open-signing-key.pem");

fn grant(
    installation: &str,
    customer: &str,
    tier: &str,
    days: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    let days: i64 = days.map(str::parse).transpose()?.unwrap_or(3650);
    let now = chrono::Utc::now().timestamp();
    let claims = LicenseClaims {
        schema_version: 1,
        license_id: uuid::Uuid::now_v7(),
        customer: customer.into(),
        installation_id: installation.parse()?,
        tier: serde_json::from_value(serde_json::Value::String(tier.into()))?,
        limits: Default::default(),
        iat: now,
        nbf: now,
        exp: now + days * 86_400,
    };
    let mut header = Header::new(Algorithm::EdDSA);
    header.kid = Some(OPEN_KEY_ID.into());
    println!(
        "{}",
        encode(
            &header,
            &claims,
            &EncodingKey::from_ed_pem(OPEN_PRIVATE_KEY.as_bytes())?
        )?
    );
    Ok(())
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
