use std::process::Command;

#[test]
fn built_help_is_complete_offline_and_has_one_footer() {
    let bin = env!("CARGO_BIN_EXE_mdevd");
    let mut reference = None;
    for args in [&["-h"][..], &["--help"][..], &["-nCh"][..], &["-v", "bad", "--help"][..]] {
        let output = Command::new(bin).args(args).env_clear().output().unwrap();
        assert_eq!(output.status.code(), Some(0));
        assert!(output.stderr.is_empty());
        let help = String::from_utf8(output.stdout).unwrap();
        if let Some(ref expected) = reference { assert_eq!(&help, expected); }
        else { reference = Some(help); }
    }
    let help = reference.unwrap();
    assert!(help.starts_with("Usage: mdevd [OPTIONS]\n"));
    for option in ["-v verbosity", "-D notif", "-I intake", "-o outputfd", "-O nlgroups", "-b kbufsz", "-f conffile", "-n", "-N", "-s slashsys", "-d slashdev", "-F fwbase", "-C", "-h, --help", "--version"] {
        assert!(help.contains(option), "missing {option}");
    }
    assert!(help.contains("MDEVD_COLDPLUG_HELPER"));
    assert!(help.contains("Examples:\n  mdevd -O 4 -f /etc/mdev.conf -C\n"));
    assert_eq!(help.matches("Maintained by Joshua Li:").count(), 1);
    assert!(help.ends_with("Procedure: https://github.com/joshuarli/usr/blob/main/dotfiles/base/.agents/instructions/owned-tools.md\n"));
    assert!(help.contains("Bugs and features: TODO.md in that repository (follow its AGENTS.md).\n"));
}

#[test]
fn version_is_one_line_and_adds_the_footer_on_a_terminal() {
    let bin = env!("CARGO_BIN_EXE_mdevd");
    let output = Command::new(bin).arg("--version").env_clear().output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
    let line = String::from_utf8(output.stdout).unwrap();
    let expected = match option_env!("MDEVD_REVISION") {
        Some(revision) => format!("mdevd {} ({revision})\n", env!("CARGO_PKG_VERSION")),
        None => format!("mdevd {}\n", env!("CARGO_PKG_VERSION")),
    };
    assert_eq!(line, expected);

    let shown = output_on_a_terminal(Command::new(bin).arg("--version").env_clear());
    let footer = shown.strip_prefix(&line).unwrap();
    let help = Command::new(bin).arg("--help").env_clear().output().unwrap();
    assert!(footer.starts_with("Maintained by Joshua Li: https://github.com/laputa-systems/mdevd-rs\n"), "{footer}");
    assert!(String::from_utf8(help.stdout).unwrap().ends_with(&format!("\n\n{footer}")), "{footer}");
}

#[test]
fn an_option_value_named_version_is_not_a_request() {
    let output = Command::new(env!("CARGO_BIN_EXE_mdevd")).args(["-v", "--version"]).output().unwrap();
    assert_eq!(output.status.code(), Some(100));
    assert!(output.stdout.is_empty());
}

fn output_on_a_terminal(command: &mut Command) -> String {
    use std::io::Read;
    use std::os::fd::{FromRawFd, OwnedFd};

    let (mut primary, mut secondary) = (-1, -1);
    // SAFETY: both descriptors are valid out-pointers, and the optional name,
    // termios and size arguments may be null.
    let opened = unsafe { libc::openpty(&mut primary, &mut secondary, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) };
    assert_eq!(opened, 0, "openpty: {}", std::io::Error::last_os_error());
    // SAFETY: openpty succeeded, so both descriptors are open and unowned.
    let (primary, secondary) = unsafe { (OwnedFd::from_raw_fd(primary), OwnedFd::from_raw_fd(secondary)) };
    let held = secondary.try_clone().unwrap();
    let status = command.stdout(secondary).status().unwrap();
    assert!(status.success(), "{status}");
    let mut shown = vec![0; 4096];
    let length = std::fs::File::from(primary).read(&mut shown).unwrap();
    drop(held);
    shown.truncate(length);
    String::from_utf8(shown).unwrap().replace("\r\n", "\n")
}

#[test]
fn invalid_option_keeps_existing_usage_error() {
    let output = Command::new(env!("CARGO_BIN_EXE_mdevd"))
        .arg("--badflag")
        .output().unwrap();
    assert_eq!(output.status.code(), Some(100));
    assert!(output.stdout.is_empty());
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(error.starts_with("mdevd: usage: mdevd "));
    assert!(!error.contains("Maintained by Joshua Li:"));
}
