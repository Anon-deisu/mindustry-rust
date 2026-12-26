// Source: core/src/mindustry/io/JsonIO.java
// Source: Arc/arc-core/src/arc/util/serialization/UBJsonReader.java
// Source: Arc/arc-core/src/arc/util/serialization/UBJsonWriter.java
//! JsonIO.writeBytes/readBytes use the shared Arc codec without a length prefix.
use super::data::{Reads, Writes};
use crate::arc::settings::{decode_ubjson_value_prefix, encode_ubjson};
use serde::de::{self, DeserializeOwned, DeserializeSeed, IntoDeserializer, Visitor};
use std::io::{self, Write};

pub use crate::arc::settings::UbjsonValue;

pub fn write<W: Write>(output: &mut Writes<W>, value: &serde_json::Value) -> io::Result<()> {
    write_serialized(output, value)
}

pub fn write_serialized<W: Write, T: ?Sized + serde::Serialize>(
    output: &mut Writes<W>,
    value: &T,
) -> io::Result<()> {
    output.write_all(&encode_ubjson(value)?)
}

pub fn read(input: &mut Reads<&[u8]>) -> io::Result<serde_json::Value> {
    read_value(input)?.into_json()
}

pub fn read_value(input: &mut Reads<&[u8]>) -> io::Result<UbjsonValue> {
    let (value, consumed) = decode_ubjson_value_prefix(input.get_ref())?;
    input.skip_bytes(consumed)?;
    Ok(value)
}

/// Adapts the existing Arc DOM directly, retaining non-finite floating-point values.
pub fn deserialize<T: DeserializeOwned>(value: UbjsonValue) -> io::Result<T> {
    T::deserialize(ValueDeserializer(value))
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

struct ValueDeserializer(UbjsonValue);
type Error = de::value::Error;

impl<'de> IntoDeserializer<'de, Error> for ValueDeserializer {
    type Deserializer = Self;
    fn into_deserializer(self) -> Self {
        self
    }
}

impl<'de> de::Deserializer<'de> for ValueDeserializer {
    type Error = Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        match self.0 {
            UbjsonValue::Null => visitor.visit_unit(),
            UbjsonValue::Bool(value) => visitor.visit_bool(value),
            UbjsonValue::Integer(value) => visitor.visit_i64(value),
            UbjsonValue::Float(value) => visitor.visit_f64(value),
            UbjsonValue::String(value) => visitor.visit_string(value),
            UbjsonValue::Array(values) => visitor.visit_seq(de::value::SeqDeserializer::new(
                values.into_iter().map(ValueDeserializer),
            )),
            UbjsonValue::Object(values) => visitor.visit_map(de::value::MapDeserializer::new(
                values
                    .into_iter()
                    .map(|(key, value)| (key, ValueDeserializer(value))),
            )),
        }
    }
    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        match self.0 {
            UbjsonValue::Null => visitor.visit_none(),
            _ => visitor.visit_some(self),
        }
    }
    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        visitor: V,
    ) -> Result<V::Value, Error> {
        visitor.visit_newtype_struct(self)
    }
    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        let (variant, value) = match self.0 {
            UbjsonValue::String(variant) => (variant, None),
            UbjsonValue::Object(mut values) if values.len() == 1 => {
                let (variant, value) = values.pop().unwrap();
                (variant, Some(value))
            }
            _ => {
                return Err(de::Error::custom(
                    "Expected a UBJSON enum name or single-entry object",
                ));
            }
        };
        visitor.visit_enum(EnumDeserializer { variant, value })
    }
    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 u8 u16 u32 u64 f32 f64 char str string
        bytes byte_buf unit unit_struct seq tuple tuple_struct map struct identifier ignored_any
    }
}

struct EnumDeserializer {
    variant: String,
    value: Option<UbjsonValue>,
}
impl<'de> de::EnumAccess<'de> for EnumDeserializer {
    type Error = Error;
    type Variant = VariantDeserializer;
    fn variant_seed<V: DeserializeSeed<'de>>(
        self,
        seed: V,
    ) -> Result<(V::Value, Self::Variant), Error> {
        let variant = seed.deserialize(self.variant.into_deserializer())?;
        Ok((variant, VariantDeserializer(self.value)))
    }
}
struct VariantDeserializer(Option<UbjsonValue>);
impl<'de> de::VariantAccess<'de> for VariantDeserializer {
    type Error = Error;
    fn unit_variant(self) -> Result<(), Error> {
        match self.0 {
            None | Some(UbjsonValue::Null) => Ok(()),
            _ => Err(de::Error::custom("Expected a unit UBJSON enum variant")),
        }
    }
    fn newtype_variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<T::Value, Error> {
        let value = self
            .0
            .ok_or_else(|| <Error as de::Error>::custom("Expected a UBJSON enum value"))?;
        seed.deserialize(ValueDeserializer(value))
    }
    fn tuple_variant<V: Visitor<'de>>(self, _length: usize, visitor: V) -> Result<V::Value, Error> {
        let value = self
            .0
            .ok_or_else(|| <Error as de::Error>::custom("Expected a UBJSON tuple variant"))?;
        de::Deserializer::deserialize_any(ValueDeserializer(value), visitor)
    }
    fn struct_variant<V: Visitor<'de>>(
        self,
        _fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        let value = self
            .0
            .ok_or_else(|| <Error as de::Error>::custom("Expected a UBJSON struct variant"))?;
        de::Deserializer::deserialize_any(ValueDeserializer(value), visitor)
    }
}
