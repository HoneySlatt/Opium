//! Opium's log on the computer
//! ([ADR-0093](../../../docs/adr/0093-the-log.md)).

/// Keep the log in the state folder ([`crate::folders::state`]) and on standard error. Called once
/// this process holds the profile ([`crate::instance::take`]), or is about to end because it can't:
/// never beside another that writes there.
pub fn start() {
    let system = system().unwrap_or_else(|| "an unnamed Linux".to_owned());
    logging::start(crate::folders::state().as_deref(), true, &system);
}

/// Say why Opium can't run on this profile, as its last line.
pub fn cannot_start(refused: &crate::instance::Refused) {
    tracing::error!("Opium can't start: {refused}");
}

/// Say that the window ended on `error`: it couldn't open, or its display went, as at a logout.
pub fn window_failed(error: &dyn std::fmt::Display) {
    tracing::error!("the window failed: {error}");
}

/// The system's name and version, and the kernel's: `NixOS 26.11, Linux 7.3.9`.
fn system() -> Option<String> {
    let release = ["/etc/os-release", "/usr/lib/os-release"]
        .iter()
        .find_map(|file| std::fs::read_to_string(file).ok())?;
    let kernel = std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
    Some(format!(
        "{}, Linux {}",
        pretty_name(&release)?,
        kernel.trim()
    ))
}

/// The name an `os-release` file gives its system.
fn pretty_name(release: &str) -> Option<&str> {
    let name = release
        .lines()
        .find_map(|line| line.strip_prefix("PRETTY_NAME="))?;
    Some(name.trim().trim_matches(['"', '\'']))
}

#[cfg(test)]
mod tests {
    use super::pretty_name;

    #[test]
    fn the_system_is_named_as_its_file_says() {
        for (release, name) in [
            (
                "ID=nixos\nPRETTY_NAME=\"NixOS 26.11 (Zebra)\"\n",
                Some("NixOS 26.11 (Zebra)"),
            ),
            ("PRETTY_NAME=Void\n", Some("Void")),
            ("NAME=x\n", None),
            ("", None),
        ] {
            assert_eq!(pretty_name(release), name, "{release:?}");
        }
    }
}
