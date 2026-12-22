//! Command line options: `--key value` and `--flag`. An option that the
//! subcommand does not know is a usage error, never silently ignored.

use std::fmt::Display;
use std::num::{IntErrorKind, ParseIntError};
use std::ops::RangeInclusive;
use std::str::FromStr;

/// The options of one subcommand.
pub struct Options {
  /// Options with a value, given at most once.
  pub single: &'static [&'static str],
  /// Options with a value that can be repeated.
  pub repeated: &'static [&'static str],
  pub flags: &'static [&'static str],
}

pub struct Args {
  values: Vec<(String, String)>,
  flags: Vec<String>,
}

impl Args {
  pub fn parse(rest: &[String], options: &[&Options]) -> Result<Args, String> {
    let knows =
      |list: fn(&Options) -> &'static [&'static str], key: &str| options.iter().any(|o| list(o).contains(&key));
    let mut args = Args { values: Vec::new(), flags: Vec::new() };
    let mut rest = rest.iter();
    while let Some(arg) = rest.next() {
      let key = arg.strip_prefix("--").ok_or_else(|| format!("unexpected argument {arg:?}"))?;
      if knows(|o| o.flags, key) {
        args.flags.push(key.to_string());
        continue;
      }
      let is_single = knows(|o| o.single, key);
      if !is_single && !knows(|o| o.repeated, key) {
        return Err(format!("unknown option --{key}"));
      }
      if is_single && args.get(key).is_some() {
        return Err(format!("--{key} is given more than once"));
      }
      let value = rest.next().ok_or_else(|| format!("--{key} needs a value"))?;
      args.values.push((key.to_string(), value.clone()));
    }
    Ok(args)
  }

  pub fn get(&self, key: &str) -> Option<&str> {
    self.values.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
  }

  pub fn get_all<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a str> {
    self.values.iter().filter(move |(k, _)| k == key).map(|(_, v)| v.as_str())
  }

  pub fn require(&self, key: &str) -> Result<&str, String> {
    self.get(key).ok_or_else(|| format!("--{key} is required"))
  }

  /// An integer in `range`, or `default` when the option is absent. The end of
  /// `range` is the maximum of the type.
  pub fn integer<T>(&self, key: &str, range: RangeInclusive<T>, default: T) -> Result<T, String>
  where
    T: FromStr<Err = ParseIntError> + PartialOrd + Display,
  {
    let Some(text) = self.get(key) else {
      return Ok(default);
    };
    let limit = match text.parse() {
      | Ok(value) if range.contains(&value) => return Ok(value),
      | Err(e) if *e.kind() == IntErrorKind::PosOverflow => format!("at most {}", range.end()),
      | _ => format!("at least {}", range.start()),
    };
    Err(format!("--{key} must be an integer of {limit}, got {text:?}"))
  }

  pub fn has(&self, key: &str) -> bool {
    self.flags.iter().any(|f| f == key)
  }
}
