# DiskForge

[Version française](README.md) · [Source code](https://github.com/LylianMichel/DiskForge) · [License](LICENSE)

DiskForge is an open-source desktop application for storage analysis and local file browsing, built with Rust, Tauri 2, React/TypeScript and SQLite.

## Planned public V1

**DiskForge + FileForge, local only.** Intended scope, subject to acceptance testing:

- Analyze authorized folders and visualize disk usage.
- Browse and search local files.
- Identify duplicate candidates for analysis, not deletion.
- Perform verified copies without overwriting existing files, retaining the original.
- View local reports, use light/dark appearance and install the validated desktop package.

Real moves, overwrites, trash, SMB, automatic game detection, network SyncForge and HomeCloud are deferred to later releases. These features are not announced as available in V1. The external reader remains disabled pending its separate trust validation.

## Current status

**Technical version: 0.1.0. The current candidate is not approved for distribution.** The planned target is Windows 11, x64 and ARM64. Successful CI runs and synthetic test fixtures are not a clean installation, a complete native user journey or a signed public release. See the [release checklist and historical evidence (French)](docs/versioning-release-v1.md) and [technical details (French)](README.md#état-de-développement-et-preuves-historiques).

**Latest verified checkpoint, 31 December 2026, 18:00 CET:** #718 replaces the yanked `field-offset` version and #719 adds FR/EN presentation labels for FileForge volume browsing. [Integrated CI run 52989260885](https://github.com/LylianMichel/DiskForge/actions/runs/52989260885) succeeded for `57e43ae5d847756f048a3d6ddfc4e5493a45582c`. [Test build #24](https://github.com/LylianMichel/DiskForge/actions/runs/52981698689), which predates #719, produced four unsigned x64/ARM64 candidates (988 tests passed, 34 ignored); it does not establish final installation or validate the latest tree. No public download is recommended. The [collected notices and evidence](docs/release-notices-checklist.md) do not establish redistribution compliance. #713, #623, #44 and #134 remain open; #673 remains partial, with no global language selector enabled.

**Development checkpoint, 31 December 2026, 12:40 CET (historical):** #714 (FileForge documentation), #715 (additional FR/EN presentation labels) and #716 (notices preparation) are merged. [Integrated CI run 52954899572](https://github.com/LylianMichel/DiskForge/actions/runs/52954899572) for commit `d630de829398becb1825e12186a6d0b5aae15cc1` passed both Linux and Windows ARM64 jobs, without a new installer. Development tickets #39, #41–43, #106 and #107 are closed; this does not approve the final candidate. [Final acceptance #713](docs/versioning-release-v1.md), [distribution notices](docs/release-notices-checklist.md) and signing #623 remain mandatory before the separate #44/#134 release decision. Localization #673 remains partial.

**Atlas development checkpoint, 31 December 2026 (historical):** all twelve Atlas PRs
(#699–#710) are merged into `dev` `6b6711e470d3cbfac3ea02d427ab366d4e63ff90`.
[General CI run 52927002843](https://github.com/LylianMichel/DiskForge/actions/runs/52927002843)
passed both Linux and Windows ARM64 jobs, without building a new installer.
The light/dark palette, dashboard, results, FileForge, reports, game
inventory and history have been refined. Development tickets
[#106](https://github.com/LylianMichel/DiskForge/issues/106) and
[#107](https://github.com/LylianMichel/DiskForge/issues/107) are closed:
tab recovery with a missing volume, volume reconnection and navigation
from analysis results were confirmed by the developer on an earlier
candidate. See the issue reports for limitations. Milestone
[#39](https://github.com/LylianMichel/DiskForge/issues/39) is closed for the
verified-copy scope (original retained); native moves are deferred to
[#712](https://github.com/LylianMichel/DiskForge/issues/712), without activation.
Final distribution,
redistributed-component notices and code signing
([#623](https://github.com/LylianMichel/DiskForge/issues/623)) remain separate.

**Development checkpoint, 30 December 2026:** a redesigned multicolour
interface, softer light theme, NSIS setup artwork and keyboard shortcut to
the main content have been integrated. Individual FR/EN components and
fictional user journeys are present, but the application remains French by
default: no global language selector or complete native-window translation
is available. [General CI run 52756926930](https://github.com/LylianMichel/DiskForge/actions/runs/52756926930)
passed both Linux and Windows ARM64 jobs for exact development commit
`a5b537de422f07267ae64c7aeb9948fdfce3258c` (Tauri build without installer).
This is not validation of new x64/ARM64 installers, visual acceptance or
code signing. See the [changelog (French)](CHANGELOG.md) and
[historical installation evidence (French)](docs/versioning-release-v1.md).

## Installation and manual updates

These instructions apply **only after an approved installer is published**; no current public download or final installer is recommended here.

1. Consult official publications in the [GitHub repository](https://github.com/LylianMichel/DiskForge).
2. Select the installer for the matching Windows architecture.
3. Verify its origin, SHA-256 checksum and signature according to the release instructions. A checksum alone is not proof of trust.
4. Follow the validated installation or manual update procedure, backing up required settings and data. Never disable Windows protections.

WebView2 Runtime is required for the Windows desktop application; its installation mode depends on the validated package. No automatic update mechanism, final signed installer or validated current download is attested here.

## Development

Use the existing repository. The development stack requires Git, compatible Node.js and npm, Rust stable and Cargo. Windows native builds also require WebView2, appropriate MSVC build tools and Windows SDK. See the [official Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) and [development setup and verification history (French)](README.md#développement).

The web development preview uses fictional data only and cannot perform native operations. Do not test experimental builds on personal files; use dedicated fictional fixtures and preserve existing permissions. Reports, logs and local SQLite data may contain sensitive metadata; do not share them without review.

## License and project information

DiskForge's own contributions are made available under the [GNU General Public License, version 3 only](LICENSE) (`GPL-3.0-only`). Third-party components retain their respective licenses and attribution requirements. See [licensing and provenance (French)](docs/licensing.md). The source license is not an approval to distribute an installer, nor a security certification.

- [Project repository](https://github.com/LylianMichel/DiskForge)
- [Issue tracker](https://github.com/LylianMichel/DiskForge/issues)
- [Changelog (French)](CHANGELOG.md)
- [Release and versioning checklist (French)](docs/versioning-release-v1.md)
- [Detailed technical and historical documentation (French)](README.md#état-de-développement-et-preuves-historiques)
