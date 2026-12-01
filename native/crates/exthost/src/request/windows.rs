//! request.rs on Windows: `send` is linux.rs's curl, the curl.exe Windows 10 1803 and later ship in System32.

use super::SessionProxy;

// shortcut: no system proxy, curl reads only the proxy variables; read WinHTTP's IE proxy settings (port/ledger.md M24 row exthost/src/request.rs:9).
pub(super) fn resolve_proxy_with(_url: &str, _proxy: Option<&SessionProxy>) -> Option<String> {
    Some("DIRECT".to_owned())
}

// shortcut: no SSPI binding, so proxies that need Kerberos fail; call InitializeSecurityContextW as macos.rs calls GSS.
pub(super) fn lookup_kerberos_authorization(_spn: &str) -> anyhow::Result<String> {
    anyhow::bail!("Kerberos is not available on Windows")
}
