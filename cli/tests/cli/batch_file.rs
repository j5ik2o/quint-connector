//! Quint as the batch file `quint.cmd`, as npm installs it on Windows.

use crate::support::{example, install_batch_file, quoted, repository, start_with, Output, Scratch};
use std::fs;
use std::path::Path;
use std::process::Command;

/// A name for a directory, with characters that `cmd.exe` treats specially.
const SPECIAL: &str = "50% %OS% & echo x ^caret (y) !z! 'q' ü日本";

/// Runs the core in `scratch`, with more `options` than those of every run.
fn run(scratch: &Scratch, path: &str, options: &[&str]) -> Output {
  let mut core = Command::new(env!("CARGO_BIN_EXE_quint-connector"));
  core.current_dir(scratch.path()).env("PATH", path);
  let driver = quoted(&example("faulty_driver"));
  let args = ["run", "--n-traces", "1", "--seed", "0x51ab", "--driver-cmd", &driver];
  start_with(core, scratch, &[&args[..], options].concat()).finish()
}

#[test]
fn the_first_directory_of_path_decides_and_an_exe_file_wins_in_it() {
  const EXE: &str = "a type error in the specification";
  const NONE: &str = "cannot run quint --version: program not found";
  let scratch = Scratch::new();
  for directory in ["exe", "cmd", "both", "shell", "semi;colon"] {
    fs::create_dir(scratch.path().join(directory)).unwrap();
  }
  for directory in ["exe", "both"] {
    fs::hard_link(example("fake_quint"), scratch.path().join(directory).join("quint.exe")).unwrap();
  }
  // The version tells which file ran.
  for directory in [".", "cmd", "both", "semi;colon"] {
    scratch.write(&format!("{directory}/quint.cmd"), &format!("@echo {directory}\r\n"));
  }
  // npm also installs this script, for Git Bash.
  scratch.write("shell/quint", "#!/bin/sh\necho shell\n");

  let absolute = scratch.path().join("cmd").display().to_string();
  for (path, expected) in [
    ("both", EXE),
    ("exe;cmd", EXE),
    ("cmd;exe", "quint reports cmd."),
    ("missing;shell;cmd", "quint reports cmd."),
    (&absolute, "quint reports cmd."),
    ("\"semi;colon\"", "quint reports semi;colon."),
    // Only an entry of PATH can name the current directory.
    ("", NONE),
    (";;shell;", NONE),
    (".", "quint reports .."),
  ] {
    let output = run(&scratch, path, &["--spec", "s.qnt", "--main", "fail"]);
    assert_eq!(output.code, Some(1));
    assert!(output.stderr.contains(expected), "PATH={path}: {}", output.stderr);
  }

  for (quint, expected) in [
    ("quint.cmd", "quint.cmd reports cmd."),
    ("quint.exe", "cannot run quint.exe --version: program not found"),
    ("cmd/quint.cmd", "cmd/quint.cmd reports cmd."),
    ("cmd/quint", "cannot run cmd/quint --version: "),
  ] {
    let output = run(&scratch, "cmd", &["--quint", quint, "--spec", "s.qnt", "--main", "fail"]);
    assert!(output.stderr.contains(expected), "--quint {quint}: {}", output.stderr);
  }
}

#[test]
fn a_directory_of_path_never_stands_for_another_one() {
  let scratch = Scratch::new();
  for directory in ["100%", "a%OS%b"] {
    install_batch_file(&scratch.path().join(directory), "quint.cmd");
  }
  // The value of `OS`.
  fs::create_dir(scratch.path().join("aWindows_NTb")).unwrap();
  scratch.write("aWindows_NTb/quint.cmd", "@echo another file\r\n");
  for (path, expected) in [("100%", "a type error in the specification"), ("a%OS%b", "with two % in its path")] {
    let output = run(&scratch, path, &["--spec", "s.qnt", "--main", "fail"]);
    assert!(output.stderr.contains(expected), "PATH={path}: {}", output.stderr);
  }
}

