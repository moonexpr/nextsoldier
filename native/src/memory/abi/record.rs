//! The layout records (`layout/*.json`, written by `.workbench/bin/nextbot_layout.py`), read by
//! the tests that hold the slot modules to them: a small JSON reader, enough for what the records
//! hold (objects, arrays, strings without escapes beyond `\"` and `\\`, whole numbers, booleans,
//! null), so no JSON crate is a dependency.

use crate::memory::rtti::Class;
use std::error::Error;

/// A JSON value.
#[derive(Debug, PartialEq)]
pub(crate) enum Json {
    Object(Vec<(String, Json)>),
    Array(Vec<Json>),
    Text(String),
    Number(f64),
    Other,
}

impl Json {
    /// The member `key` of an object.
    pub(crate) fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(members) => members.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// An object's keys, in order.
    pub(crate) fn keys(&self) -> impl Iterator<Item = &str> {
        let members: &[(String, Json)] = match self {
            Json::Object(members) => members,
            _ => &[],
        };
        members.iter().map(|(k, _)| k.as_str())
    }

    /// An array's items (none for anything else).
    pub(crate) fn items(&self) -> &[Json] {
        match self {
            Json::Array(items) => items,
            _ => &[],
        }
    }

    /// A whole number.
    pub(crate) fn number(&self) -> Option<i64> {
        match self {
            Json::Number(n) if n.fract() == 0.0 => Some(*n as i64),
            _ => None,
        }
    }

    /// A string.
    pub(crate) fn text(&self) -> Option<&str> {
        match self {
            Json::Text(text) => Some(text),
            _ => None,
        }
    }
}

/// The record's names for the classes it holds.
pub(crate) const RECORD_CLASSES: [(&str, Class); 18] = [
    ("INextBotEventResponder", Class::EventResponder),
    ("IContextualQuery", Class::ContextualQuery),
    ("INextBotComponent", Class::Component),
    ("INextBot", Class::NextBot),
    ("IIntention", Class::Intention),
    ("CLuaNextBotIntention", Class::LuaNextBotIntention),
    ("IVision", Class::Vision),
    ("CLuaNextBotVision", Class::LuaNextBotVision),
    ("IBody", Class::Body),
    ("CLuaNextBotBody", Class::LuaNextBotBody),
    ("CKnownEntity", Class::KnownEntity),
    ("Action", Class::Action),
    ("CLuaBehaviour", Class::LuaBehaviour),
    ("Behavior", Class::Behavior),
    ("CLuaNextBot", Class::LuaNextBot),
    ("NextBotPlayer", Class::NextBotPlayer),
    ("CBaseEntity", Class::BaseEntity),
    ("CGlobalEntityList", Class::GlobalEntityList),
];

/// The record `layout/<file>`, parsed.
pub(crate) fn read(file: &str) -> Result<Json, Box<dyn Error>> {
    let path = format!("{}/layout/{file}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path)?;
    let mut reader = Reader {
        bytes: text.as_bytes(),
        at: 0,
    };
    let value = reader.value()?;
    reader.space();
    if reader.at != reader.bytes.len() {
        return Err(format!("{path}: text after the value at {}", reader.at).into());
    }
    Ok(value)
}

struct Reader<'t> {
    bytes: &'t [u8],
    at: usize,
}

impl Reader<'_> {
    fn space(&mut self) {
        while self.bytes.get(self.at).is_some_and(u8::is_ascii_whitespace) {
            self.at += 1;
        }
    }

    fn expect(&mut self, byte: u8) -> Result<(), Box<dyn Error>> {
        self.space();
        if self.bytes.get(self.at) != Some(&byte) {
            return Err(format!("expected {:?} at {}", byte as char, self.at).into());
        }
        self.at += 1;
        Ok(())
    }

    fn value(&mut self) -> Result<Json, Box<dyn Error>> {
        self.space();
        match self.bytes.get(self.at).ok_or("the text ends")? {
            b'{' => {
                self.at += 1;
                let mut members = Vec::new();
                self.space();
                if self.bytes.get(self.at) == Some(&b'}') {
                    self.at += 1;
                    return Ok(Json::Object(members));
                }
                loop {
                    self.space();
                    let key = self.text()?;
                    self.expect(b':')?;
                    members.push((key, self.value()?));
                    self.space();
                    match self.bytes.get(self.at) {
                        Some(b',') => self.at += 1,
                        Some(b'}') => {
                            self.at += 1;
                            return Ok(Json::Object(members));
                        }
                        _ => return Err(format!("expected , or }} at {}", self.at).into()),
                    }
                }
            }
            b'[' => {
                self.at += 1;
                let mut items = Vec::new();
                self.space();
                if self.bytes.get(self.at) == Some(&b']') {
                    self.at += 1;
                    return Ok(Json::Array(items));
                }
                loop {
                    items.push(self.value()?);
                    self.space();
                    match self.bytes.get(self.at) {
                        Some(b',') => self.at += 1,
                        Some(b']') => {
                            self.at += 1;
                            return Ok(Json::Array(items));
                        }
                        _ => return Err(format!("expected , or ] at {}", self.at).into()),
                    }
                }
            }
            b'"' => Ok(Json::Text(self.text()?)),
            _ => {
                let start = self.at;
                while self
                    .bytes
                    .get(self.at)
                    .is_some_and(|b| b.is_ascii_alphanumeric() || b"+-.".contains(b))
                {
                    self.at += 1;
                }
                let word = std::str::from_utf8(&self.bytes[start..self.at])?;
                match word {
                    "true" | "false" | "null" => Ok(Json::Other),
                    _ => Ok(Json::Number(word.parse()?)),
                }
            }
        }
    }

    fn text(&mut self) -> Result<String, Box<dyn Error>> {
        self.expect(b'"')?;
        let mut text = Vec::new();
        loop {
            match *self.bytes.get(self.at).ok_or("a string runs to the end")? {
                b'"' => break,
                b'\\' => {
                    self.at += 1;
                    text.push(*self.bytes.get(self.at).ok_or("an escape at the end")?);
                }
                byte => text.push(byte),
            }
            self.at += 1;
        }
        self.at += 1;
        Ok(String::from_utf8(text)?)
    }
}
