<p align="center">
  <img src="assets/logo.png" width="120" height="120" alt="Hackintosh Installer">
</p>

<p align="center">
  <a href="https://github.com/berksemerci/hackintosh-installer/actions/workflows/ci.yml"><img alt="Windows and Linux CI" src="https://github.com/berksemerci/hackintosh-installer/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/berksemerci/hackintosh-installer/releases/tag/v1.0.0"><img alt="Version 1.0.0" src="https://img.shields.io/badge/version-1.0.0-5354bb"></a>
  <img alt="Windows and Linux x86-64" src="https://img.shields.io/badge/Windows_%C2%B7_Linux-x86__64-167e83">
  <a href="https://github.com/acidanthera/OpenCorePkg/tree/1.0.8"><img alt="OpenCore 1.0.8" src="https://img.shields.io/badge/OpenCore-1.0.8-374664"></a>
  <a href="LICENSE"><img alt="GPL-3.0-only" src="https://img.shields.io/badge/license-GPL--3.0--only-405d91"></a>
</p>

<h2 align="center">Know your hardware. Build your EFI.</h2>

<p align="center">
  Hackintosh Installer is a Rust desktop app and command-line tool for Windows and Linux.<br>
  Check macOS compatibility, prepare an OpenCore USB from open-source components,<br>
  and maintain your boot files after installation.
</p>

![Hardware overview with a macOS Sequoia recommendation for a sample Z390 desktop](docs/en/wizard.png)

