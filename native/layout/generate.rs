// The engine's layout as data: a crate's `layout.toml` made into the constants its modules
// include. A build script includes this file (`include!`), as does `nextbot2_api`'s tests.
//
// A table of the file is a module's constants; a row is one constant, the same on both
// engines or a value for each:
//
//   [layout]
//   KNOWN_HANDLE = 0x08
//   GET_BODY = { win64 = 49, linux64 = 50 }
//   VISION_CLASS = { win64 = ".?AVIVision@@", linux64 = "7IVision", doc = "IVision's RTTI name." }
//
// A whole number is a `usize` and a string a `&str`. `write` makes `<table>.rs` of each table
// in a directory, holding the built engine's column alone.

/// The engine a build is for: the column of a row it takes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Engine {
    /// GMod's 64-bit Windows server, built by MSVC.
    Win64,
    /// GMod's 64-bit Linux server, built by GCC.
    Linux64,
}

impl Engine {
    /// The engine `name` names in a build's `cfg(engine)`.
    pub fn named(name: &str) -> Option<Engine> {
        match name {
            "win64" => Some(Engine::Win64),
            "linux64" => Some(Engine::Linux64),
            _ => None,
        }
    }
}

/// What a constant holds.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Value {
    /// A slot, an offset, a size or a count: a `usize`.
    Number(u64),
    /// A name: a `&str`.
    Text(String),
}

impl Value {
    fn of(name: &str, column: &str, value: &toml::Value) -> Result<Value, String> {
        match value {
            toml::Value::Integer(number) => u64::try_from(*number)
                .map(Value::Number)
                .map_err(|_| format!("{name}'s {column} is negative: {number}")),
            toml::Value::String(text) => Ok(Value::Text(text.clone())),
            other => Err(format!(
                "{name}'s {column} is not a whole number or a string ({})",
                other.type_str()
            )),
        }
    }

    fn kind(&self) -> &'static str {
        match self {
            Value::Number(_) => "usize",
            Value::Text(_) => "&str",
        }
    }

    fn literal(&self) -> String {
        match self {
            Value::Number(number) => format!("{number:#x}"),
            Value::Text(text) => format!("{text:?}"),
        }
    }
}

/// A constant: its name, each engine's value and what its doc comment says.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Row {
    name: String,
    win64: Value,
    linux64: Value,
    doc: Option<String>,
}

impl Row {
    /// The row `name = value` of a table: one value for both engines, or a table of `win64`
    /// and `linux64` (and `doc`), both of one kind. Anything else is refused, naming it.
    pub fn new(name: &str, value: &toml::Value) -> Result<Row, String> {
        let shouting = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_';
        if !name.starts_with(|c: char| c.is_ascii_uppercase()) || !name.chars().all(shouting) {
            return Err(format!("{name} is not a constant's name"));
        }
        let toml::Value::Table(columns) = value else {
            let both = Value::of(name, "value", value)?;
            return Ok(Row {
                name: name.to_string(),
                win64: both.clone(),
                linux64: both,
                doc: None,
            });
        };
        if let Some(stray) = columns
            .keys()
            .find(|key| !matches!(key.as_str(), "win64" | "linux64" | "doc"))
        {
            return Err(format!("{name} has a key that is no engine's: {stray}"));
        }
        let column = |engine: &str| match columns.get(engine) {
            Some(value) => Value::of(name, engine, value),
            None => Err(format!("{name} has no {engine} value")),
        };
        let (win64, linux64) = (column("win64")?, column("linux64")?);
        if win64.kind() != linux64.kind() {
            return Err(format!(
                "{name} is a {} on win64 and a {} on linux64",
                win64.kind(),
                linux64.kind()
            ));
        }
        let doc = match columns.get("doc") {
            None => None,
            Some(toml::Value::String(doc)) => Some(doc.clone()),
            Some(other) => {
                return Err(format!(
                    "{name}'s doc is not a string ({})",
                    other.type_str()
                ))
            }
        };
        Ok(Row {
            name: name.to_string(),
            win64,
            linux64,
            doc,
        })
    }

    /// Its `pub const`, with `engine`'s value.
    pub fn constant(&self, engine: Engine) -> String {
        let value = match engine {
            Engine::Win64 => &self.win64,
            Engine::Linux64 => &self.linux64,
        };
        let doc = match &self.doc {
            Some(doc) => format!("#[doc = {doc:?}]\n"),
            None => String::new(),
        };
        format!(
            "{doc}pub const {}: {} = {};\n",
            self.name,
            value.kind(),
            value.literal()
        )
    }
}

/// The tables of a layout file, each with its rows: `text` parsed, or why it cannot be.
pub fn tables(text: &str) -> Result<Vec<(String, Vec<Row>)>, String> {
    let file: toml::Table = text.parse().map_err(|e| format!("not TOML: {e}"))?;
    let mut tables = Vec::new();
    for (table, rows) in &file {
        let toml::Value::Table(rows) = rows else {
            return Err(format!("{table} is not a table of constants"));
        };
        let rows: Result<Vec<Row>, String> = rows
            .iter()
            .map(|(name, value)| Row::new(name, value).map_err(|why| format!("[{table}] {why}")))
            .collect();
        tables.push((table.clone(), rows?));
    }
    Ok(tables)
}

/// A table's module text: every row's constant, for `engine`.
pub fn module(rows: &[Row], engine: Engine) -> String {
    rows.iter().map(|row| row.constant(engine)).collect()
}

