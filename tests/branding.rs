use std::path::PathBuf;
use std::process::Command;

const COMMAND: (&str, &str) = ("odea", env!("CARGO_BIN_EXE_odea"));

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("odea-rename-{:016x}", rand::random::<u64>()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn odea_reports_its_name_and_passes_the_update_version_check() {
    let (name, binary) = COMMAND;
    let output = Command::new(binary).arg("--version").output().unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        format!("{name} {}", env!("CARGO_PKG_VERSION"))
    );
    let help = Command::new(binary).arg("--help").output().unwrap();
    assert!(help.status.success());
    assert!(
        String::from_utf8(help.stdout)
            .unwrap()
            .contains(&format!("Usage: {name}"))
    );
    let config = odea::updates::CONFIG;
    assert_eq!(name, config.slug);
}

#[cfg(unix)]
#[test]
fn a_symlink_cannot_impersonate_an_older_product() {
    let scratch = Scratch::new();
    for name in ["previous", "otherapp"] {
        let alias = scratch.0.join(name);
        std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_odea"), &alias).unwrap();
        let output = Command::new(&alias).arg("--version").output().unwrap();
        assert!(output.status.success());
        assert_eq!(
            String::from_utf8(output.stdout).unwrap().trim(),
            format!("odea {}", env!("CARGO_PKG_VERSION"))
        );
    }
}

#[test]
fn existing_preferences_and_historical_fields_survive() {
    use odea::settings::{Settings, ThemeChoice};
    let scratch = Scratch::new();
    let path = scratch.0.join("settings.json");
    let saved: Settings = serde_json::from_value(serde_json::json!({
        "device_name":"Living room", "theme":"light", "volume":37,
        "pinned_contexts":["spotify:playlist:123", "fastpotify:liked-songs"]
    }))
    .unwrap();
    saved.save(&path);
    let loaded = Settings::load(&path);
    assert_eq!(loaded, saved);
    assert_eq!(loaded.theme, ThemeChoice::Light);
}

#[cfg(target_os = "linux")]
#[test]
fn both_commands_forward_controls_to_the_existing_instance_on_a_private_bus() {
    use odea::single_instance::{ControlCommand, Outcome};

    const CHILD: &str = "ODEA_RENAME_PRIVATE_BUS";
    if std::env::var_os(CHILD).is_none() {
        // A clean build (including Nix) need not have /etc/dbus-1/session.conf.
        // Own the bus configuration too, without loading desktop services.
        let scratch = Scratch::new();
        let config = scratch.0.join("session.conf");
        std::fs::write(
            &config,
            r#"<busconfig>
  <type>session</type>
  <listen>unix:tmpdir=/tmp</listen>
  <auth>EXTERNAL</auth>
  <policy context="default">
    <allow own="*"/>
    <allow send_destination="*"/>
    <allow receive_sender="*"/>
  </policy>
</busconfig>"#,
        )
        .unwrap();
        let result = Command::new("dbus-run-session")
            .arg("--config-file")
            .arg(config)
            .args(["--"])
            .arg(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "both_commands_forward_controls_to_the_existing_instance_on_a_private_bus",
                "--nocapture",
            ])
            .env(CHILD, "1")
            .output()
            .expect("the Linux test environment needs dbus-run-session");
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        return;
    }

    let (_, binary) = COMMAND;
    let result = Command::new(binary).arg("reload-themes").output().unwrap();
    assert_eq!(result.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&result.stderr).contains("not running"));
    for control in ["like", "now-playing"] {
        let result = Command::new(binary).arg(control).output().unwrap();
        assert_eq!(result.status.code(), Some(1));
        assert!(
            String::from_utf8_lossy(&result.stderr).contains("not running"),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    let Outcome::Only(guard) = odea::single_instance::acquire_with_wake(std::sync::Arc::new(|| {}))
    else {
        panic!("the private bus must start without another instance");
    };
    let commands = guard.commands();
    let result = Command::new(binary).arg("reload-themes").output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        std::mem::take(&mut *commands.lock().unwrap()),
        vec![ControlCommand::ReloadThemes],
        "a reload only asks for themes, never Show"
    );
    let result = Command::new(binary).arg("like").output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        std::mem::take(&mut *commands.lock().unwrap()),
        vec![ControlCommand::ToggleSaved],
        "like only toggles the saved state, never Show"
    );
    let result = Command::new(binary)
        .args(["volume-down", "5"])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        std::mem::take(&mut *commands.lock().unwrap()),
        vec![ControlCommand::VolumeBy(-5)]
    );
    *guard.now_playing_slot().lock().unwrap() = "playing\tGo\tThe Band".to_owned();
    let result = Command::new(binary)
        .args(["now-playing", "--raw"])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&result.stdout),
        "playing\tGo\tThe Band\n"
    );
    assert!(
        commands.lock().unwrap().is_empty(),
        "reading queues nothing"
    );
}
