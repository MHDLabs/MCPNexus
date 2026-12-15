# Firefox Integration

## Components

- Firefox WebExtension sources: `firefox-extension/`
- Native Messaging host manifest: `packaging/firefox/dev.mhdlabs.mcpnexus.json`
- Packaged Native Messaging launcher: `/usr/bin/mcpnexus-firefox-host` (executes `mhd-mcp native-host`)
- Local bridge socket: private user runtime path `firefox.sock`
- Daemon engine: `crates/mcpnexus-core/src/firefox.rs`

The extension connects to the native host. The host forwards length-prefixed Firefox Native Messaging frames over the private local Unix socket to the daemon. The daemon correlates request IDs and dispatches browser commands through the shared MCP Tool Registry. No browser control port is exposed to the network.

## Install on Arch Linux

Install the MCPNexus package and Firefox. The package installs the Native Messaging launcher at `/usr/bin/mcpnexus-firefox-host` and places the Native Messaging manifest at:

```text
/usr/lib/mozilla/native-messaging-hosts/dev.mhdlabs.mcpnexus.json
```

The extension source is installed at:

```text
/usr/share/mcpnexus/firefox-extension/
```

Start the local daemon:

```sh
mhd-mcp start
```

For development/testing, open `about:debugging#/runtime/this-firefox`, choose **Load Temporary Add-on**, and select `manifest.json` from the extension directory. Firefox temporary add-ons are removed when the browser restarts.

For persistent end-user installation, the extension must be signed by Mozilla or installed through an administrator-controlled Firefox enterprise policy. This repository does not ship a Mozilla-signed XPI.

## Verify the bridge

After loading the extension, the background script opens the Native Messaging connection and sends its ready event. Check:

```sh
mhd-mcp tools info firefox_status
mhd-mcp tools list
```

The status result reports native-host connectivity, extension readiness, connection timestamp, pending requests and the last bridge error. Browser action tools become available only after the extension is ready; they become unavailable again when the host disconnects.

## Implemented tools

- `firefox_status`
- `firefox_tabs_list`
- `firefox_tab_activate`
- `firefox_tab_navigate`
- `firefox_tab_close`
- `firefox_page_read`
- `firefox_element_click`
- `firefox_form_fill`

Navigation is restricted to HTTP and HTTPS. Page text is capped at 50,000 characters. Form filling supports input, textarea and select elements; disabled and read-only controls are rejected.

## Trust and privacy

These tools can inspect page text, read tab URLs/titles, activate or close tabs, navigate, click elements and fill forms in the connected Firefox profile. A remote MCP client with the relay credential can therefore interact with pages as the current user. Only connect trusted clients and do not use this integration with sensitive browser sessions until per-tool authorization and approval policies are available.

Content scripts run on pages allowed by the extension's `<all_urls>` match pattern. Browser-internal pages and pages that block content scripts may not support page-read or DOM actions. Incognito access is not enabled by default.
