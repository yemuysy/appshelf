# AppShelf

English · [简体中文](README.zh-CN.md) · Windows x64 · MIT

Save a local JSON list of applications and chosen display preferences. On a new PC, compare the list, approve missing installs, then restore preferences. Installers are not embedded. Reinstallation requires a network connection.

<!-- gallery -->

[Download](https://github.com/yemuysy/appshelf/releases/latest) · [All releases](https://github.com/yemuysy/appshelf/releases)

[![CI](https://github.com/yemuysy/appshelf/actions/workflows/check.yml/badge.svg)](https://github.com/yemuysy/appshelf/actions) [![Release](https://img.shields.io/github/v/release/yemuysy/appshelf)](https://github.com/yemuysy/appshelf/releases) [![MIT](https://img.shields.io/badge/license-MIT-25805f)](LICENSE)

## Start with the local list

![Search local software while the source is updating, using sample data](docs/screenshots/en/local.png)

Startup and Refresh read up to 3,000 Windows uninstall entries for the current user and system without contacting WinGet. Portable programs and apps without uninstall records may be absent. Search names or versions. Selected local entries export as manual reminders. Very long records are view-only.

Choose **Match with WinGet** for reinstallable packages and preferences. During source updates, timeouts and cancellations, you can still browse the local list. The previous selection survives a failed match. A successful match is required before installing or applying preferences. Local reminders and matched selections export separately. Portable apps now includes model management under DocNest.

![Select apps to migrate](docs/screenshots/en/overview.png)

App interface shown with sample data.

## Review a Windows uninstall entry · 0.2.5

![Check an install location before uninstalling, with sample data](docs/screenshots/en/location.png)

In **My software → Details**, inspect or explicitly copy a verified install folder. **Open Windows Installed apps** opens the system page. Check the name and version there. AppShelf never runs an uninstall command from the registry.

For a one-time comparison, choose **Compare on next refresh** before uninstalling. Return to AppShelf and refresh. Only the selected entry is tracked during this session. Cancel before refreshing, dismiss the result or close the app to forget the check. Inventory locations are kept in memory and excluded from exports. Copying a path sends it to the system clipboard.

This conservative check supports ordinary directories under Program Files, Program Files (x86), Apps or soft on a fixed local volume. Links, ambiguous entries, incomplete lists, unsupported values and shared paths can prevent a result. The folder name must match the displayed app name to compare. A possible leftover only means the entry disappeared while the same folder remained. It could contain user data or be used elsewhere. AppShelf never deletes it.

## Review installed and missing packages

![Review installed and missing packages](docs/screenshots/en/detail.png)

![Check portable versions and rollback availability](docs/screenshots/en/portable.png)

## Cancel scans, resolve conflicts and close safely

- **Cancel scan** keeps the last successful inventory and selections. Select Match with WinGet to retry. The export command has a 100-second limit. Closing during a scan stops the scan and removes its temporary inventory. If Windows blocks process management, AppShelf reports the restriction and stops the scan.
- **Conflicting versions** for one package ID block import. IDs are case-insensitive. The previous list stays loaded. Keep the original file, verify the source and retain one version per ID in a copy. Identical WinGet entries merge. AppShelf lists reject repeated IDs, duplicate preference keys and mixed formats. Local side-by-side installations show **Multiple versions**. They stay excluded from installation and export with a blank version.
- **Stop after current** keeps the window open and leaves unprocessed items selected. Closing during installation or preference changes stops the queue, waits for the current item, briefly displays the result and exits. AppShelf never forces the installer to quit. Check for any pending Windows approval or installer prompts. When you return, rescan and reimport the original list to review missing packages before retrying.

![AppShelf shows the current package and stops the queue after a close request](docs/screenshots/en/closing.png)

<details>
<summary>See scan cancellation and import conflicts</summary>

![Cancel a rescan](docs/screenshots/en/scanning.png)

![The previous list stays loaded after an import conflict](docs/screenshots/en/conflict.png)

</details>

## AppShelf Settings

![Language and version controls in AppShelf Settings](docs/screenshots/en/settings.png)

Choose **Settings…** at the bottom left or press Ctrl + comma. Existing language choices carry over. Changes save immediately. Esc returns to the current list. **App preferences** in the inventory selects third-party preferences for migration.

Lists show up to 100 rows per page. Search and sorting cover the full tab. The header checkbox selects eligible matches across all pages. Selections persist when paging and filtering. Review the total and confirmation list before proceeding. Portable apps includes QuickFind. DevPanel's Projects view replaces the archived ProjectHub.

<!-- /gallery -->

**Portable apps** recognizes 11 products in sibling folders. The original eight support individual checks on GitHub, updates and rollback when a previous executable is available. AppShelf also checks the legacy DevPanel/Preview folder. If multiple copies appear, confirm the path before continuing.

Starting with 0.2.5, SnapKit, DiskMap and ApiDesk are **View only**. Each appears only when the matching sibling file exists at SnapKit/SnapKit.exe, DiskMap/DiskMap.exe or ApiDesk/ApiDesk.exe. AppShelf reads its version without launching it. File presence does not prove authenticity. These three entries cannot check for updates, install or roll back through AppShelf. Portable entries stay separate from WinGet exports.

## Using AppShelf

1. Extract the portable ZIP. Keep WebView2Loader.dll alongside AppShelf.exe if included. Open AppShelf.exe on Windows with WebView2 installed. Matching and restoring require WinGet. This build is unsigned.
2. In My software, select **Match with WinGet**. In Packages, check the packages you need. The header checkbox affects only eligible, filtered rows. Selection persists across tabs. The Manual tab captures recognized unmatched-package notices, which may include drivers and system components. These are reminders only. Coverage depends on WinGet version, language and source.
3. Optionally choose App preferences and export to a new JSON filename. Save it somewhere you can access after reinstallation. Package IDs, versions and selected display options are plain text. Keep the file private.
4. Import the file on the destination PC. JSON exports limited to the WinGet community source are also accepted. Review the exact IDs and source in Restore preview. Only approve trusted entries. Import alone does not run commands.
5. Installed packages are skipped regardless of version. WinGet installs missing packages sequentially using current versions. Windows may request elevation. AppShelf does not auto-accept agreements or force reboots. Packages requiring interaction may fail. Check exit codes in Activity and retry after resolving the issue. Choose Stop after current to keep the window open and review the result. Rescan to verify installed versions.
6. Preferences require a separate confirmation. Launch the target app once, exit it completely and rescan. Only 6 Everything and 9 ShareX boolean display preferences are supported. Missing keys are skipped. Only the standard UTF-8 Everything.ini and ShareX ApplicationConfig.json locations are supported. A complete .bak copy is saved beside each changed file. Backups may contain personal data. Never share them. To roll back, close the app, keep a copy of its current settings and restore the backup under the original filename.

## Controls and privacy

- Ctrl+F searches, Ctrl+R refreshes the local list or repeats the match on WinGet and preview tabs, Ctrl+O imports, Ctrl+S exports, Ctrl+B toggles the sidebar and Ctrl+1 through 4 switch tabs.
- Select English, Simplified Chinese or the system language in Settings. The selection stays on the device. Appearance follows the system. Activity keeps the last 1,000 entries for the current session.
- Nothing is selected initially. Manual matching uses winget export and can contact the software source. AppShelf reads local settings to extract allowlisted display options and removes the temporary scan file. If cleanup fails, check the current scan’s appshelf-… folder under Windows temporary files. Keep its packages.json private. AppShelf does not upload your manifest. Imported preferences are restricted to known boolean keys. A manifest cannot specify commands or destination paths.
- This build is for Windows only. It does not uninstall software or migrate drivers, accounts or credentials.

## Development

Use stable Rust and the Tauri 2 Windows prerequisites. Frontend tests use Node.js. Run from the repository root.

~~~sh
cargo test --locked --no-default-features
node tests/messages.cjs
node tests/ui.cjs "<Chrome or Chromium executable>"
cargo build --locked --release
cargo test --locked --release --bin AppShelf
~~~

Restore tests use disposable fixtures. UI tests mock WinGet and never install software. On Windows, optionally run cargo test --locked --no-default-features real_inventory -- --ignored to exercise the real scan. Windows GNU builds also require the generated WebView2Loader.dll.

## Updates and recovery

Open **Settings → Version & updates** to check stable releases on demand. The Windows x64 portable updater checks the archive against the SHA-256 digest published by GitHub. The digest is not a code signature. Finish active tasks, close the app, check the destination and type YES to replace the executable. Extract a full release separately when dependencies change.

The previous executable is kept under Versions. Select Restore previous in the version dialog. If startup fails, exit all instances, save the current executable separately and copy the desired version back under its original filename. Rollback covers the main binary only. User files and settings are separate. No rollback exists on a fresh install.

Main branch builds produce test packages. Push a matching vX.Y.Z tag to publish after required checks pass. Windows packages are unsigned.
