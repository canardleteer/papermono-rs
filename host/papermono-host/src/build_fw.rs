//! Host-only Xtensa build + `save-image`. No USB.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use espflash::target::Chip;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::Error;

const ESP_TARGET: &str = "xtensa-esp32s3-none-elf";

// Measured stock factory partition on C153 and C153-Lite. See the hardware
// skill's references/measure.md. Live flashes use each unit's snapshot size.
const STOCK_FACTORY_BYTES: usize = 15 * 1024 * 1024;

// Espressif ESP32-S3 Firmware Image Format and ESP-IDF esp_app_format.h.
const IMAGE_MAGIC: u8 = 0xE9;
const IMAGE_HEADER_BYTES: usize = 24;
const IMAGE_SEGMENT_LIMIT: u8 = 16;
const SEGMENT_HEADER_BYTES: usize = 8;
const FLASH_SIZE_CODE_16_MIB: u8 = 4;
const CHECKSUM_SEED: u8 = 0xEF;
const CHECKSUM_ALIGNMENT: usize = 16;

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

/// Build one firmware member and publish a validated flash payload next to the ELF.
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
    let output_dir = target_dir.join(ESP_TARGET).join(profile);
    let elf = output_dir.join(package);
    if !elf.is_file() {
        return Err(Error::Device(format!(
            "expected ELF missing after build: {}",
            elf.display()
        )));
    }

    // Each invocation must validate its own new output, even if a previous
    // build left a binary with the same name. Publish only after validation.
    let staging = tempfile::tempdir_in(&output_dir)?;
    let bin_name = format!("{}.bin", args.image.bin_stem());
    let packed = staging.path().join(&bin_name);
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
        .arg(&packed)
        .status()
        .map_err(|error| Error::Device(format!("failed to spawn espflash save-image: {error}")))?;
    if !status.success() {
        return Err(Error::Device(
            "espflash save-image failed (need host-only espflash on PATH)".into(),
        ));
    }
    let bytes = fs::read(&packed)
        .map_err(|error| Error::Device(format!("cannot read save-image payload: {error}")))?;
    validate_packaged_app(&bytes)
        .map_err(|reason| Error::Device(format!("{package} application image: {reason}")))?;

    let bin = output_dir.join(bin_name);
    fs::rename(packed, &bin)?;
    eprintln!(
        "{package} factory partition: {} bytes used, {} bytes free",
        bytes.len(),
        STOCK_FACTORY_BYTES - bytes.len(),
    );
    Ok(BuildFwOutput { elf, bin })
}

