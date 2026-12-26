// Source: core/src/mindustry/mod/data/PatchAsset.java
/// UUID.randomUUID(): a version-4 UUID drawn from the operating system CSPRNG.
pub fn random_uuid() -> String {
    uuid::Uuid::new_v4().to_string()
}
