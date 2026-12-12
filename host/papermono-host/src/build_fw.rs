//! Host-only Xtensa build + `save-image`. No USB.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;

use crate::Error;

const ESP_TARGET: &str = "xtensa-esp32s3-none-elf";

/// In-repo firmware image (`firmware/<name>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirmwareImage {
    /// Blocking `esp-hal` proof-of-life (`simple-debug-fw`).
    SimpleDebug,
    /// Embassy staged image (`embassy-debug-fw`).
    EmbassyDebug,
}

impl FirmwareImage {
    /// Cargo package name.
    #[must_use]
    pub fn package(self) -> &'static str {
        match self {
            Self::SimpleDebug => "simple-debug-fw",
            Self::EmbassyDebug => "embassy-debug-fw",
        }
    }

    /// `save-image` payload stem (`simple-debug.bin`).
    #[must_use]
    pub fn bin_stem(self) -> &'static str {
        match self {
            Self::SimpleDebug => "simple-debug",
            Self::EmbassyDebug => "embassy-debug",
        }
    }
}

/// `cargo +esp build` profile, then host-only `save-image`.
#[derive(Debug, Clone)]
pub struct BuildFwArgs {
    /// Which firmware package to build.
    pub image: FirmwareImage,
    /// Cargo features on that package (`mic` / `radio` / `sleep` / `c153` on embassy-debug).
    pub features: Vec<String>,
    /// Pass `--all-features` to build with all package features enabled.
    pub all_features: bool,
    /// `true` is `--profile release-fw` (the documented default).
    pub release: bool,
    /// Pass `--no-default-features` (minimal unfeatured bring-up: no I2C / PDM / panel).
    pub no_default_features: bool,
}

/// Paths under Cargo's target directory for the Xtensa target and build profile.
#[derive(Debug, Clone)]
pub struct BuildFwOutput {
    /// Linked ELF (`simple-debug-fw`).
    pub elf: PathBuf,
    /// `espflash save-image` payload (not an ELF).
    pub bin: PathBuf,
}

/// Same hint as `ci`: source the script `espup` printed.
const ESP_TOOLCHAIN_HINT: &str = "\
need the esp toolchain (source the script `espup` printed, often \
`$HOME/export-esp.sh`)";

fn cargo_esp(repo_root: &Path) -> Command {
    let mut cargo = Command::new("cargo");
    cargo.current_dir(repo_root).arg("+esp");
    cargo
}

fn cargo_target_directory(mut cargo: Command) -> Result<PathBuf, Error> {
    #[derive(Deserialize)]
    struct Metadata {
        target_directory: PathBuf,
    }

    let output = cargo
        .args(["metadata", "--locked", "--format-version", "1", "--no-deps"])
        .output()
        .map_err(|error| {
            Error::Device(format!(
                "failed to spawn cargo metadata: {error}; {ESP_TOOLCHAIN_HINT}"
            ))
        })?;
    if !output.status.success() {
        return Err(Error::Device(format!(
            "cargo metadata failed: {}; {ESP_TOOLCHAIN_HINT}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    let metadata: Metadata = serde_json::from_slice(&output.stdout)
        .map_err(|error| Error::Device(format!("invalid cargo metadata: {error}")))?;
    Ok(metadata.target_directory)
}

/// Build one firmware member and pack a flash payload next to the ELF.
///
/// Invokes `cargo +esp` with `--target xtensa-esp32s3-none-elf` and
/// `-Zbuild-std=core,alloc`. Does not open USB.
pub fn build_fw(repo_root: &Path, args: &BuildFwArgs) -> Result<BuildFwOutput, Error> {
    let package = args.image.package();
    let target_dir = cargo_target_directory(cargo_esp(repo_root))?;
    let mut cargo = cargo_esp(repo_root);
    cargo
        .arg("build")
        .arg("-p")
        .arg(package)
        .arg("--locked")
        .arg("--target")
        .arg(ESP_TARGET)
        .arg("-Zbuild-std=core,alloc");
    if args.release {
        cargo.arg("--profile").arg("release-fw");
    }
    if args.no_default_features {
        cargo.arg("--no-default-features");
    }
    if args.all_features {
        cargo.arg("--all-features");
    }
    if !args.features.is_empty() {
        cargo.arg("--features").arg(args.features.join(","));
    }
    let status = cargo.status().map_err(|error| {
        Error::Device(format!(
            "failed to spawn cargo +esp: {error}; {ESP_TOOLCHAIN_HINT}"
        ))
    })?;
    if !status.success() {
        return Err(Error::Device(format!(
            "cargo +esp build -p {package} failed; {ESP_TOOLCHAIN_HINT}"
        )));
    }

    let profile = if args.release { "release-fw" } else { "debug" };
    let elf = target_dir.join(ESP_TARGET).join(profile).join(package);
    if !elf.is_file() {
        return Err(Error::Device(format!(
            "expected ELF missing after build: {}",
            elf.display()
        )));
    }

    let bin = elf.with_file_name(format!("{}.bin", args.image.bin_stem()));
    let status = Command::new("espflash")
        .current_dir(repo_root)
        .args([
            "save-image",
            "--chip",
            "esp32s3",
            "--flash-size",
            "16mb",
            "--skip-update-check",
        ])
        .arg(&elf)
        .arg(&bin)
        .status()
        .map_err(|error| Error::Device(format!("failed to spawn espflash save-image: {error}")))?;
    if !status.success() {
        return Err(Error::Device(
            "espflash save-image failed (need host-only espflash on PATH)".into(),
        ));
    }
    if !bin.is_file() {
        return Err(Error::Device(format!(
            "expected save-image payload missing: {}",
            bin.display()
        )));
    }

    Ok(BuildFwOutput { elf, bin })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_debug_names() {
        assert_eq!(FirmwareImage::SimpleDebug.package(), "simple-debug-fw");
        assert_eq!(FirmwareImage::SimpleDebug.bin_stem(), "simple-debug");
        assert_eq!(FirmwareImage::EmbassyDebug.package(), "embassy-debug-fw");
        assert_eq!(FirmwareImage::EmbassyDebug.bin_stem(), "embassy-debug");
    }

    #[test]
    fn metadata_resolves_default_and_overridden_target_directories() {
        let fixture = tempfile::tempdir().unwrap();
        let root = fixture.path().canonicalize().unwrap();
        std::fs::write(
            root.join("Cargo.toml"),
            "[package]\nname = \"metadata-fixture\"\nversion = \"0.1.0\"\n[lib]\npath = \"lib.rs\"\n",
        )
        .unwrap();
        std::fs::write(root.join("lib.rs"), "").unwrap();

        for (target_override, expected) in
            [(None, "target"), (Some("custom target"), "custom target")]
        {
            // Use the host toolchain. The query is identical and has no Xtensa
            // dependencies. Scope environment changes to the child process.
            let mut cargo = Command::new(env!("CARGO"));
            cargo
                .current_dir(&root)
                .env("CARGO_HOME", root.join("cargo-home"))
                .env_remove("CARGO_BUILD_TARGET_DIR")
                .env_remove("CARGO_TARGET_DIR");
            if let Some(path) = target_override {
                cargo.env("CARGO_TARGET_DIR", path);
            }
            assert_eq!(cargo_target_directory(cargo).unwrap(), root.join(expected));
        }
    }
}