/// Writes `<table>.rs` into `directory` for each table of the layout file at `path`, for
/// `engine`, and has cargo run the build again when the file changes.
pub fn write(path: &std::path::Path, directory: &std::path::Path, engine: Engine) {
    println!("cargo:rerun-if-changed={}", path.display());
    let text = std::fs::read_to_string(path)
        .unwrap_or_else(|why| panic!("{} cannot be read: {why}", path.display()));
    let tables = tables(&text).unwrap_or_else(|why| panic!("{}: {why}", path.display()));
    for (table, rows) in tables {
        let file = directory.join(format!("{table}.rs"));
        std::fs::write(&file, module(&rows, engine))
            .unwrap_or_else(|why| panic!("{} cannot be written: {why}", file.display()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = r#"
        [layout]
        KNOWN_HANDLE = 0x08
        GET_BODY = { win64 = 49, linux64 = 50 }
        VISION_CLASS = { win64 = ".?AVIVision@@", linux64 = "7IVision", doc = "IVision's \"name\"." }
    "#;

    fn layout() -> Result<Vec<Row>, String> {
        let mut tables = tables(FILE)?;
        assert_eq!(tables.len(), 1);
        let (name, rows) = tables.remove(0);
        assert_eq!(name, "layout");
        Ok(rows)
    }

    #[test]
    fn test_module_takes_the_built_engines_column() -> Result<(), String> {
        let rows = layout()?;
        let win64 = module(&rows, Engine::Win64);
        assert!(
            win64.contains("pub const GET_BODY: usize = 0x31;\n"),
            "{win64}"
        );
        assert!(win64.contains("pub const VISION_CLASS: &str = \".?AVIVision@@\";\n"));
        let linux64 = module(&rows, Engine::Linux64);
        assert!(
            linux64.contains("pub const GET_BODY: usize = 0x32;\n"),
            "{linux64}"
        );
        assert!(linux64.contains("pub const VISION_CLASS: &str = \"7IVision\";\n"));
        Ok(())
    }

    #[test]
    fn test_module_a_plain_value_is_both_engines() -> Result<(), String> {
        let rows = layout()?;
        for engine in [Engine::Win64, Engine::Linux64] {
            assert!(module(&rows, engine).contains("pub const KNOWN_HANDLE: usize = 0x8;\n"));
        }
        Ok(())
    }

    #[test]
    fn test_constant_a_doc_becomes_its_doc_comment() -> Result<(), String> {
        let rows = layout()?;
        let text = module(&rows, Engine::Win64);
        assert!(
            text.contains("#[doc = \"IVision's \\\"name\\\".\"]\npub const VISION_CLASS"),
            "{text}"
        );
        assert!(!text.contains("#[doc = \"\"]"));
        Ok(())
    }

    #[test]
    fn test_tables_refuses_a_row_by_name() {
        let refused = |rows: &str| tables(&format!("[layout]\n{rows}")).unwrap_err();
        assert_eq!(
            refused("A = { win64 = 1 }"),
            "[layout] A has no linux64 value"
        );
        assert_eq!(
            refused("A = { win64 = 1, linux64 = \"one\" }"),
            "[layout] A is a usize on win64 and a &str on linux64"
        );
        assert_eq!(
            refused("A = { win64 = 1, linux64 = 2, linux32 = 3 }"),
            "[layout] A has a key that is no engine's: linux32"
        );
        assert_eq!(refused("A = -1"), "[layout] A's value is negative: -1");
        assert_eq!(
            refused("A = 1.5"),
            "[layout] A's value is not a whole number or a string (float)"
        );
        assert_eq!(
            refused("get_body = 1"),
            "[layout] get_body is not a constant's name"
        );
        assert_eq!(
            refused("A = { win64 = 1, linux64 = 2, doc = 3 }"),
            "[layout] A's doc is not a string (integer)"
        );
    }

    #[test]
    fn test_tables_refuses_what_is_not_a_table_of_constants() {
        assert_eq!(
            tables("GET_BODY = 1").unwrap_err(),
            "GET_BODY is not a table of constants"
        );
        assert!(tables("[layout").unwrap_err().starts_with("not TOML: "));
    }

    #[test]
    fn test_write_makes_each_table_a_file_of_its_constants() -> std::io::Result<()> {
        let directory = std::path::Path::new(env!("OUT_DIR")).join("layout_file_test");
        std::fs::create_dir_all(&directory)?;
        let file = directory.join("layout.toml");
        std::fs::write(
            &file,
            "[body]\nSLOTS = { win64 = 82, linux64 = 83 }\n[known]\nHANDLE = 8\n",
        )?;
        write(&file, &directory, Engine::Linux64);
        assert_eq!(
            std::fs::read_to_string(directory.join("body.rs"))?,
            "pub const SLOTS: usize = 0x53;\n"
        );
        assert_eq!(
            std::fs::read_to_string(directory.join("known.rs"))?,
            "pub const HANDLE: usize = 0x8;\n"
        );
        Ok(())
    }

    #[test]
    fn test_engine_named_knows_the_two_builds() {
        assert_eq!(Engine::named("win64"), Some(Engine::Win64));
        assert_eq!(Engine::named("linux64"), Some(Engine::Linux64));
        assert_eq!(Engine::named("linux32"), None);
    }
}
