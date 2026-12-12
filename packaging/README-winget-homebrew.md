# winget and Homebrew

These files let people install Jura Trace with one command. Both point at the signed installers on the public GitHub release; nothing is rebuilt or re-hosted.

| Channel | Command for users | File |
|---|---|---|
| winget (Windows) | `winget install JuraLabs.JuraTrace` | `winget/manifests/j/JuraLabs/JuraTrace/<version>/` (3 files) |
| Homebrew (Mac, Apple silicon) | `brew trust --cask jura-labs/tap/jura-trace`, then `brew install --cask jura-labs/tap/jura-trace` (Homebrew 7 asks for trust before loading a cask from another tap) | `homebrew/Casks/jura-trace.rb` |

## Each release

After the release is published on Jura-Labs/jura-trace:

```
scripts/packaging/bump.sh 1.3.0
```

The script reads each installer's SHA-256 from the release (no download) and writes a new winget folder and an updated cask. Then:

- **winget:** open a pull request to microsoft/winget-pkgs with the new folder, at the same path under `manifests/`. Microsoft's checks install the package in a sandbox before merging. `wingetcreate` can do the same submission.
- **Homebrew:** copy `jura-trace.rb` to `Casks/` in the Jura-Labs/homebrew-tap repository (public, created 9 Dec 2026) and push.

## Notes

- The cask is Apple silicon only (`depends_on arch: :arm64`), because there is no Intel DMG. It needs macOS 13 or later, as `tauri.conf.json` does.
- `auto_updates true`: the app's own updater keeps it current, so Homebrew does not fight it.
- `brew uninstall --zap` leaves `~/Library/Application Support/org.juralabs.trace` alone on purpose: it holds the user's signing keys, watermark register and check history.
- winget lists two installers: the setup .exe, which installs for the current user, and the .msi, which installs for all users.
