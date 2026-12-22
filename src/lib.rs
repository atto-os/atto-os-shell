//! `attos-shell` — command parser and registry foundation.
//!
//! A small fail-closed shell layer: tokenize a command line honouring
//! single/double quotes and backslash escapes, then dispatch against a
//! bounded registry. Unknown commands and full tables reject; nothing
//! silently succeeds.

/// Largest registry capacity.
pub const MAX_COMMANDS: usize = 8;

/// Why a parse or dispatch rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellError {
    /// A quote was opened and never closed.
    UnclosedQuote,
    /// A backslash escaped the end of input.
    TrailingEscape,
    /// The name is already registered.
    Duplicate,
    /// The registry has no such command.
    Unknown,
    /// The registry is full.
    RegistryFull,
}

/// Tokenize a command line.
///
/// - Single quotes are literal; double quotes preserve backslash
///   escapes; outside quotes a backslash escapes the next character.
/// - Empty tokens are kept only when explicitly quoted (`""`);
///   unquoted whitespace runs collapse.
/// - `UnclosedQuote` / `TrailingEscape` fail closed.
pub fn tokenize(line: &str) -> Result<Vec<String>, ShellError> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut in_token = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                in_token = true;
                match chars.next() {
                    Some(n) => cur.push(n),
                    None => return Err(ShellError::TrailingEscape),
                }
            }
            '\'' => {
                in_token = true;
                let mut closed = false;
                for x in chars.by_ref() {
                    if x == '\'' {
                        closed = true;
                        break;
                    }
                    cur.push(x);
                }
                if !closed {
                    return Err(ShellError::UnclosedQuote);
                }
            }
            '"' => {
                in_token = true;
                loop {
                    match chars.next() {
                        Some('\\') => match chars.next() {
                            Some(n) => cur.push(n),
                            None => return Err(ShellError::UnclosedQuote),
                        },
                        Some('"') => break,
                        Some(x) => cur.push(x),
                        None => return Err(ShellError::UnclosedQuote),
                    }
                }
            }
            c if c.is_whitespace() => {
                if in_token {
                    out.push(core::mem::take(&mut cur));
                    in_token = false;
                }
            }
            x => {
                in_token = true;
                cur.push(x);
            }
        }
    }
    if in_token {
        out.push(cur);
    }
    Ok(out)
}

/// A registered shell command: name plus a fixed result string.
#[derive(Debug, Clone)]
pub struct Command {
    pub name: &'static str,
    pub result: &'static str,
}

/// Bounded command registry.
#[derive(Debug, Default)]
pub struct Registry {
    cmds: [Option<Command>; MAX_COMMANDS],
}

impl Registry {
    /// Register a command. Rejects `Duplicate` and `RegistryFull`.
    pub fn register(&mut self, cmd: Command) -> Result<(), ShellError> {
        if self.cmds.iter().flatten().any(|c| c.name == cmd.name) {
            return Err(ShellError::Duplicate);
        }
        self.cmds
            .iter()
            .position(|s| s.is_none())
            .map(|i| {
                self.cmds[i] = Some(cmd);
                ()
            })
            .ok_or(ShellError::RegistryFull)
    }

    /// Look a command up by name.
    pub fn lookup(&self, name: &str) -> Option<&Command> {
        self.cmds.iter().flatten().find(|c| c.name == name)
    }

    /// Tokenize `line` and dispatch its first token. Empty input is
    /// `Unknown`; so is an unregistered head.
    pub fn dispatch(&self, line: &str) -> Result<&str, ShellError> {
        let args = tokenize(line)?;
        let head = args.first().ok_or(ShellError::Unknown)?;
        self.lookup(head).map(|c| c.result).ok_or(ShellError::Unknown)
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn cmd(name: &'static str, result: &'static str) -> Command {
        Command { name, result }
    }

    #[test]
    fn collapses_whitespace_and_splits_tokens() {
        assert_eq!(tokenize("ls -la /tmp"), Ok(vec![
            "ls".into(), "-la".into(), "/tmp".into()
        ]));
        assert_eq!(tokenize("   a   b   "), Ok(vec!["a".into(), "b".into()]));
        assert_eq!(tokenize(""), Ok(Vec::new()));
        assert_eq!(tokenize("    "), Ok(Vec::new()));
    }

    #[test]
    fn quotes_and_escapes() {
        // Single quotes: fully literal.
        assert_eq!(tokenize("echo 'a b  c'"), Ok(vec!["echo".into(), "a b  c".into()]));
        // Double quotes: backslash escapes honored.
        assert_eq!(tokenize(r#"echo "a\"b""#), Ok(vec!["echo".into(), "a\"b".into()]));
        // Outside quotes: backslash escapes next char, keeps token.
        assert_eq!(tokenize("a\\ b"), Ok(vec!["a b".into()]));
        // Explicitly quoted empty argument is preserved.
        assert_eq!(tokenize("x '' y"), Ok(vec!["x".into(), "".into(), "y".into()]));
        // Double-quoted empty string too.
        assert_eq!(tokenize(r#"x "" y"#), Ok(vec!["x".into(), "".into(), "y".into()]));
    }

    #[test]
    fn fail_closed_parse_errors() {
        assert_eq!(tokenize("echo 'unclosed"), Err(ShellError::UnclosedQuote));
        assert_eq!(tokenize(r#"echo "unclosed"#), Err(ShellError::UnclosedQuote));
        assert_eq!(tokenize("trailing\\"), Err(ShellError::TrailingEscape));
    }

    #[test]
    fn registry_dispatch_and_unknown() {
        let mut reg = Registry::default();
        assert!(reg.register(cmd("ls", "list")).is_ok());
        assert!(reg.register(cmd("cat", "print")).is_ok());
        assert_eq!(reg.dispatch("ls -la"), Ok("list"));
        assert_eq!(reg.dispatch("cat f"), Ok("print"));
        assert_eq!(reg.dispatch("nope"), Err(ShellError::Unknown));
        // Empty input has no head token.
        assert_eq!(reg.dispatch(""), Err(ShellError::Unknown));
        assert_eq!(reg.dispatch("   "), Err(ShellError::Unknown));
    }

    #[test]
    fn registry_duplicate_and_full() {
        let mut reg = Registry::default();
        assert!(reg.register(cmd("ls", "list")).is_ok());
        assert_eq!(reg.register(cmd("ls", "other")), Err(ShellError::Duplicate));
        let mut reg = Registry::default();
        for i in 0..MAX_COMMANDS {
            let name: &'static str = match i {
                0 => "c0", 1 => "c1", 2 => "c2", 3 => "c3", 4 => "c4",
                5 => "c5", 6 => "c6", 7 => "c7",
                _ => unreachable!(),
            };
            assert!(reg.register(cmd(name, "r")).is_ok());
        }
        assert_eq!(reg.register(cmd("c8", "r")), Err(ShellError::RegistryFull));
        // Full registry still dispatches.
        assert_eq!(reg.dispatch("c0"), Ok("r"));
    }
}
