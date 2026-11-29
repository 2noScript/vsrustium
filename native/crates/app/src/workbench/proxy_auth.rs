//! The proxy requests of MainThreadWorkspace: `$loadCertificates` (requestService.ts `loadCertificates`, the macOS
//! keychain certificates proxyResolver.ts adds to the host's TLS connections), `$resolveProxy` and
//! `$lookupKerberosAuthorization` (exthost::request), and `$lookupAuthorization` (auth.ts `ProxyAuthService`:
//! credentials for a proxy that answered 407).

use std::collections::HashMap;

use base64::Engine;
use serde_json::{Value, json};

use super::Workbench;
use crate::commands::Outcome;

/// `ProxyAuthService`'s memory between requests, per auth info hash.
#[derive(Default)]
pub struct ProxyAuth {
    /// The configured credentials last answered and whether the proxy rejected them (`configuredCredentialsStates`).
    configured: HashMap<String, (String, bool)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Credentials {
    pub username: String,
    pub password: String,
}

impl Workbench {
    /// `$loadCertificates`: read off the UI thread, answered when `security` is done.
    pub(crate) fn load_certificates(&self, cx: &mut gpui::Context<Self>) -> Outcome {
        let (sender, receiver) = futures::channel::oneshot::channel();
        cx.background_executor()
            .spawn(async move {
                let _ = sender.send(Ok(json!(read_mac_ca_certificates())));
            })
            .detach();
        Outcome::Pending(receiver)
    }

    /// `$resolveProxy(url)`: off the UI thread, as the system settings may name a PAC script to fetch and run.
    pub(crate) fn resolve_proxy(&self, url: &Value, cx: &mut gpui::Context<Self>) -> Outcome {
        let url = url.as_str().unwrap_or_default().to_owned();
        let (sender, receiver) = futures::channel::oneshot::channel();
        cx.background_executor()
            .spawn(async move {
                let _ = sender.send(Ok(json!(exthost::request::resolve_proxy(&url))));
            })
            .detach();
        Outcome::Pending(receiver)
    }

    /// `$lookupKerberosAuthorization(url)`, with requestService.ts `getConfigValue`'s user or default principal.
    pub(crate) fn lookup_kerberos_authorization(&self, url: &Value, cx: &mut gpui::Context<Self>) -> Outcome {
        let url = url.as_str().unwrap_or_default().to_owned();
        let inspected = self.settings.lock().unwrap().configuration.inspect("http.proxyKerberosServicePrincipal", &Default::default());
        let spn = inspected.user_local.value.or(inspected.default_value).and_then(|spn| spn.as_str().map(str::to_owned));
        let (sender, receiver) = futures::channel::oneshot::channel();
        cx.background_executor()
            .spawn(async move {
                let _ = sender.send(Ok(json!(exthost::request::kerberos_authorization(&url, spn.as_deref()))));
            })
            .detach();
        Outcome::Pending(receiver)
    }

