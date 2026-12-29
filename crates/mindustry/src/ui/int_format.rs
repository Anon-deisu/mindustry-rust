// Source: core/src/mindustry/ui/IntFormat.java
use super::bundle::{Bundle, FormatArgument};

pub struct IntFormat {
    text: String,
    builder: String,
    last_value: i32,
    last_value2: i32,
    converter: Box<dyn Fn(i32) -> String>,
}

impl IntFormat {
    pub fn new(text: impl Into<String>) -> Self {
        Self::with_converter(text, |value| value.to_string())
    }
    pub fn with_converter(
        text: impl Into<String>,
        converter: impl Fn(i32) -> String + 'static,
    ) -> Self {
        Self {
            text: text.into(),
            builder: String::new(),
            last_value: i32::MIN,
            last_value2: i32::MIN,
            converter: Box::new(converter),
        }
    }
    pub fn get(&mut self, value: i32, bundle: &Bundle) -> &str {
        if self.last_value != value {
            self.builder = bundle.format(&self.text, &[&(self.converter)(value)]);
        }
        self.last_value = value;
        &self.builder
    }
    pub fn get_two(&mut self, first: i32, second: i32, bundle: &Bundle) -> &str {
        if self.last_value != first || self.last_value2 != second {
            self.builder = bundle.format_values(
                &self.text,
                &[
                    FormatArgument::Integer(i64::from(first)),
                    FormatArgument::Integer(i64::from(second)),
                ],
            );
        }
        self.last_value = first;
        self.last_value2 = second;
        &self.builder
    }
}