[Quick start](#quick-start) · [Screenshots](#screenshots) · [USB preparation](#usb-preparation) · [EFI maintenance](#efi-maintenance) · [Command line](#command-line) · [Türkçe](README.tr.md)

## Quick start

### Download v1.0.0

Choose one package and its matching checksum. The [English release notes](https://github.com/berksemerci/hackintosh-installer/releases/tag/v1.0.0) include verification commands for each platform. If you use v0.9.0, install v1.0.0 manually to enable future in-app updates.

| Platform | Package | Download | Checksum |
| --- | --- | --- |
| Windows x86-64 | Installer | [EXE](https://github.com/berksemerci/hackintosh-installer/releases/download/v1.0.0/hackintosh-installer-1.0.0-windows-x86_64-setup.exe) | [SHA-256](https://github.com/berksemerci/hackintosh-installer/releases/download/v1.0.0/hackintosh-installer-1.0.0-windows-x86_64-setup.exe.sha256) |
| Windows x86-64 | Portable | [ZIP](https://github.com/berksemerci/hackintosh-installer/releases/download/v1.0.0/hackintosh-installer-1.0.0-windows-x86_64.zip) | [SHA-256](https://github.com/berksemerci/hackintosh-installer/releases/download/v1.0.0/hackintosh-installer-1.0.0-windows-x86_64.zip.sha256) |
| Debian / Ubuntu x86-64 | Installer | [DEB](https://github.com/berksemerci/hackintosh-installer/releases/download/v1.0.0/hackintosh-installer-1.0.0-linux-x86_64.deb) | [SHA-256](https://github.com/berksemerci/hackintosh-installer/releases/download/v1.0.0/hackintosh-installer-1.0.0-linux-x86_64.deb.sha256) |
| Linux x86-64 | Portable | [TAR.GZ](https://github.com/berksemerci/hackintosh-installer/releases/download/v1.0.0/hackintosh-installer-1.0.0-linux-x86_64.tar.gz) | [SHA-256](https://github.com/berksemerci/hackintosh-installer/releases/download/v1.0.0/hackintosh-installer-1.0.0-linux-x86_64.tar.gz.sha256) |

- **Windows** — Run Setup for a per-user installation with a Start menu shortcut, or extract the ZIP and open `hackintosh-installer.exe`.
- **Debian / Ubuntu** — Run `sudo apt install ./hackintosh-installer-1.0.0-linux-x86_64.deb` in the download directory. Use the package manager for future upgrades.
- **Portable Linux** — Extract the TAR.GZ and run `./hackintosh-installer gui` from the extracted folder.

### Build from source

Use a Windows or Linux **x86-64** computer with stable Rust, Cargo and `curl` on your PATH. Windows uses PowerShell and CIM. Linux uses procfs, sysfs and `lsblk`.

```sh
git clone https://github.com/berksemerci/hackintosh-installer.git
cd hackintosh-installer
cargo build --release --locked
cargo run --release --locked -- gui
```

After building, launch `target\release\hackintosh-installer.exe` on Windows or `./target/release/hackintosh-installer` on Linux. The Windows GUI starts without a console window. The app starts in Turkish. Select **Ayarlar → English** to switch languages.

1. **Review the scan** under *Hardware*. Check the detected CPU, motherboard, GPU, network adapters and storage against the machine you plan to use.
2. **Choose a target** under *macOS version*. The app compares nine reference versions from High Sierra through Tahoe. Open *Compatibility* to see why a version was recommended or ruled out.
3. **Prepare a draft** under *EFI setup*. Review the SMBIOS profile, ACPI tables and package versions, then choose a new output folder.
4. **Check the result** in `draft/`. Review `report.json`, `ocvalidate.log` and `EFI/OC/config.plist`. Use the seven-step *Installation guide* checklist before preparing a USB drive.

> [!IMPORTANT]
> A successful `ocvalidate` check confirms that the configuration passes OpenCore’s rules. It cannot verify a physical boot. Check firmware settings, ACPI paths, USB mapping, graphics acceleration and any required CPU patches. Keep a working boot USB and a separate backup of your EFI.

## Language and app updates

English and Turkish are available in both installed and portable builds.

![Language and application update preferences](docs/en/settings.png)

- Choose **Settings → Language** to switch the interface, hardware recommendations and newly generated guides immediately. Use `hackintosh-installer --lang en scan` or `--lang tr scan` to override the saved language for one run.
- The GUI checks the latest stable GitHub release at startup by default. Turn this off in Settings or use **Check now** for a manual check. The check contacts GitHub without sending a hardware report.
- Automatic installation is **off by default**. Enable it to download newer stable builds when the app is idle. The updater checks GitHub asset digests and the matching SHA-256 file before replacing the executable. The application directory must be writable. Close and reopen the app to run the new version.
- Application updates leave your EFI, kexts and configuration files alone. Use **EFI maintenance** to update boot components separately.

Preferences are stored in `%APPDATA%\hackintosh-installer\settings.json` on Windows and `$XDG_CONFIG_HOME/hackintosh-installer/settings.json` on Linux (default `~/.config/hackintosh-installer/settings.json`).

## Screenshots

These v1.0 screens use a sample Intel Core i7-9700K, Z390 and Radeon RX 6600 configuration. Select any image for the full-size view.

| Hardware inventory | macOS version comparison |
| :---: | :---: |
| [![Hardware inventory with PCI devices and storage firmware](docs/en/hardware.png)](docs/en/hardware.png) | [![Recommended, conditional and blocked macOS versions](docs/en/versions.png)](docs/en/versions.png) |
| **Compatibility findings** | **EFI preparation plan** |
| [![Storage warnings and network driver recommendations](docs/en/compatibility.png)](docs/en/compatibility.png) | [![Selected SMBIOS, packages and ACPI tables](docs/en/efi-plan.png)](docs/en/efi-plan.png) |
| **Installation checklist** | **Post-install EFI transfer** |
| [![Seven-step installation guide](docs/en/guide.png)](docs/en/guide.png) | [![Example USB source and EFI system partition before confirmation](docs/en/maintenance.png)](docs/en/maintenance.png) |

## USB preparation

Under **EFI setup**, choose a macOS target and a new output folder. For a matching hardware profile, enable **Also create a verified OpenCore.img** to build and verify an MBR/FAT32 boot image. If the profile is blocked or needs manual changes, prepare and review the EFI draft first.

**The v1.0 app never downloads macOS or a DMG.** Offline installation requires a separate installer you already have. The USB does not install macOS by itself.

For [OpenNetworkBoot](https://dortania.github.io/docs/release/Configuration.html#opennetworkboot), enable **UEFI HTTPS network boot**. Supply an HTTPS boot URL from a trusted server or leave the field blank for a DHCP-provided boot URL. The address is stored in the EFI configuration. Never enter credentials. UEFI must support the network adapter and trust the server certificate. OpenCore can load an image and matching chunklist at boot from a configured source. It does not discover Apple download URLs automatically.

Under **Boot USB**, select the folder containing `report.json` and the reviewed EFI. Choose one of these methods.

| Method | What happens |
| --- | --- |
| Copy to a mounted FAT32 USB | Adds only `EFI`. Stops if an EFI directory already exists. Other folders stay in place. |
| Create a disk image | Creates a new MBR/FAT32 `.img` file without writing to a physical drive. |
| Partition and format a USB | Replaces the partition layout on the selected drive after a device-specific confirmation. |

> [!WARNING]
> **Formatting erases all partitions on the selected USB drive.** Back up its contents first. Keep the app and the draft on a different drive. Verify the model, serial number and capacity before entering the erase code.

Automatic formatting supports USB devices with a readable serial number, 512-byte logical sectors and a capacity of 1 GiB to 2 TiB. Windows requires administrator privileges and creates an active FAT32 partition of up to 30 GiB. On Linux, unmount all partitions on the removable device and grant write access to the device. Linux writes a verified image sized to the installation files. Remaining space stays unallocated.

Wait for SHA-256 verification. Reconnect the drive. Choose the USB in the UEFI menu, then select your separate installer or configured network boot entry.

### Network Recovery in v1.1 (main)

Replace the example host with a trusted HTTPS server that already serves matching `BaseSystem.dmg` and signed `BaseSystem.chunklist` files. A trailing slash adds `BaseSystem.dmg` to a directory path. The app writes the URI to the EFI without contacting the server. With DHCP, advertise the full HTTPS file URI.


```sh
hackintosh-installer bundle recovery-usb --boot-url https://boot.example.org/recovery/ --net-stack firmware
hackintosh-installer bundle dhcp-usb --boot-url dhcp --net-stack tls
```

Start with **firmware**. Choose **tls** if only TLS is missing, **http** to add DNS, HTTP Boot and TLS over an existing IP stack, or **full** for a missing network stack. All profiles require HTTPS. Avoid duplicate firmware drivers. See the [OpenCore driver checks](https://github.com/acidanthera/OpenCorePkg/blob/1.0.8/Platform/OpenNetworkBoot/README.md).

Connect Ethernet, boot the USB and select HTTPS in OpenCore. OpenCore loads the pair and verifies the image with `DmgLoading=Signed`. Check internet access again inside Recovery before starting installation. macOS Ethernet kexts cannot supply a UEFI NIC driver.

Review `platform.booter_quirks` in the report. Automatic memory map settings cover desktop Core generations 8–9 with Z390/B360/H310/H370 and generation 10 with Z490/B460/H470. Verify firmware MAT support before booting.

## EFI maintenance

After a successful USB boot, open *EFI maintenance* and select *Scan partitions*. Windows can list FAT32 EFI system partitions without drive letters. On Linux, mount the USB and system EFI partitions first. The destination must be writable and have room for a staged copy.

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
hackintosh-installer bundle Boot-package --macos 15.0
hackintosh-installer image EFI-draft/draft OpenCore.img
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

**Keep generated identities private.** Never publish a populated `config.plist`, an EFI backup or an unreviewed hardware report. Downloads contact GitHub for selected packages and application updates. The app does not upload your hardware report or configuration for validation.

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
