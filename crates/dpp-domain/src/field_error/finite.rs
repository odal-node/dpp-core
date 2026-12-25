//! The numbers in a value that JSON cannot state.

use std::fmt;

use serde::ser::{self, Serialize, Serializer};

use super::FieldError;

/// One refusal for each number that is infinite or not a number, given a search for the
/// numbers of a value, such as [`numbers`].
///
/// `serde_json` writes such a number as `null`, and a check of the JSON then sees a field
/// that is absent. So it is looked for in the typed value, where it still is one.
pub(crate) fn refuse_non_finite(
    search: impl FnOnce(&dyn Fn(f64) -> bool) -> Vec<String>,
) -> impl Iterator<Item = FieldError> {
    let found = search(&|number| !number.is_finite());
    found.into_iter().map(|field| FieldError {
        field,
        message: "is infinite or not a number, which JSON cannot state".to_owned(),
    })
}

/// The JSON pointer of each `f64` and `f32` in `value` that `wanted` accepts.
pub(crate) fn numbers(value: &impl Serialize, wanted: &dyn Fn(f64) -> bool) -> Vec<String> {
    let mut found = Vec::new();
    #[allow(
        clippy::let_underscore_must_use,
        reason = "the walk refuses nothing; an error is the type's own refusal to be written, \
                  which whoever writes it meets"
    )]
    let _ = value.serialize(Walk {
        at: String::new(),
        wanted,
        found: &mut found,
    });
    found
}

/// Goes through a value as a serializer does, and writes nothing.
struct Walk<'a> {
    at: String,
    wanted: &'a dyn Fn(f64) -> bool,
    found: &'a mut Vec<String>,
}

impl<'a> Walk<'a> {
    fn below(self, name: &str) -> Self {
        let name = name.replace('~', "~0").replace('/', "~1");
        Self {
            at: format!("{}/{name}", self.at),
            ..self
        }
    }

    fn members(self) -> Members<'a> {
        Members {
            walk: self,
            index: 0,
            key: String::new(),
        }
    }
}

/// The members of an object, or the items of an array.
struct Members<'a> {
    walk: Walk<'a>,
    index: usize,
    key: String,
}

impl Members<'_> {
    fn member<T: Serialize + ?Sized>(&mut self, name: &str, value: &T) -> fmt::Result {
        let walk = Walk {
            at: self.walk.at.clone(),
            wanted: self.walk.wanted,
            found: self.walk.found,
        };
        value.serialize(walk.below(name))
    }

    fn item<T: Serialize + ?Sized>(&mut self, value: &T) -> fmt::Result {
        let index = self.index.to_string();
        self.index += 1;
        self.member(&index, value)
    }
}

/// The scalars that are no floating-point number.
macro_rules! passed_over {
    ($($method:ident($($argument:ty),*);)*) => {
        $(fn $method(self, $(_: $argument),*) -> fmt::Result {
            Ok(())
        })*
    };
}

impl<'a> Serializer for Walk<'a> {
    type Ok = ();
    type Error = fmt::Error;
    type SerializeSeq = Members<'a>;
    type SerializeTuple = Members<'a>;
    type SerializeTupleStruct = Members<'a>;
    type SerializeTupleVariant = Members<'a>;
    type SerializeMap = Members<'a>;
    type SerializeStruct = Members<'a>;
    type SerializeStructVariant = Members<'a>;

    fn serialize_f64(self, number: f64) -> fmt::Result {
        if (self.wanted)(number) {
            self.found.push(self.at);
        }
        Ok(())
    }

    fn serialize_f32(self, number: f32) -> fmt::Result {
        self.serialize_f64(number.into())
    }

    passed_over! {
        serialize_bool(bool);
        serialize_i8(i8);
        serialize_i16(i16);
        serialize_i32(i32);
        serialize_i64(i64);
        serialize_u8(u8);
        serialize_u16(u16);
        serialize_u32(u32);
        serialize_u64(u64);
        serialize_char(char);
        serialize_str(&str);
        serialize_bytes(&[u8]);
        serialize_none();
        serialize_unit();
        serialize_unit_struct(&'static str);
        serialize_unit_variant(&'static str, u32, &'static str);
    }

    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> fmt::Result {
        value.serialize(self)
    }

    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        value: &T,
    ) -> fmt::Result {
        value.serialize(self)
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        value: &T,
    ) -> fmt::Result {
        value.serialize(self.below(variant))
    }

    fn serialize_seq(self, _: Option<usize>) -> Result<Members<'a>, fmt::Error> {
        Ok(self.members())
    }

    fn serialize_tuple(self, _: usize) -> Result<Members<'a>, fmt::Error> {
        Ok(self.members())
    }

    fn serialize_tuple_struct(self, _: &'static str, _: usize) -> Result<Members<'a>, fmt::Error> {
        Ok(self.members())
    }

    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<Members<'a>, fmt::Error> {
        Ok(self.below(variant).members())
    }

    fn serialize_map(self, _: Option<usize>) -> Result<Members<'a>, fmt::Error> {
        Ok(self.members())
    }

    fn serialize_struct(self, _: &'static str, _: usize) -> Result<Members<'a>, fmt::Error> {
        Ok(self.members())
    }

    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<Members<'a>, fmt::Error> {
        Ok(self.below(variant).members())
    }
}

/// What the compound traits share: each hands its values to [`Members`] and ends with nothing.
macro_rules! compound {
    ($($of:ident { $($body:tt)* })*) => {
        $(impl ser::$of for Members<'_> {
            type Ok = ();
            type Error = fmt::Error;

            $($body)*

            fn end(self) -> fmt::Result {
                Ok(())
            }
        })*
    };
}

compound! {
    SerializeSeq {
        fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> fmt::Result {
            self.item(value)
        }
    }
    SerializeTuple {
        fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> fmt::Result {
            self.item(value)
        }
    }
    SerializeTupleStruct {
        fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> fmt::Result {
            self.item(value)
        }
    }
    SerializeTupleVariant {
        fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> fmt::Result {
            self.item(value)
        }
    }
    SerializeMap {
        fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> fmt::Result {
            // As `serde_json` writes a key: text as it is, and a number or a bool as text.
            let key = serde_json::to_value(key).map_err(|_| fmt::Error)?;
            self.key = key.as_str().map_or_else(|| key.to_string(), str::to_owned);
            Ok(())
        }

        fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> fmt::Result {
            let key = std::mem::take(&mut self.key);
            self.member(&key, value)
        }
    }
    SerializeStruct {
        fn serialize_field<T: Serialize + ?Sized>(
            &mut self,
            name: &'static str,
            value: &T,
        ) -> fmt::Result {
            self.member(name, value)
        }
    }
    SerializeStructVariant {
        fn serialize_field<T: Serialize + ?Sized>(
            &mut self,
            name: &'static str,
            value: &T,
        ) -> fmt::Result {
            self.member(name, value)
        }
    }
}
