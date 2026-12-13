// Source: core/src/mindustry/net/ValidateException.java
use crate::EntityId;
#[derive(Debug)]
pub struct ValidateException {
    pub player: Option<EntityId>,
    pub message: String,
}
impl std::fmt::Display for ValidateException {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        output.write_str(&self.message)
    }
}
impl std::error::Error for ValidateException {}
impl ValidateException {
    pub fn io(player: impl Into<Option<EntityId>>, message: impl Into<String>) -> std::io::Error {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            Self {
                player: player.into(),
                message: message.into(),
            },
        )
    }
}
