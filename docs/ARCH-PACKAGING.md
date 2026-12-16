# Arch Linux Packaging

## Package contents

The repository includes an initial PKGBUILD at `packaging/arch/PKGBUILD` and a user service unit at `packaging/systemd/mcpnexus.service`.

The package installs:

- `/usr/bin/mhd-mcp`
- `/usr/bin/mcpnexus-dashboard`
- `/usr/share/applications/mcpnexus.desktop` and the hicolor application icon
- `/usr/lib/systemd/user/mcpnexus.service`
- Firefox Native Messaging manifest under `/usr/lib/mozilla/native-messaging-hosts/`
- Firefox extension source under `/usr/share/mcpnexus/firefox-extension/`
- License and user documentation under `/usr/share/doc/mcpnexus`

## Reproducible source pinning

The PKGBUILD pins its source to an immutable 40-character Git commit through `_commit`; it does not depend on a tag existing. The Arch CI job replaces that value with the exact `GITHUB_SHA` being tested, then verifies that the generated package installs and removes cleanly. The current package revision is `0.1.0-3`. The PKGBUILD disables makepkg's separate debug package because the Rust release profile already strips debug symbols; producing a second debug archive would be empty and misleading. A deliberate versioned release is still required before broad distribution.

Build with a clean Arch build environment:

```sh
makepkg --cleanbuild --syncdeps --check
```

The PKGBUILD disables the optional makepkg debug split (`options=(!debug)`) because the Rust release profile strips symbols; only the runnable package is produced. The package's `check()` function runs the locked workspace test suite. The `build()` function compiles the workspace release binaries. The GitHub Actions Arch job checks formatting, full-workspace tests, Clippy, both release binaries and a real `makepkg` run using the exact workflow commit as its source. It then installs the package with pacman, checks the installed file set and CLI version, removes the package, and verifies that key installed files are gone. It uploads the package, binaries, PKGBUILD and SHA256 checksums only after all steps pass.

## Run as a user service

After installing the package:

```sh
systemctl --user daemon-reload
systemctl --user enable --now mcpnexus.service
mhd-mcp status
mhd-mcp logs --follow
```

The service runs as the logged-in user. It does not require root and inherits that user's environment. Desktop integrations require a graphical user session and its relevant environment variables (including `SWAYSOCK` for Sway IPC). The Tauri dashboard requires WebKitGTK/GTK and the system tray host. Firefox tools require Firefox, the installed Native Messaging manifest and the extension loaded into the user's profile. AT-SPI tools require an active accessibility bus, normally provided by `at-spi2-core`, and applications that expose the relevant interfaces.

To stop and disable it:

```sh
systemctl --user disable --now mcpnexus.service
```

Do not enable both the systemd user service and an independently started daemon at the same time.

## Release status

This is packaging infrastructure, not a declaration that the package is release-ready. The tag, clean Arch package build, target desktop integration, and end-to-end remote MCP workflow must all be verified before production use.
