//! A host's sight, as `engine.NextBotVision(bot, host)` is given it, parsed once into the
//! values a vision is made of ([`Overrides`]): every key one it knows, every value one sight
//! can have, or a [`HostError`] naming the key, which the binding raises in Lua (the host's
//! mistake). Nothing past here checks them again.
//!
//! The host is read through [`HostTable`], so the parse is plain Rust: the binding reads
//! Lua's table, a test a map.

use super::vision::{Distance, FieldOfView, Hostility, Overrides, Pacing, Seconds, Threats};
use super::world::Disposition;
use std::fmt;

/// Every key a host may have: what the binding reads itself, then what [`parse`] does.
pub const KEYS: [&str; 14] = [
    "world",
    "opinion",
    "track",
    "cullByPVS",
    "reaction",
    "memory",
    "range",
    "fieldOfView",
    "noticeNear",
    "hostility",
    "threats",
    "pacing",
    "defaultDisposition",
    "allyDisposition",
];

/// A host's value, as much of it as the parse reads.
#[derive(Clone, Debug, PartialEq)]
pub enum HostValue {
    Nil,
    Number(f64),
    Text(String),
    Bool(bool),
    Table,
    /// A function, userdata, or anything else.
    Other,
}

impl fmt::Display for HostValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HostValue::Nil => write!(f, "nil"),
            HostValue::Number(n) => write!(f, "{n}"),
            HostValue::Text(s) => write!(f, "{s:?}"),
            HostValue::Bool(b) => write!(f, "{b}"),
            HostValue::Table => write!(f, "a table"),
            HostValue::Other => write!(f, "a value of another type"),
        }
    }
}

/// A host: its keys, and the value at each.
pub trait HostTable {
    /// Every key it has, a key that is not a string as its Lua `tostring`.
    fn keys(&self) -> Vec<String>;
    /// Its value at `key`; nil where it has none.
    fn value(&self, key: &str) -> HostValue;
}

/// Why a host was refused: the host's mistake, told to it in Lua.
#[derive(Clone, Debug, PartialEq)]
pub enum HostError {
    /// A key that is not one of [`KEYS`].
    Unknown(String),
    /// A key whose value is not what it must be.
    Wrong {
        key: &'static str,
        wanted: &'static str,
        got: HostValue,
    },
}

impl fmt::Display for HostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HostError::Unknown(key) => write!(f, "host.{key} is not a key of a NextBot's sight"),
            HostError::Wrong { key, wanted, got } => write!(f, "host.{key} is {wanted}, not {got}"),
        }
    }
}

/// `key`'s value made by `make`, none where the host has none: a value `make` refuses, or one
/// that is not a number, is wrong (`wanted` says what it must be).
fn number<T>(
    host: &dyn HostTable,
    key: &'static str,
    wanted: &'static str,
    make: impl Fn(f64) -> Option<T>,
) -> Result<Option<T>, HostError> {
    let got = host.value(key);
    match got {
        HostValue::Nil => Ok(None),
        HostValue::Number(n) => make(n)
            .map(Some)
            .ok_or(HostError::Wrong { key, wanted, got }),
        got => Err(HostError::Wrong { key, wanted, got }),
    }
}

/// What a disposition must be.
const DISPOSITION: &str = "a disposition (D_HT, D_FR, D_LI or D_NU)";

/// The disposition Source's whole number `n` names.
pub fn disposition(n: f64) -> Option<Disposition> {
    if n.fract() != 0.0 {
        return None;
    }
    Disposition::from_engine(n as i32)
}

fn threats(host: &dyn HostTable) -> Result<Option<Threats>, HostError> {
    match host.value("threats") {
        HostValue::Nil => Ok(None),
        HostValue::Text(word) if word == "opinion" => Ok(Some(Threats::Opinion)),
        HostValue::Text(word) if word == "ranked" => Ok(Some(Threats::Ranked)),
        got => Err(HostError::Wrong {
            key: "threats",
            wanted: "\"opinion\" or \"ranked\"",
            got,
        }),
    }
}