#[test]
fn a_program_in_the_current_directory_does_not_replace_one_that_the_batch_file_names() {
  let scratch = Scratch::new();
  // npm installs a batch file that starts `node`.
  scratch.write("node.cmd", "@echo planted\r\n");
  fs::create_dir(scratch.path().join("bin")).unwrap();
  scratch.write("bin/quint.cmd", "@node %*\r\n");
  fs::hard_link(example("fake_quint"), scratch.path().join("bin").join("node.exe")).unwrap();
  let output = run(&scratch, "bin", &["--spec", "s.qnt", "--main", "fail"]);
  assert!(output.stderr.contains("a type error in the specification"), "{}", output.stderr);
}

#[test]
fn paths_with_special_characters_arrive_unchanged() {
  let scratch = Scratch::new();
  install_batch_file(&scratch.path().join("bin"), "quint.cmd");
  let directory = scratch.path().join(SPECIAL);
  fs::create_dir(&directory).unwrap();
  scratch.write(&format!("{SPECIAL}/s.qnt"), "");
  for temporary in [directory.clone(), directory.join("a{seq}b")] {
    fs::create_dir_all(&temporary).unwrap();
    for spec in [Path::new(SPECIAL).join("s.qnt"), directory.join("s.qnt")] {
      let driver = quoted(&example("faulty_driver"));
      let output = Command::new(env!("CARGO_BIN_EXE_quint-connector"))
        .args(["run", "--n-traces", "1", "--driver-cmd", &driver, "--main", "read-spec", "--spec"])
        .arg(&spec)
        .current_dir(scratch.path())
        .env("PATH", "bin")
        .env("TMP", &temporary)
        .env("FAULTY_DRIVER_DIR", scratch.path())
        .output()
        .unwrap();
      assert_eq!(output.status.code(), Some(0), "{}: {}", spec.display(), String::from_utf8_lossy(&output.stderr));
    }
  }
}

#[test]
fn a_module_name_arrives_unchanged_or_is_an_error() {
  let scratch = Scratch::new();
  install_batch_file(&scratch.path().join("bin"), "quint.cmd");
  for name in [
    SPECIAL,
    r#"a" & echo x > planted & "b"#,
    r#"" & echo x > planted"#,
    "a & echo x > planted",
    "%OS%",
    "%%OS%%",
    "%cd:~,%",
    "100%",
    "^",
    "a^&b",
    r"back\slash\",
    r#"\""#,
    r#"\\" b"#,
    "a|b<c>d",
    "a,b;c=d",
    "\u{ff02} & echo x > planted",
    "",
  ] {
    let output = run(&scratch, "bin", &["--spec", "s.qnt", "--main", name]);
    // How the stand-in shows an error.
    let expected = format!("{:?}", format!("unknown module {name:?}"));
    assert!(output.stderr.contains(&expected), "{name:?}: {}", output.stderr);
  }
  // `cmd.exe` cannot get a line break, or a line this long.
  let long = "x".repeat(8200);
  for (name, expected) in
    [("a\necho x > planted", "cannot run quint: "), ("a\r", "cannot run quint: "), (&long, "too long")]
  {
    let output = run(&scratch, "bin", &["--spec", "s.qnt", "--main", name]);
    assert_eq!(output.code, Some(1));
    assert!(output.stderr.contains(expected), "{}", output.stderr);
    assert!(!output.stderr.contains("unknown module"), "{}", output.stderr);
  }
  assert!(!scratch.path().join("planted").exists());
}

#[test]
#[ignore = "needs the pinned Quint of npm"]
fn the_batch_file_of_npm_gets_paths_with_special_characters() {
  let scratch = Scratch::new();
  let directory = scratch.path().join(SPECIAL);
  let spec = directory.join("counter.qnt");
  let driver = quoted(&example("counter_driver"));
  for temporary in [directory.clone(), directory.join("a{seq}b")] {
    fs::create_dir_all(&temporary).unwrap();
    fs::copy(repository().join("spec").join("counter.qnt"), &spec).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_quint-connector"))
      .args(["run", "--n-traces", "2", "--seed", "0x51ab", "--driver-cmd", &driver, "--main", "counter", "--spec"])
      .arg(&spec)
      .env("TMP", &temporary)
      .output()
      .unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(fs::read_dir(&temporary).unwrap().filter(|e| e.as_ref().unwrap().path().is_dir()).count(), 0);
  }
}
