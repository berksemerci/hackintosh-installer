<p align="center">
  <img src="assets/logo.png" width="120" height="120" alt="Hackintosh Installer">
</p>

<p align="center">
  <a href="https://github.com/berksemerci/hackintosh-installer/actions/workflows/ci.yml"><img alt="Windows and Linux CI" src="https://github.com/berksemerci/hackintosh-installer/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/berksemerci/hackintosh-installer/releases/tag/v0.9.0"><img alt="Version 0.9.0" src="https://img.shields.io/badge/version-0.9.0-5354bb"></a>
  <img alt="Windows and Linux x86-64" src="https://img.shields.io/badge/Windows_%C2%B7_Linux-x86__64-167e83">
  <a href="https://github.com/acidanthera/OpenCorePkg/tree/1.0.8"><img alt="OpenCore 1.0.8" src="https://img.shields.io/badge/OpenCore-1.0.8-374664"></a>
  <a href="LICENSE"><img alt="GPL-3.0-only" src="https://img.shields.io/badge/license-GPL--3.0--only-405d91"></a>
</p>

<h2 align="center">Know your hardware. Build your EFI.</h2>

<p align="center">
  Hackintosh Installer is a Rust desktop app and command-line tool for Windows and Linux.<br>
  Check which macOS versions fit your hardware, prepare an OpenCore EFI and Recovery USB,<br>
  and maintain your boot files after installation.
</p>

![Hardware overview with a macOS Sequoia recommendation for a sample Z390 desktop](docs/wizard.png)

