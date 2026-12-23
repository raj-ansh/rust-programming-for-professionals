//! The kvlite line protocol: one command per line, one response per line.

use std::fmt;

/// Maximum bytes in one request line, including the trailing newline.
pub const MAX_LINE: usize = 1024;
/// Maximum key length in bytes.
pub const MAX_KEY: usize = 256;

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Get(String),
    Set(String, String),
    Del(String),
    Count,
    Quit,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Response {
    Ok,
    Value(String),
    NotFound,
    Count(usize),
    Bye,
    Error(String),
}

impl Command {
    /// Parses one request line (with or without its line ending).
    pub fn parse(line: &str) -> Result<Command, String> {
        let line = line.trim_end_matches(['\r', '\n']);
        let (verb, rest) = line.split_once(' ').unwrap_or((line, ""));
        let verb = verb.to_ascii_uppercase();
        match verb.as_str() {
            "GET" => Ok(Command::Get(valid_key(rest)?)),
            "DEL" => Ok(Command::Del(valid_key(rest)?)),
            "SET" => {
                let (key, value) =
                    rest.split_once(' ').ok_or("usage: SET <key> <value>")?;
                Ok(Command::Set(valid_key(key)?, value.to_string()))
            }
            "COUNT" if rest.is_empty() => Ok(Command::Count),
            "QUIT" if rest.is_empty() => Ok(Command::Quit),
            "COUNT" | "QUIT" => Err(format!("{verb} takes no arguments")),
            "" => Err("empty command".to_string()),
            _ => Err(format!("unknown command: {verb}")),
        }
    }
}

fn valid_key(key: &str) -> Result<String, String> {
    if key.is_empty() {
        Err("missing key".to_string())
    } else if key.contains(char::is_whitespace) {
        Err("keys cannot contain whitespace".to_string())
    } else if key.len() > MAX_KEY {
        Err(format!("key longer than {MAX_KEY} bytes"))
    } else {
        Ok(key.to_string())
    }
}

impl fmt::Display for Response {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Response::Ok => write!(f, "OK"),
            Response::Value(v) => write!(f, "VALUE {v}"),
            Response::NotFound => write!(f, "NOT_FOUND"),
            Response::Count(n) => write!(f, "COUNT {n}"),
            Response::Bye => write!(f, "BYE"),
            Response::Error(e) => write!(f, "ERR {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_command() {
        assert_eq!(Command::parse("get a\n"), Ok(Command::Get("a".into())));
        assert_eq!(
            Command::parse("SET greeting hello world\r\n"),
            Ok(Command::Set("greeting".into(), "hello world".into()))
        );
        assert_eq!(Command::parse("Del a"), Ok(Command::Del("a".into())));
        assert_eq!(Command::parse("COUNT"), Ok(Command::Count));
        assert_eq!(Command::parse("quit\n"), Ok(Command::Quit));
    }

    #[test]
    fn rejects_bad_input_with_a_reason() {
        assert_eq!(Command::parse("GET"), Err("missing key".into()));
        assert_eq!(
            Command::parse("GET a b"),
            Err("keys cannot contain whitespace".into())
        );
        assert_eq!(
            Command::parse("SET onlykey"),
            Err("usage: SET <key> <value>".into())
        );
        assert_eq!(
            Command::parse("COUNT 3"),
            Err("COUNT takes no arguments".into())
        );
        assert_eq!(
            Command::parse("FLY me"),
            Err("unknown command: FLY".into())
        );
        assert_eq!(Command::parse("\n"), Err("empty command".into()));
        let long_key = "k".repeat(MAX_KEY + 1);
        assert!(Command::parse(&format!("GET {long_key}")).is_err());
    }

    #[test]
    fn responses_render_as_protocol_lines() {
        assert_eq!(Response::Value("x y".into()).to_string(), "VALUE x y");
        assert_eq!(Response::Count(3).to_string(), "COUNT 3");
        assert_eq!(Response::Error("nope".into()).to_string(), "ERR nope");
    }
}
