//! Host-only CI gate. No USB, no [`papermono_host::Layout`].
//!
//! One workspace, one lockfile. Never `--workspace` on the host rustc
//! (that pulls Xtensa members). Firmware jobs use `cargo +esp -p` only.

use std::env;
use std::path::Path;
use std::process::{Command, Stdio};

use papermono_host::{build_fw, BuildFwArgs, Error, FirmwareImage};

const ESP_TARGET: &str = "xtensa-esp32s3-none-elf";

/// Same hint as `build-fw`: source the script `espup` printed.
const ESP_TOOLCHAIN_HINT: &str = "\
need the esp toolchain (source the script `espup` printed, often \
`$HOME/export-esp.sh`)";

/// Run the full gate and optionally package and validate the release variants.
pub fn run(repo_root: &Path, release_firmware: bool) -> Result<(), Error> {
    step(repo_root, "cargo", &["fmt", "--check", "--all"])?;
    host_clippy_test(repo_root, &[])?;
    host_clippy_test(repo_root, &["--all-features"])?;

    require_cargo_esp()?;
    fw_clippy(repo_root, "simple-debug-fw", &[])?;
    fw_clippy(repo_root, "simple-debug-fw", &["--features", "c153"])?;
    fw_clippy(
        repo_root,
        "simple-debug-fw",
        &["--no-default-features", "--features", "lite"],
    )?;
    fw_clippy(repo_root, "simple-debug-fw", &["--all-features"])?;
    fw_clippy(repo_root, "embassy-debug-fw", &[])?;
    fw_clippy(repo_root, "embassy-debug-fw", &["--features", "c153"])?;
    fw_clippy(
        repo_root,
        "embassy-debug-fw",
        &["--no-default-features", "--features", "lite"],
    )?;
    fw_clippy(repo_root, "embassy-debug-fw", &["--all-features"])?;
    fw_clippy(repo_root, "embassy-debug-fw", &["--no-default-features"])?;
    fw_clippy(
        repo_root,
        "embassy-debug-fw",
        &["--no-default-features", "--features", "touch"],
    )?;
    fw_clippy(
        repo_root,
        "embassy-debug-fw",
        &["--no-default-features", "--features", "c153,touch"],
    )?;
    fw_clippy(
        repo_root,
        "embassy-debug-fw",
        &["--no-default-features", "--features", "mic"],
    )?;
    fw_clippy(
        repo_root,
        "embassy-debug-fw",
        &["--no-default-features", "--features", "panel"],
    )?;
    fw_clippy(
        repo_root,
        "embassy-debug-fw",
        &["--no-default-features", "--features", "touch,radio"],
    )?;
    fw_clippy(
        repo_root,
        "embassy-debug-fw",
        &["--no-default-features", "--features", "touch,sleep"],
    )?;
    fw_clippy(
        repo_root,
        "embassy-debug-fw",
        &["--no-default-features", "--features", "touch,panel,orient"],
    )?;
    for features in [
        "sleep-cpu-powerdown",
        "ble-modem-sleep",
        "lite,sleep-cpu-powerdown,ble-modem-sleep",
    ] {
        fw_clippy(
            repo_root,
            "embassy-debug-fw",
            &["--no-default-features", "--features", features],
        )?;
    }

    require_on_path("rumdl", "cargo install rumdl")?;
    step(repo_root, "rumdl", &["check"])?;

    require_on_path("cargo-machete", "cargo install cargo-machete")?;
    step(repo_root, "cargo-machete", &[])?;

    require_on_path("cargo-audit", "cargo install cargo-audit")?;
    step(repo_root, "cargo", &["audit"])?;

    if release_firmware {
        package_release_firmware(repo_root)?;
    }

    Ok(())
}

fn package_release_firmware(repo_root: &Path) -> Result<(), Error> {
    require_on_path("espflash", "cargo install --locked espflash")?;
    for image in [FirmwareImage::SimpleDebug, FirmwareImage::EmbassyDebug] {
        for (variant, features) in [("default", vec![]), ("lite", vec!["lite".into()])] {
            eprintln!("==> release firmware: {} ({variant})", image.package());
            // build_fw validates the packaged payload before this loop can
            // replace it with another feature variant of the same package.
            build_fw(
                repo_root,
                &BuildFwArgs {
                    image,
                    no_default_features: !features.is_empty(),
                    features,
                    all_features: false,
                    release: true,
                },
            )?;
        }
    }
    Ok(())
}

fn host_clippy_test(repo_root: &Path, extra: &[&str]) -> Result<(), Error> {
    let mut clippy = vec!["clippy", "--locked", "--all-targets"];
    clippy.extend_from_slice(extra);
    clippy.extend_from_slice(&["--", "-D", "warnings"]);
    step(repo_root, "cargo", &clippy)?;

    let mut test = vec!["test", "--locked"];
    test.extend_from_slice(extra);
    step(repo_root, "cargo", &test)
}

fn fw_clippy(repo_root: &Path, package: &str, extra: &[&str]) -> Result<(), Error> {
    // Bins only. `--all-targets` compiles the implicit test harness, which
    // needs crate `test`; `-Zbuild-std=core,alloc` does not provide it.
    let mut args = vec![
        "+esp",
        "clippy",
        "--locked",
        "--bins",
        "-p",
        package,
        "--target",
        ESP_TARGET,
        "-Zbuild-std=core,alloc",
    ];
    args.extend_from_slice(extra);
    args.extend_from_slice(&["--", "-D", "warnings"]);
    step(repo_root, "cargo", &args)
}

fn require_cargo_esp() -> Result<(), Error> {
    let status = Command::new("cargo")
        .args(["+esp", "--version"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    match status {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err(Error::Device(ESP_TOOLCHAIN_HINT.into())),
        Err(error) => Err(Error::Device(format!(
            "failed to spawn cargo +esp: {error}; {ESP_TOOLCHAIN_HINT}"
        ))),
    }
}

fn require_on_path(bin: &str, install: &str) -> Result<(), Error> {
    if executable_on_path(bin) {
        return Ok(());
    }
    eprintln!("ci: `{bin}` is not on PATH");
    eprintln!("install: {install}");
    Err(Error::Device(format!(
        "{bin} is not on PATH; install with `{install}`"
    )))
}

fn executable_on_path(name: &str) -> bool {
    let Some(paths) = env::var_os("PATH") else {
        return false;
    };
    env::split_paths(&paths).any(|dir| dir.join(name).is_file())
}

fn step(repo_root: &Path, program: &str, args: &[&str]) -> Result<(), Error> {
    let shown = std::iter::once(program)
        .chain(args.iter().copied())
        .collect::<Vec<_>>()
        .join(" ");
    eprintln!("==> {shown}");
    let status = Command::new(program)
        .args(args)
        .current_dir(repo_root)
        .status()
        .map_err(|error| Error::Device(format!("failed to spawn {program}: {error}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::Device(format!("ci failed: {shown}")))
    }
}