[Quick start](#quick-start) · [Screenshots](#screenshots) · [USB preparation](#usb-preparation) · [EFI maintenance](#efi-maintenance) · [Command line](#command-line) · [Türkçe](README.tr.md)

## Quick start

### Download v0.9.0

Download the archive and matching checksum for your platform. See the [release notes](https://github.com/berksemerci/hackintosh-installer/releases/tag/v0.9.0) for verification commands and changes in this version.

| Platform | Download | Checksum | Start after extracting |
| --- | --- | --- | --- |
| Windows x86-64 | [ZIP](https://github.com/berksemerci/hackintosh-installer/releases/download/v0.9.0/hackintosh-installer-0.9.0-windows-x86_64.zip) | [SHA-256](https://github.com/berksemerci/hackintosh-installer/releases/download/v0.9.0/hackintosh-installer-0.9.0-windows-x86_64.zip.sha256) | Double-click `hackintosh-installer.exe`. |
| Linux x86-64 | [TAR.GZ](https://github.com/berksemerci/hackintosh-installer/releases/download/v0.9.0/hackintosh-installer-0.9.0-linux-x86_64.tar.gz) | [SHA-256](https://github.com/berksemerci/hackintosh-installer/releases/download/v0.9.0/hackintosh-installer-0.9.0-linux-x86_64.tar.gz.sha256) | Run `./hackintosh-installer gui` in the application folder. |

The portable builds require `curl` for downloads and Python 3.8 or later for Apple Recovery. They include the application and license files. The app downloads OpenCore and selected packages when you prepare a draft.

### Build from source

Use a Windows or Linux **x86-64** computer with stable Rust, Cargo and `curl` on your PATH. Windows uses PowerShell and CIM. Linux uses procfs, sysfs and `lsblk`. Recovery downloads also require Python 3.8 or later.

```sh
git clone https://github.com/berksemerci/hackintosh-installer.git
cd hackintosh-installer
cargo build --release --locked
cargo run --release --locked -- gui
```

After building, launch `target\release\hackintosh-installer.exe` on Windows or `./target/release/hackintosh-installer` on Linux. The Windows GUI starts without a console window. The current interface and generated installation guide are in Turkish.

1. **Review the scan** under *Donanım*. Check the detected CPU, motherboard, GPU, network adapters and storage against the machine you plan to use.
2. **Choose a target** under *macOS seçimi*. The app compares nine reference versions from High Sierra through Tahoe. Open *Uyumluluk* to see why a version was recommended or ruled out.
3. **Prepare a draft** under *EFI hazırlığı*. Review the SMBIOS profile, ACPI tables and package versions, then choose a new output folder.
4. **Check the result** in `draft/`. Review `report.json`, `ocvalidate.log` and `EFI/OC/config.plist`. Use the seven-step *Kurulum rehberi* checklist before preparing a USB drive.

> [!IMPORTANT]
> A successful `ocvalidate` check confirms that the configuration passes OpenCore’s rules. It cannot verify a physical boot. Check firmware settings, ACPI paths, USB mapping, graphics acceleration and any required CPU patches. Keep a working boot USB and a separate backup of your EFI.

## Screenshots

These v0.9 screens use a sample Intel Core i7-9700K, Z390 and Radeon RX 6600 configuration. Select any image for the full-size view.

| Hardware inventory | macOS version comparison |
| :---: | :---: |
| [![Hardware inventory with PCI devices and storage firmware](docs/hardware.png)](docs/hardware.png) | [![Recommended, conditional and blocked macOS versions](docs/versions.png)](docs/versions.png) |
| **Compatibility findings** | **EFI preparation plan** |
| [![Storage warnings and network driver recommendations](docs/compatibility.png)](docs/compatibility.png) | [![Selected SMBIOS, packages and ACPI tables](docs/efi-plan.png)](docs/efi-plan.png) |
| **Installation checklist** | **Post-install EFI transfer** |
| [![Seven-step installation guide](docs/guide.png)](docs/guide.png) | [![Example USB source and EFI system partition before confirmation](docs/maintenance.png)](docs/maintenance.png) |

## USB preparation

In *Recovery / USB*, select the draft folder containing `report.json`. Allow at least 2 GiB of free space for the download. The bundled workflow uses OpenCore’s `macrecovery` utility to request recovery files from Apple. Apple determines the available build. The resulting USB requires internet access during installation.

| Method | What happens |
| --- | --- |
| Copy to a mounted FAT32 USB | Adds `EFI` and `com.apple.recovery.boot`. Stops if either directory already exists. |
| Create a disk image | Creates a new MBR/FAT32 `.img` file without writing to a physical drive. |
| Partition and format a USB | Replaces the partition layout on the selected drive after a device-specific confirmation. |

> [!WARNING]
> **Formatting erases all partitions on the selected USB drive.** Back up its contents first. Keep the app and the draft on a different drive. Verify the model, serial number and capacity before entering the erase code.

Automatic formatting supports USB devices with a readable serial number, 512-byte logical sectors and a capacity of 1 GiB to 2 TiB. Windows requires administrator privileges and creates an active FAT32 partition of up to 30 GiB. On Linux, unmount all partitions on the removable device and grant write access to the device. Linux writes a verified image sized to the installation files. Remaining space stays unallocated.

Wait for SHA-256 verification to finish. Safely eject and reconnect the drive, then select it in the UEFI boot menu. If Recovery is hidden in the OpenCore picker, press Space.

## EFI maintenance

After a successful USB boot, open *EFI bakımı* and select *Bölümleri tara*. Windows can list FAT32 EFI system partitions without drive letters. On Linux, mount the USB and system EFI partitions first. The destination must be writable and have room for a staged copy.

- **Transfer a tested EFI.** Choose the USB source and the correct GPT EFI system partition. The app replaces `EFI/OC` and `EFI/BOOT/BOOTx64.efi`. It leaves Microsoft and Linux bootloader directories and UEFI boot order alone. The fallback boot file can change.
- **Update OpenCore.** Test on a USB first. The app installs the [catalog version](catalog.json) of OpenCore, its bootstrap file, OpenRuntime and matching installed drivers and tools. Selecting this option can downgrade a newer OpenCore build.
- **Update kexts.** The app compares installed versions with the catalog. It skips newer, unknown and unrecognized versions. Updates preserve `config.plist`, SMBIOS values and ACPI tables. Vault-protected updates and automatic configuration schema migration are unsupported.

The app validates the staged configuration and enabled file paths, then reads back the target copy before switching files. Previous files move to a unique `HI-backup-*` directory at the volume root. If the switch fails, the app attempts to restore them.

<details>
<summary>Restore a previous EFI</summary>

Boot from your known-good USB and locate the backup directory shown in the operation result. Save the current files elsewhere. Restore the backed-up `OC` directory to `EFI/OC` and the backed-up `BOOT/BOOTx64.efi` to `EFI/BOOT/BOOTx64.efi` if present. Leave unrelated bootloaders in place. Keep an independent backup in case of power loss or drive failure.

</details>

## Command line

For a CLI-only build, run `cargo build --release --locked --no-default-features`. The examples below assume the resulting executable is on your PATH.

```sh
hackintosh-installer scan
hackintosh-installer prepare EFI-draft --macos 15.0
hackintosh-installer analyze EFI-draft/draft/report.json --macos 14.0
hackintosh-installer validate EFI-draft/draft/EFI/OC/config.plist
hackintosh-installer recovery EFI-draft/draft
hackintosh-installer image EFI-draft/draft recovery.img
```

`prepare` requires a new destination. If preparation fails, inspect `incomplete/` before retrying. To validate offline, pass a matching OpenCore ZIP as the second argument to `validate`.

| Command | Purpose |
| --- | --- |
| `drives` | List mounted FAT32 USB roots. |
| `usb <draft> <USB-root>` | Copy to an existing FAT32 partition. |
| `disks` | List eligible physical USB drives and erase codes. |
| `format-usb <draft> --erase <code>` | Erase the selected drive and prepare installation media. |
| `efi-list` | List USB and system EFI volumes and inspect installed kexts. |
| `efi-copy <USB-root> <ESP-root> --confirm` | Transfer a tested USB EFI to a system partition. |
| `efi-update <root> <mode> --confirm` | Apply `core`, `kexts` or `all` from the pinned catalog. |

## Compatibility and privacy

Hardware detection runs locally. The app uses [PCI network rules](network.json), [ACPI selections](acpi.json) and a [package catalog](catalog.json) with SHA-256 hashes. The scanner may withhold a recommendation when graphics acceleration, storage or SMBIOS support is uncertain. A missing recommendation warrants manual review.

<details>
<summary>What the generated EFI includes</summary>

The draft starts from the pinned OpenCore `Sample.plist`. It includes OpenRuntime, OpenHfsPlus, Lilu and VirtualSMC, plus matching drivers and kexts. The app checks the selected SSDT files and populates `ACPI/Add`. Review [platform-specific ACPI requirements](https://dortania.github.io/Getting-Started-With-ACPI/ssdt-platform.html) against your own firmware. The assistant does not analyze your DSDT.

For a supported [SMBIOS profile](https://dortania.github.io/OpenCore-Install-Guide/extras/smbios-support.html), preparation generates local identifiers. Unsupported profiles require manual configuration. Ryzen and Threadripper systems still require appropriate [AMD kernel patches](https://github.com/AMD-OSX/AMD_Vanilla). Verify [hardware limits](https://dortania.github.io/OpenCore-Install-Guide/macos-limits.html) and [kext requirements](https://dortania.github.io/OpenCore-Install-Guide/ktext.html) before booting.

</details>

**Keep generated identities private.** Never publish a populated `config.plist`, an EFI backup or an unreviewed hardware report. Downloads contact GitHub for selected packages and Apple for Recovery. The app does not upload your hardware report or configuration for validation.

## Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --no-default-features
cargo test --locked
```

[CI](.github/workflows/ci.yml) runs on Windows and Ubuntu. To run the archive tests locally, place each catalog ZIP in `target/` under its package name, such as `target/OpenCore.zip`. Add the AML files from `acpi.json` under their original filenames and run `cargo test --locked -- --include-ignored`.

To create a local package, run `pwsh -NoProfile -File scripts/package.ps1` with PowerShell 7.2 or later. The script builds for the current platform, extracts the archive, checks its contents and runs a local hardware scan using the extracted binary. The archive and its checksum are written to `target/dist/`. The scan report stays out of the archive.

When contributing a hardware rule, cite the source and include a test for both a matching device and a nonmatching device. Use synthetic data in reports and screenshots.

<details>
<summary>Linux desktop launcher</summary>

After building, install the executable, icon and desktop entry. Make sure `~/.local/bin` is on your desktop session’s PATH.

```sh
install -Dm755 target/release/hackintosh-installer ~/.local/bin/hackintosh-installer
install -Dm644 assets/logo.png ~/.local/share/icons/hicolor/256x256/apps/hackintosh-installer.png
install -Dm644 assets/hackintosh-installer.desktop ~/.local/share/applications/hackintosh-installer.desktop
```

</details>

## License and credits

Hackintosh Installer is licensed under [GPL-3.0-only](LICENSE). The bundled [Inter](https://github.com/rsms/inter/releases/tag/v4.1) fonts use the [SIL Open Font License](assets/fonts/LICENSE.txt). [OpenCore](https://github.com/acidanthera/OpenCorePkg) and other downloaded components retain their own licenses.

This independent project is unaffiliated with Apple, Acidanthera or Dortania.
