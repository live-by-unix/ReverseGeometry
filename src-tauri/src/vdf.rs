//! Minimal parser for Steam's KeyValues VDF format.
//! Supports objects, strings, and the quoted/unquoted forms Steam emits.

#[derive(Debug, Clone, PartialEq)]
pub enum VdfValue {
    Object(Vec<(String, VdfValue)>),
    String(String),
}

impl VdfValue {
    pub fn get(&self, key: &str) -> Option<&VdfValue> {
        match self {
            VdfValue::Object(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn get_str(&self, key: &str) -> Option<&str> {
        match self.get(key) {
            Some(VdfValue::String(s)) => Some(s),
            _ => None,
        }
    }

    pub fn as_object(&self) -> Option<&[(String, VdfValue)]> {
        match self {
            VdfValue::Object(e) => Some(e),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            VdfValue::String(s) => Some(s),
            _ => None,
        }
    }
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(s: &'a str) -> Self {
        Self {
            bytes: s.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b' ' | b'\t' | b'\r' | b'\n' => self.pos += 1,
                b'/' if self.pos + 1 < self.bytes.len() && self.bytes[self.pos + 1] == b'/' => {
                    while self.pos < self.bytes.len() && self.bytes[self.pos] != b'\n' {
                        self.pos += 1;
                    }
                }
                _ => break,
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn expect(&mut self, b: u8) -> Result<(), String> {
        self.skip_ws();
        if self.peek() == Some(b) {
            self.pos += 1;
            Ok(())
        } else {
            Err(format!("expected '{}' at offset {}", b as char, self.pos))
        }
    }

    fn read_token(&mut self) -> Result<String, String> {
        self.skip_ws();
        match self.peek() {
            Some(b'"') => {
                self.pos += 1;
                let mut out = String::new();
                while let Some(c) = self.peek() {
                    self.pos += 1;
                    if c == b'"' {
                        return Ok(out);
                    }
                    if c == b'\\' {
                        if let Some(e) = self.peek() {
                            self.pos += 1;
                            match e {
                                b'n' => out.push('\n'),
                                b't' => out.push('\t'),
                                b'"' => out.push('"'),
                                b'\\' => out.push('\\'),
                                other => {
                                    out.push('\\');
                                    out.push(other as char);
                                }
                            }
                        }
                    } else {
                        out.push(c as char);
                    }
                }
                Err("unterminated string".into())
            }
            Some(_) => {
                let start = self.pos;
                while let Some(c) = self.peek() {
                    if c.is_ascii_whitespace() || c == b'{' || c == b'}' {
                        break;
                    }
                    self.pos += 1;
                }
                if start == self.pos {
                    return Err(format!("unexpected character at offset {}", self.pos));
                }
                Ok(String::from_utf8_lossy(&self.bytes[start..self.pos]).into_owned())
            }
            None => Err("unexpected end of input".into()),
        }
    }

    fn parse_object(&mut self) -> Result<VdfValue, String> {
        self.expect(b'{')?;
        let mut entries = Vec::new();
        loop {
            self.skip_ws();
            match self.peek() {
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(VdfValue::Object(entries));
                }
                Some(_) => {
                    let key = self.read_token()?;
                    self.skip_ws();
                    let value = match self.peek() {
                        Some(b'{') => self.parse_object()?,
                        Some(_) => VdfValue::String(self.read_token()?),
                        None => return Err("unexpected end inside object".into()),
                    };
                    entries.push((key, value));
                }
                None => return Err("unterminated object".into()),
            }
        }
    }
}

/// Parse a VDF document. The document may have a single root key
/// (e.g. `"AppState" { ... }`) or be a bare object.
pub fn parse(text: &str) -> Result<VdfValue, String> {
    let mut p = Parser::new(text);
    p.skip_ws();
    match p.peek() {
        Some(b'{') => p.parse_object(),
        Some(_) => {
            let key = p.read_token()?;
            let value = p.parse_object()?;
            Ok(VdfValue::Object(vec![(key, value)]))
        }
        None => Err("empty input".into()),
    }
}

/// Parse the contents of an appmanifest/acf-style file, returning the inner
/// object that follows the first key (the "AppState" wrapper).
pub fn parse_manifest(text: &str) -> Result<VdfValue, String> {
    let root = parse(text)?;
    if let VdfValue::Object(entries) = &root {
        if entries.len() == 1 {
            if let (_, VdfValue::Object(_)) = &entries[0] {
                return Ok(entries[0].1.clone());
            }
        }
    }
    Ok(root)
}

pub fn escape_value(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Serialize a VdfValue back to VDF text (deterministic, tab-indented).
pub fn write(value: &VdfValue) -> String {
    let mut out = String::new();
    write_value(value, 0, &mut out);
    out
}

fn write_value(value: &VdfValue, depth: usize, out: &mut String) {
    match value {
        VdfValue::Object(entries) => {
            out.push_str("{\n");
            for (k, v) in entries {
                for _ in 0..(depth + 1) {
                    out.push('\t');
                }
                out.push_str(&escape_value(k));
                out.push('\t');
                match v {
                    VdfValue::Object(_) => {
                        out.push('\n');
                        for _ in 0..(depth + 1) {
                            out.push('\t');
                        }
                        write_value(v, depth + 1, out);
                    }
                    VdfValue::String(s) => {
                        out.push_str(&escape_value(s));
                        out.push('\n');
                    }
                }
            }
            for _ in 0..depth {
                out.push('\t');
            }
            out.push_str("}\n");
        }
        VdfValue::String(s) => {
            out.push_str(&escape_value(s));
            out.push('\n');
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_appmanifest() {
        let text = r#""AppState"
{
	"appid"		"322170"
	"name"		"Geometry Dash"
	"buildid"		"26002420"
	"InstalledDepots"
	{
		"322171"
		{
			"manifest"		"73633010031412782"
		}
	}
}"#;
        let v = parse_manifest(text).unwrap();
        assert_eq!(v.get_str("appid"), Some("322170"));
        assert_eq!(v.get_str("buildid"), Some("26002420"));
        assert_eq!(
            v.get("InstalledDepots")
                .unwrap()
                .get("322171")
                .unwrap()
                .get_str("manifest"),
            Some("73633010031412782")
        );
    }

    #[test]
    fn parses_libraryfolders() {
        let text = r#""libraryfolders"
{
	"0"
	{
		"path"		"/home/user/.local/share/Steam"
		"apps"
		{
			"322170"		"336130896"
		}
	}
}"#;
        let v = parse(text).unwrap();
        let inner = v.get("libraryfolders").unwrap();
        assert_eq!(
            inner.get("0").unwrap().get_str("path"),
            Some("/home/user/.local/share/Steam")
        );
    }

    #[test]
    fn roundtrip() {
        let v = VdfValue::Object(vec![(
            "a".into(),
            VdfValue::Object(vec![("b".into(), VdfValue::String("c d".into()))]),
        )]);
        let text = write(&v);
        let back = parse(&text).unwrap();
        assert_eq!(back, v);
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse("not vdf at all {").is_err() || parse("{").is_err());
    }
}