    /// `$lookupAuthorization(authInfo)`.
    pub(crate) fn lookup_authorization(&mut self, auth_info: &Value) -> Outcome {
        let proxy = self.setting("http.proxy").as_str().unwrap_or_default().trim().to_owned();
        let credentials = resolve_proxy_credentials(&mut self.proxy_auth, auth_info, self.skip_dialogs, &proxy, &|key| std::env::var(key).ok());
        Outcome::Ready(Ok(credentials.map_or(Value::Null, |credentials| json!({ "username": credentials.username, "password": credentials.password }))))
    }
}

/// `onLogin` and `doResolveProxyCredentials`: extension tests read the credentials from the realm; otherwise the
/// credentials of `http.proxy` or the proxy environment variables until the proxy rejects them.
// shortcut: no proxy login dialog (`vscode:openProxyAuthenticationDialog`), so no session or stored credentials: a
// proxy that needs credentials the settings do not hold fails its requests; port the dialog with its Remember checkbox.
pub fn resolve_proxy_credentials(state: &mut ProxyAuth, auth_info: &Value, extension_tests: bool, proxy_setting: &str, env: &dyn Fn(&str) -> Option<String>) -> Option<Credentials> {
    if auth_info["isProxy"] != true {
        return None;
    }
    if extension_tests {
        let realm = base64::engine::general_purpose::STANDARD.decode(auth_info["realm"].as_str()?).ok()?;
        let realm = String::from_utf8(realm).ok().filter(|realm| realm.starts_with('{'))?;
        let parsed: Value = serde_json::from_str(&realm).ok()?;
        return Some(Credentials { username: parsed["username"].as_str()?.to_owned(), password: parsed["password"].as_str()?.to_owned() });
    }
    // `hash({ scheme, host, port })`: any stable key of the three serves.
    let key = json!([auth_info["scheme"], auth_info["host"], auth_info["port"]]).to_string();
    let configured = configured_proxy_credentials(proxy_setting, env)?;
    let credentials_key = json!([configured.username, configured.password]).to_string();
    match state.configured.get_mut(&key) {
        Some((last, rejected)) if *last == credentials_key => {
            if *rejected {
                return None;
            }
            if auth_info["attempt"].as_u64().unwrap_or(1) == 1 {
                return Some(configured);
            }
            *rejected = true;
            None
        }
        _ => {
            state.configured.insert(key, (credentials_key, false));
            Some(configured)
        }
    }
}

/// `readConfiguredProxyCredentials`: the user info of `http.proxy`, else of the https or http proxy variable.
fn configured_proxy_credentials(proxy_setting: &str, env: &dyn Fn(&str) -> Option<String>) -> Option<Credentials> {
    let proxy = match proxy_setting.is_empty() {
        false => proxy_setting.to_owned(),
        true => ["https_proxy", "HTTPS_PROXY", "http_proxy", "HTTP_PROXY"].iter().find_map(|key| env(key).filter(|value| !value.is_empty())).unwrap_or_default().trim().to_owned(),
    };
    let authority = proxy.split_once("://").map_or(proxy.as_str(), |(_, rest)| rest);
    let authority = authority.split(['/', '?', '#']).next().unwrap_or_default();
    let (userinfo, _) = authority.split_once('@')?;
    Some(match userinfo.split_once(':') {
        Some((username, password)) => Credentials { username: username.into(), password: password.into() },
        None => Credentials { username: userinfo.into(), password: String::new() },
    })
}

/// @vscode/proxy-agent `loadSystemCertificates` without `http.systemCertificatesNode`, the only case the extension
/// host asks the window (proxyResolver.ts `loadAdditionalCertificates`): `readMacCaCertificates`, then
/// `filterExpiredCertificates`.
fn read_mac_ca_certificates() -> Vec<String> {
    let Ok(output) = std::process::Command::new("/usr/bin/security").args(["find-certificate", "-a", "-p"]).output() else { return Vec::new() };
    unexpired_certificates(&String::from_utf8_lossy(&output.stdout), chrono::Utc::now().naive_utc())
}

fn unexpired_certificates(dump: &str, now: chrono::NaiveDateTime) -> Vec<String> {
    split_pem_certificates(dump).into_iter().filter(|pem| is_unexpired(pem, now)).collect()
}

/// `filterExpiredCertificates`: a certificate that does not parse is dropped; one whose `validTo` does not parse as a
/// date is kept.
fn is_unexpired(pem: &str, now: chrono::NaiveDateTime) -> bool {
    let body: String = pem.lines().filter(|line| !line.starts_with("-----")).collect();
    let Ok(der) = base64::engine::general_purpose::STANDARD.decode(body.trim()) else { return false };
    let Some((tag, not_after)) = certificate_not_after(&der) else { return false };
    let text = String::from_utf8_lossy(not_after);
    let text = match tag {
        // UTCTime: years 50 to 99 are 19xx (RFC 5280 4.1.2.5.1).
        0x17 if text.len() >= 2 => format!("{}{text}", if text[..2] >= *"50" { "19" } else { "20" }),
        _ => text.into_owned(),
    };
    chrono::NaiveDateTime::parse_from_str(&text, "%Y%m%d%H%M%SZ").map_or(true, |valid_to| valid_to > now)
}

/// The `notAfter` time of a DER certificate, with its tag: Certificate > TBSCertificate > [version], serialNumber,
/// signature, issuer, validity.
fn certificate_not_after(der: &[u8]) -> Option<(u8, &[u8])> {
    let (_, certificate, _) = der_element(der)?;
    let (_, mut tbs, _) = der_element(certificate)?;
    let (tag, _, rest) = der_element(tbs)?;
    if tag == 0xA0 {
        tbs = rest;
    }
    for _ in 0..3 {
        tbs = der_element(tbs)?.2;
    }
    let (_, validity, _) = der_element(tbs)?;
    let (_, _, after_not_before) = der_element(validity)?;
    let (tag, not_after, _) = der_element(after_not_before)?;
    Some((tag, not_after))
}

/// One DER element: its tag, its content and the bytes after it.
fn der_element(bytes: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (&tag, rest) = bytes.split_first()?;
    let (&first, mut rest) = rest.split_first()?;
    let length = if first < 0x80 {
        first as usize
    } else {
        let count = (first & 0x7F) as usize;
        if count == 0 || count > 4 || rest.len() < count {
            return None;
        }
        let length = rest[..count].iter().fold(0usize, |length, byte| length << 8 | *byte as usize);
        rest = &rest[count..];
        length
    };
    (rest.len() >= length).then(|| (tag, &rest[..length], &rest[length..]))
}

/// `stdout.split(/(?=-----BEGIN CERTIFICATE-----)/g)` without empty parts, duplicates dropped in first-seen order.
pub fn split_pem_certificates(text: &str) -> Vec<String> {
    const BEGIN: &str = "-----BEGIN CERTIFICATE-----";
    let mut certificates: Vec<String> = Vec::new();
    let starts: Vec<usize> = text.match_indices(BEGIN).map(|(index, _)| index).collect();
    let mut bounds = vec![0];
    bounds.extend(starts.iter().copied().filter(|start| *start > 0));
    bounds.push(text.len());
    for pair in bounds.windows(2) {
        let part = &text[pair[0]..pair[1]];
        if !part.is_empty() && !certificates.iter().any(|known| known == part) {
            certificates.push(part.to_owned());
        }
    }
    certificates
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(realm: &str, attempt: u64) -> Value {
        json!({ "isProxy": true, "scheme": "basic", "host": "127.0.0.1", "port": 8080, "realm": realm, "attempt": attempt })
    }

    /// requestService.ts `resolveProxy` behind `MainThreadWorkspace.$resolveProxy`: the host's request answers with
    /// the system's PAC result for the URL.
    #[gpui::test]
    fn the_host_request_resolves_the_proxy(cx: &mut gpui::TestAppContext) {
        let app_root = std::path::Path::new(env!("VSCODE_SRC")).to_path_buf();
        let theme = crate::theme::load_theme(&[exthost::scan::scan_extension(&app_root.join("extensions/theme-defaults"), true).unwrap()], "Dark Modern").unwrap();
        let (sender, _messages) = std::sync::mpsc::channel();
        let (workbench, cx) = cx.add_window_view(|_, cx| Workbench::new(theme, app_root.clone(), None, crate::languages::Languages::new(&[]), crate::default_settings(), crate::host_sync::HostSync::new(sender), cx));
        let url = "https://example.com/";
        let request = exthost::session::ForwardedRequest { req: 1, proxy: "MainThreadWorkspace", method: "$resolveProxy".into(), args: vec![json!(url)] };
        let Outcome::Pending(mut answer) = workbench.update_in(cx, |workbench, window, cx| workbench.handle_host_request(request, window, cx)) else {
            panic!("the proxy resolves off the UI thread")
        };
        cx.run_until_parked();
        assert_eq!(answer.try_recv().unwrap(), Some(Ok(json!(exthost::request::resolve_proxy(url)))));
    }

    #[test]
    fn extension_tests_read_the_credentials_from_the_realm() {
        let realm = base64::engine::general_purpose::STANDARD.encode(r#"{"username":"testuser","password":"testpassword"}"#);
        let credentials = resolve_proxy_credentials(&mut ProxyAuth::default(), &info(&realm, 1), true, "", &|_| None);
        assert_eq!(credentials, Some(Credentials { username: "testuser".into(), password: "testpassword".into() }));
        assert_eq!(resolve_proxy_credentials(&mut ProxyAuth::default(), &info("", 1), true, "", &|_| None), None);
        let not_proxy = json!({ "isProxy": false, "realm": realm });
        assert_eq!(resolve_proxy_credentials(&mut ProxyAuth::default(), &not_proxy, true, "", &|_| None), None);
    }

    #[test]
    fn configured_credentials_answer_until_the_proxy_rejects_them() {
        let mut state = ProxyAuth::default();
        let expected = Some(Credentials { username: "ann".into(), password: "p:w".into() });
        let proxy = "http://ann:p:w@proxy:3128";
        assert_eq!(resolve_proxy_credentials(&mut state, &info("", 1), false, proxy, &|_| None), expected);
        assert_eq!(resolve_proxy_credentials(&mut state, &info("", 1), false, proxy, &|_| None), expected);
        assert_eq!(resolve_proxy_credentials(&mut state, &info("", 2), false, proxy, &|_| None), None, "rejected: no dialog to ask");
        assert_eq!(resolve_proxy_credentials(&mut state, &info("", 1), false, proxy, &|_| None), None);
        let changed = "http://ann:new@proxy:3128";
        assert_eq!(resolve_proxy_credentials(&mut state, &info("", 2), false, changed, &|_| None).map(|credentials| credentials.password), Some("new".into()));
        let env = |key: &str| (key == "HTTP_PROXY").then(|| "http://bob@proxy:3128".to_owned());
        assert_eq!(configured_proxy_credentials("", &env), Some(Credentials { username: "bob".into(), password: String::new() }));
        assert_eq!(configured_proxy_credentials("http://proxy:3128", &env), None);
    }

    #[test]
    fn the_keychain_dump_splits_into_unique_certificates() {
        let a = "-----BEGIN CERTIFICATE-----\nAAA\n-----END CERTIFICATE-----\n";
        let b = "-----BEGIN CERTIFICATE-----\nBBB\n-----END CERTIFICATE-----\n";
        assert_eq!(split_pem_certificates(&format!("{a}{b}{a}")), [a, b]);
        assert!(split_pem_certificates("").is_empty());
    }

    /// A self-signed certificate valid from 2020-01-01 to 2021-01-01.
    const EXPIRED_2021: &str = "-----BEGIN CERTIFICATE-----
MIIBbDCCARKgAwIBAgIUcivtsfK+ZFst+LUbPMc3fAmF+bwwCgYIKoZIzj0EAwIw
HDEaMBgGA1UEAwwRRXhwaXJlZCBUZXN0IFJvb3QwHhcNMjAwMTAxMDAwMDAwWhcN
MjEwMTAxMDAwMDAwWjAcMRowGAYDVQQDDBFFeHBpcmVkIFRlc3QgUm9vdDBZMBMG
ByqGSM49AgEGCCqGSM49AwEHA0IABAPPngxW8ukvVWAh2udx6E2IsabdIzc3qb9m
UhJNyR8yzKUNFva8y7NilKtedkjG3PAMxszfQJCw8lWwr+3bRdSjMjAwMB0GA1Ud
DgQWBBTRnToPdHw+TZMim3ObaMJxJoQ4DzAPBgNVHRMBAf8EBTADAQH/MAoGCCqG
SM49BAMCA0gAMEUCIQChCi8NOMOiM1hEv97D8vnjtc9K/jplWN8XuCJRG6yeMQIg
XacgzMwmcNxJhVsTlz3QCWMOuqFE8HWdmF2uwKaxnW4=
-----END CERTIFICATE-----
";

    #[test]
    fn expired_and_unparsable_certificates_are_dropped() {
        let at = |date: &str| chrono::NaiveDateTime::parse_from_str(date, "%Y-%m-%d %H:%M:%S").unwrap();
        let broken = "-----BEGIN CERTIFICATE-----\nAAA\n-----END CERTIFICATE-----\n";
        let dump = format!("{EXPIRED_2021}{broken}");
        assert_eq!(unexpired_certificates(&dump, at("2020-12-31 23:59:59")), [EXPIRED_2021]);
        assert!(unexpired_certificates(&dump, at("2021-01-01 00:00:00")).is_empty());
    }
}
