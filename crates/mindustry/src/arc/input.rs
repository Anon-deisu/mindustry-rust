// Source: Arc/arc-core/src/arc/Input.java (TextInput)

/// The native dialogue's value parameters. The application keeps the accepted
/// and cancelled callbacks with the actor or menu that requested the input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextInput {
    pub multiline: bool,
    pub allow_empty: bool,
    pub title: String,
    pub text: String,
    pub message: String,
    pub numeric: bool,
    pub max_length: i32,
}

impl Default for TextInput {
    fn default() -> Self {
        Self {
            multiline: false,
            allow_empty: true,
            title: String::new(),
            text: String::new(),
            message: String::new(),
            numeric: false,
            max_length: -1,
        }
    }
}
