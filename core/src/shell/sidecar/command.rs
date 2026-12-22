//! The `--driver-cmd` syntax (`spec/sidecar-protocol.md` §7).

use std::str::FromStr;

/// A program and its arguments.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriverCommand {
  /// The program: a name on `PATH` or a path.
  pub program: String,
  /// The arguments, without the program.
  pub args: Vec<String>,
}

impl FromStr for DriverCommand {
  type Err = String;

  fn from_str(text: &str) -> Result<Self, String> {
    let mut words: Vec<String> = Vec::new();
    // The word being read. `Some("")` is an empty argument, `None` is a gap.
    let mut word: Option<String> = None;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
      match c {
        | ' ' | '\t' => words.extend(word.take()),
        | '"' | '\'' => {
          let word = word.get_or_insert_default();
          loop {
            match chars.next() {
              | Some(next) if next == c => break,
              | Some(next) => word.push(next),
              | None => return Err(format!("the driver command has a {c} without its partner: {text}")),
            }
          }
        },
        | c => word.get_or_insert_default().push(c),
      }
    }
    words.extend(word);
    if words.is_empty() {
      return Err("the driver command is empty".to_string());
    }
    let program = words.remove(0);
    if program.is_empty() {
      return Err("the driver command has an empty program name".to_string());
    }
    Ok(DriverCommand { program, args: words })
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn split(text: &str) -> Vec<String> {
    let command: DriverCommand = text.parse().unwrap();
    [vec![command.program], command.args].concat()
  }

  #[test]
  fn splits_by_the_documented_rules() {
    assert_eq!(
      split(r#""C:\Program Files\Java\bin\java.exe" -cp build\classes Main"#),
      [r"C:\Program Files\Java\bin\java.exe", "-cp", r"build\classes", "Main"]
    );
    assert_eq!(split("  a \t b\t"), ["a", "b"]);
    assert_eq!(split(r#"a "" ''"#), ["a", "", ""]);
    assert_eq!(split(r#"a --x="b c"'d "e"'f"#), ["a", r#"--x=b cd "e"f"#]);
    assert_eq!(split(r#"a "it's" $HOME * | > \"b c""#), ["a", "it's", "$HOME", "*", "|", ">", r"\b c"]);
  }

  #[test]
  fn rejects_an_empty_command_and_an_open_quote() {
    for text in ["", " \t ", r#"a "b"#, "a 'b\"", "a b'", "'' a"] {
      assert!(text.parse::<DriverCommand>().is_err(), "{text:?}");
    }
  }
}
