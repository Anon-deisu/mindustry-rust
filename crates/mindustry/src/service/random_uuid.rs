// Source: core/src/mindustry/mod/data/PatchAsset.java
/// UUID.randomUUID(): a version-4 UUID drawn from the operating system CSPRNG.
pub fn random_uuid() -> String {
    uuid::Uuid::new_v4().to_string()
}

// Source: desktop/src/mindustry/desktop/DesktopLauncher.java
/// The Steam edition uses the signed 32-bit account ID as Arc Rand's seed.
pub fn steam_uuid(account_id: i32) -> String {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let mut bytes = [0; 8];
    crate::arc::math::Rand::new(i64::from(account_id)).next_bytes(&mut bytes);
    STANDARD.encode(bytes)
}
