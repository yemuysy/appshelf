# AppShelf

English · [简体中文](README.zh-CN.md) · Windows x64 · MIT

Save a local JSON list of applications and chosen display preferences. On a new PC, compare the list, approve missing installs, then restore preferences. Installers are not embedded. Reinstallation requires a network connection.

<!-- gallery -->

[Download](https://github.com/yemuysy/appshelf/releases/latest) · [All releases](https://github.com/yemuysy/appshelf/releases)

[![CI](https://github.com/yemuysy/appshelf/actions/workflows/check.yml/badge.svg)](https://github.com/yemuysy/appshelf/actions) [![Release](https://img.shields.io/github/v/release/yemuysy/appshelf)](https://github.com/yemuysy/appshelf/releases) [![MIT](https://img.shields.io/badge/license-MIT-25805f)](LICENSE)

![Select apps to migrate](docs/screenshots/en/overview.png)

App interface shown with sample data.

## Review installed and missing packages

![Review installed and missing packages](docs/screenshots/en/detail.png)

![Check portable versions and rollback availability](docs/screenshots/en/portable.png)

## AppShelf Settings

![Language and version controls in AppShelf Settings](docs/screenshots/en/settings.png)

Choose **Settings…** at the bottom left or press Ctrl + comma. Existing language choices carry over. Changes save immediately. Esc returns to the current list. **App preferences** in the inventory selects third-party preferences for migration.

Lists show up to 100 rows per page. Search and sorting cover the full tab. The header checkbox selects eligible matches across all pages. Selections persist when paging and filtering. Review the total and confirmation list before proceeding. Portable apps includes QuickFind. DevPanel's Projects view replaces the archived ProjectHub.

<!-- /gallery -->

**Portable apps** reads file versions of the nine suite programs in sibling folders, including DevPanel/Preview. Check one entry at a time on GitHub. If multiple copies appear, confirm the path. Restore uses a previous executable saved by the portable updater. These entries stay separate from WinGet exports.

## Using AppShelf

1. Extract the portable ZIP. Keep WebView2Loader.dll alongside AppShelf.exe if included. Open AppShelf.exe on Windows with WinGet and WebView2 installed. This build is unsigned.
2. In My software, check the packages you need. The header checkbox affects only eligible, filtered rows. Selection persists across tabs. The Manual tab captures recognized unmatched-package notices, which may include drivers and system components. These are reminders only. Coverage depends on WinGet version, language and source.
3. Optionally choose App preferences and export to a new JSON filename. Save it somewhere you can access after reinstallation. Package IDs, versions and selected display options are plain text. Keep the file private.
4. Import the file on the destination PC. JSON exports limited to the WinGet community source are also accepted. Review the exact IDs and source in Restore preview. Only approve trusted entries. Import alone does not run commands.
5. Installed packages are skipped regardless of version. WinGet installs missing packages sequentially using current versions. Windows may request elevation. AppShelf does not auto-accept agreements or force reboots. Packages requiring interaction may fail. Check exit codes in Activity and retry after resolving the issue. Stop cancels subsequent jobs only. Wait for the current job before closing. Rescan to verify installed versions.
6. Preferences require a separate confirmation. Launch the target app once, exit it completely and rescan. Only 6 Everything and 9 ShareX boolean display preferences are supported. Missing keys are skipped. Only the standard UTF-8 Everything.ini and ShareX ApplicationConfig.json locations are supported. A complete .bak copy is saved beside each changed file. Backups may contain personal data. Never share them. To roll back, close the app, keep a copy of its current settings and restore the backup under the original filename.

## Controls and privacy

- Ctrl+F searches, Ctrl+R rescans, Ctrl+O imports, Ctrl+S exports, Ctrl+B toggles the sidebar and Ctrl+1 through 3 switch tabs.
- Select English, Simplified Chinese or the system language in Settings. The selection stays on the device. Appearance follows the system. Activity keeps the last 1,000 entries for the current session.
- Nothing is selected initially. Scanning uses winget export and can contact the software source. AppShelf reads local settings to extract allowlisted display options and removes the temporary scan file. AppShelf does not upload your manifest. Imported preferences are restricted to known boolean keys. A manifest cannot specify commands or destination paths.
- This build is for Windows only. It does not uninstall software or migrate drivers, accounts or credentials.

## Development

Use stable Rust and the Tauri 2 Windows prerequisites. Frontend tests use Node.js. Run from the repository root.

~~~sh
cargo test --locked --no-default-features
node tests/messages.cjs
node tests/ui.cjs "<Chrome or Chromium executable>"
cargo build --locked --release
~~~

Restore tests use disposable fixtures. UI tests mock WinGet and never install software. On Windows, optionally run cargo test --locked --no-default-features real_inventory -- --ignored to exercise the real scan. Windows GNU builds also require the generated WebView2Loader.dll.

## Updates and recovery

Open **Settings → Version & updates** to check stable releases on demand. The Windows x64 portable updater checks the archive against the SHA-256 digest published by GitHub. The digest is not a code signature. Finish active tasks, close the app, check the destination and type YES to replace the executable. Extract a full release separately when dependencies change.

The previous executable is kept under Versions. Select Restore previous in the version dialog. If startup fails, exit all instances, save the current executable separately and copy the desired version back under its original filename. Rollback covers the main binary only. User files and settings are separate. No rollback exists on a fresh install.

Main branch builds produce test packages. Push a matching vX.Y.Z tag to publish after required checks pass. Windows packages are unsigned.