/// Check an unsigned ESP32-S3 application image produced by the host packer.
///
/// Format: <https://docs.espressif.com/projects/esptool/en/latest/esp32s3/advanced-topics/firmware-image-format.html>.
fn validate_packaged_app(image: &[u8]) -> Result<(), String> {
    if image.len() > STOCK_FACTORY_BYTES {
        return Err(format!(
            "{} bytes exceeds the {STOCK_FACTORY_BYTES}-byte stock factory partition",
            image.len()
        ));
    }
    let (header, mut rest) = image
        .split_at_checked(IMAGE_HEADER_BYTES)
        .ok_or("truncated image header")?;
    let segment_count = header[1];
    let chip_id = u16::from_le_bytes([header[12], header[13]]);
    if header[0] != IMAGE_MAGIC || chip_id != Chip::Esp32s3.id() {
        return Err("expected ESP32-S3 image magic and chip ID".into());
    }
    if header[2] > 3 || header[3] >> 4 != FLASH_SIZE_CODE_16_MIB {
        return Err("expected a supported SPI mode and the 16 MiB flash size code".into());
    }
    if !(1..=IMAGE_SEGMENT_LIMIT).contains(&segment_count) {
        return Err(format!("invalid segment count {segment_count}"));
    }
    let digest_appended = match header[23] {
        0 => false,
        1 => true,
        _ => return Err("invalid SHA-256 flag".into()),
    };

    let mut checksum = CHECKSUM_SEED;
    for segment in 1..=segment_count {
        let (segment_header, contents) = rest
            .split_at_checked(SEGMENT_HEADER_BYTES)
            .ok_or_else(|| format!("truncated segment {segment} header"))?;
        let address = u32::from_le_bytes(segment_header[..4].try_into().unwrap());
        let size = u32::from_le_bytes(segment_header[4..].try_into().unwrap());
        if address.checked_add(size).is_none() {
            return Err(format!("segment {segment} address range overflows"));
        }
        let (data, remainder) = contents
            .split_at_checked(size as usize)
            .ok_or_else(|| format!("truncated segment {segment} data"))?;
        checksum = data.iter().fold(checksum, |acc, byte| acc ^ byte);
        rest = remainder;
    }

    let offset = image.len() - rest.len();
    let padding_len = CHECKSUM_ALIGNMENT - 1 - offset % CHECKSUM_ALIGNMENT;
    let (padding, footer) = rest
        .split_at_checked(padding_len)
        .ok_or("truncated checksum padding")?;
    let (&stored_checksum, digest) = footer.split_first().ok_or("missing image checksum")?;
    if padding.iter().any(|&byte| byte != 0) || checksum != stored_checksum {
        return Err("nonzero checksum padding or incorrect segment checksum".into());
    }
    if digest_appended {
        let without_digest = &image[..offset + padding_len + 1];
        if digest != Sha256::digest(without_digest).as_slice() {
            return Err("incorrect SHA-256 digest or footer length".into());
        }
    } else if !digest.is_empty() {
        return Err("unexpected bytes after the checksum".into());
    }
    Ok(())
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

    /// One 4-byte segment with 11 bytes of footer padding and a checksum.
    fn fixture_app(sha256: bool) -> Vec<u8> {
        let mut image = vec![0; 48];
        image[..4].copy_from_slice(&[0xE9, 1, 2, 0x40]);
        image[12] = 9;
        image[23] = u8::from(sha256);
        image[24..32].copy_from_slice(&[0, 0, 0x37, 0x40, 4, 0, 0, 0]);
        image[32..36].copy_from_slice(&[1, 2, 4, 8]);
        image[47] = 0xE0;
        if sha256 {
            let digest = Sha256::digest(&image);
            image.extend_from_slice(&digest);
        }
        image
    }

    #[test]
    fn validates_application_format_with_optional_digest() {
        for sha256 in [false, true] {
            let image = fixture_app(sha256);
            assert_eq!(validate_packaged_app(&image), Ok(()));
            for length in [0, 23, 31, 35, 46, image.len() - 1] {
                assert!(validate_packaged_app(&image[..length]).is_err(), "{length}");
            }
            for offset in [0, 1, 2, 3, 12, 23, 28, 32, 36, 47] {
                let mut corrupted = image.clone();
                corrupted[offset] ^= 0x80;
                assert!(validate_packaged_app(&corrupted).is_err(), "{offset}");
            }
            let mut trailing = image;
            trailing.push(0);
            assert!(validate_packaged_app(&trailing).is_err());
        }
        let mut bad_digest = fixture_app(true);
        bad_digest[79] ^= 1;
        assert!(validate_packaged_app(&bad_digest).is_err());
    }

    #[test]
    fn accepts_an_image_at_the_factory_limit() {
        let mut image = fixture_app(false);
        image.resize(STOCK_FACTORY_BYTES, 0);
        // Extend the zero-filled segment to the aligned checksum. All added
        // bytes are zero, so the XOR is unchanged after moving the checksum.
        image[47] = 0;
        let data_len = (STOCK_FACTORY_BYTES - 36) as u32;
        image[28..32].copy_from_slice(&data_len.to_le_bytes());
        image[STOCK_FACTORY_BYTES - 1] = 0xE0;
        assert_eq!(validate_packaged_app(&image), Ok(()));
        image.push(0);
        assert!(validate_packaged_app(&image)
            .unwrap_err()
            .contains("stock factory partition"));
    }
}