fn pacing(host: &dyn HostTable) -> Result<Option<Pacing>, HostError> {
    match host.value("pacing") {
        HostValue::Nil => Ok(None),
        HostValue::Text(word) if word == "opinion" => Ok(Some(Pacing::Opinion)),
        HostValue::Text(word) if word == "set" => Ok(Some(Pacing::Set)),
        got => Err(HostError::Wrong {
            key: "pacing",
            wanted: "\"opinion\" or \"set\"",
            got,
        }),
    }
}

fn hostility(host: &dyn HostTable) -> Result<Option<Hostility>, HostError> {
    match host.value("hostility") {
        HostValue::Nil => Ok(None),
        HostValue::Text(word) if word == "opinion" => Ok(Some(Hostility::Opinion)),
        HostValue::Text(word) if word == "teams" => Ok(Some(Hostility::Teams)),
        HostValue::Text(word) if word == "relations" => Ok(Some(Hostility::Relations)),
        got => Err(HostError::Wrong {
            key: "hostility",
            wanted: "\"opinion\", \"teams\" or \"relations\"",
            got,
        }),
    }
}

/// What `host` says of its bot's sight in place of the base's, or why it cannot be.
pub fn parse(host: &dyn HostTable) -> Result<Overrides, HostError> {
    if let Some(unknown) = host
        .keys()
        .into_iter()
        .find(|k| !KEYS.contains(&k.as_str()))
    {
        return Err(HostError::Unknown(unknown));
    }
    Ok(Overrides {
        reaction: number(host, "reaction", "seconds, 0 or more", Seconds::new)?,
        memory: number(host, "memory", "seconds, 0 or more", Seconds::new)?,
        range: number(host, "range", "units, more than 0", |d| {
            Distance::positive(d as f32)
        })?,
        field_of_view: number(host, "fieldOfView", "degrees more than 0 up to 360", |f| {
            FieldOfView::new(f as f32)
        })?,
        notice_near: number(host, "noticeNear", "units, 0 or more", |d| {
            Distance::new(d as f32)
        })?,
        hostility: hostility(host)?,
        threats: threats(host)?,
        pacing: pacing(host)?,
        default_disposition: number(host, "defaultDisposition", DISPOSITION, disposition)?,
        ally_disposition: number(host, "allyDisposition", DISPOSITION, disposition)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// A host as a map, in place of Lua's table.
    struct Fake(BTreeMap<&'static str, HostValue>);

    impl HostTable for Fake {
        fn keys(&self) -> Vec<String> {
            self.0.keys().map(|k| k.to_string()).collect()
        }
        fn value(&self, key: &str) -> HostValue {
            self.0.get(key).cloned().unwrap_or(HostValue::Nil)
        }
    }

    fn host(fields: &[(&'static str, HostValue)]) -> Fake {
        Fake(fields.iter().cloned().collect())
    }

    fn number(n: f64) -> HostValue {
        HostValue::Number(n)
    }

    /// What the binding reads itself, which a host always has.
    fn plumbing() -> Vec<(&'static str, HostValue)> {
        vec![
            ("world", HostValue::Table),
            ("opinion", HostValue::Table),
            ("track", HostValue::Table),
            ("cullByPVS", HostValue::Bool(true)),
        ]
    }

    #[test]
    fn test_parse_a_host_saying_nothing_of_its_sight_keeps_the_bases() {
        assert_eq!(parse(&host(&plumbing())), Ok(Overrides::default()));
    }

    #[test]
    fn test_parse_takes_each_said_as_its_value() {
        let mut fields = plumbing();
        fields.extend([
            ("reaction", number(0.3)),
            ("memory", number(12.0)),
            ("range", number(3000.0)),
            ("fieldOfView", number(90.0)),
            ("noticeNear", number(0.0)),
            ("hostility", HostValue::Text("teams".into())),
        ]);
        let overrides = parse(&host(&fields)).expect("a host sight can have");
        assert_eq!(overrides.reaction.map(Seconds::get), Some(0.3));
        assert_eq!(overrides.memory.map(Seconds::get), Some(12.0));
        assert_eq!(overrides.range.map(Distance::get), Some(3000.0));
        assert_eq!(
            overrides.field_of_view.map(FieldOfView::degrees),
            Some(90.0)
        );
        assert_eq!(
            overrides.notice_near.map(Distance::get),
            Some(0.0),
            "none: nothing out of sight"
        );
        assert_eq!(overrides.hostility, Some(Hostility::Teams));
    }

    #[test]
    fn test_parse_takes_relations_hostility_and_its_dispositions() {
        let mut fields = plumbing();
        fields.extend([
            ("hostility", HostValue::Text("relations".into())),
            ("defaultDisposition", number(1.0)),
            ("allyDisposition", number(3.0)),
        ]);
        let overrides = parse(&host(&fields)).expect("D_HT and D_LI");
        assert_eq!(overrides.hostility, Some(Hostility::Relations));
        let mut ranked = plumbing();
        ranked.push(("threats", HostValue::Text("ranked".into())));
        assert_eq!(
            parse(&host(&ranked)).map(|o| o.threats),
            Ok(Some(Threats::Ranked))
        );
        let mut set = plumbing();
        set.push(("pacing", HostValue::Text("set".into())));
        assert_eq!(parse(&host(&set)).map(|o| o.pacing), Ok(Some(Pacing::Set)));
        ranked.push(("threats", HostValue::Text("loudest".into())));
        assert!(matches!(
            parse(&host(&ranked)),
            Err(HostError::Wrong { key: "threats", .. })
        ));
        assert_eq!(overrides.default_disposition, Some(Disposition::Hate));
        assert_eq!(overrides.ally_disposition, Some(Disposition::Like));
        for refused in [0.0, 5.0, 1.5] {
            let mut fields = plumbing();
            fields.push(("defaultDisposition", number(refused)));
            assert!(
                matches!(
                    parse(&host(&fields)),
                    Err(HostError::Wrong {
                        key: "defaultDisposition",
                        ..
                    })
                ),
                "{refused}: D_ER, none, or not whole"
            );
        }
    }

    #[test]
    fn test_parse_refuses_a_key_it_does_not_know_naming_it() {
        let mut fields = plumbing();
        fields.push(("fov", number(90.0)));
        assert_eq!(parse(&host(&fields)), Err(HostError::Unknown("fov".into())));
    }

    #[test]
    fn test_parse_refuses_what_sight_cannot_be_naming_the_key() {
        let cases: [(&'static str, HostValue); 8] = [
            ("reaction", number(-1.0)),
            ("memory", number(f64::NAN)),
            ("range", number(0.0)),
            ("noticeNear", number(-5.0)),
            ("fieldOfView", number(400.0)),
            ("reaction", HostValue::Text("fast".into())),
            ("hostility", HostValue::Text("friends".into())),
            ("hostility", number(1.0)),
        ];
        for (key, value) in cases {
            let mut fields = plumbing();
            fields.push((key, value.clone()));
            match parse(&host(&fields)) {
                Err(HostError::Wrong { key: named, .. }) => assert_eq!(named, key, "{value:?}"),
                other => panic!("{key} = {value:?}: {other:?}"),
            }
        }
    }

    #[test]
    fn test_host_error_says_the_key_what_it_wants_and_what_it_got() {
        let mut fields = plumbing();
        fields.push(("fieldOfView", number(400.0)));
        let why = parse(&host(&fields)).expect_err("past all the way round");
        assert_eq!(
            why.to_string(),
            "host.fieldOfView is degrees more than 0 up to 360, not 400"
        );
        assert_eq!(
            HostError::Unknown("fov".into()).to_string(),
            "host.fov is not a key of a NextBot's sight"
        );
    }
}
