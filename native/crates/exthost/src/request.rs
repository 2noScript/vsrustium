//! platform/request (request.ts, requestService.ts): HTTP requests of the workbench, here through NSURLSession,
//! which takes the system proxy settings as Electron's `net` module does, until `set_session_proxy` replaces them.

use std::sync::{Mutex, mpsc};
use std::time::Duration;

use anyhow::{Context, bail};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2_foundation::{
    NSArray, NSData, NSDictionary, NSError, NSHTTPURLResponse, NSMutableURLRequest, NSNumber, NSObject, NSString, NSURL, NSURLResponse, NSURLSession, NSURLSessionConfiguration,
};

/// Electron's `session.setProxy({ proxyRules, proxyBypassRules })`; never set means the system settings.
static SESSION_PROXY: Mutex<Option<SessionProxy>> = Mutex::new(None);
/// NativeRequestService `http.proxyAuthorization`, sent as the `Proxy-Authorization` header.
static PROXY_AUTHORIZATION: Mutex<Option<String>> = Mutex::new(None);

#[derive(Clone, Debug, PartialEq)]
pub struct SessionProxy {
    pub rules: String,
    pub bypass_rules: String,
}

/// windowImpl.ts `onConfigurationUpdated`: `http.proxy` of the user settings, else the proxy variables, without
/// user info or a trailing `/`; `http.noProxy`, else `no_proxy`, plus `<local>`. None leaves the session as it is:
/// a proxy still holding `@` or the same rules as `current`.
pub fn session_proxy(user_proxy: &str, no_proxy: &[String], env: &dyn Fn(&str) -> Option<String>, current: Option<&SessionProxy>) -> Option<SessionProxy> {
    let from_env = |keys: &[&str]| keys.iter().find_map(|key| env(key).filter(|value| !value.is_empty())).unwrap_or_default().trim().to_owned();
    let mut proxy = match user_proxy.trim() {
        "" => from_env(&["https_proxy", "HTTPS_PROXY", "http_proxy", "HTTP_PROXY"]),
        proxy => proxy.to_owned(),
    };
    if let Some((scheme, rest)) = proxy.split_once("://") {
        let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        if let Some(at) = rest[..authority_end].rfind('@') {
            proxy = format!("{scheme}://{}", &rest[at + 1..]);
        }
    }
    if let Some(stripped) = proxy.strip_suffix('/') {
        proxy = stripped.to_owned();
    }
    let no_proxy = match no_proxy.iter().map(|item| item.trim()).collect::<Vec<_>>().join(",") {
        joined if joined.is_empty() => from_env(&["no_proxy", "NO_PROXY"]),
        joined => joined,
    };
    let bypass_rules = if no_proxy.is_empty() { "<local>".to_owned() } else { format!("{no_proxy},<local>") };
    let unchanged = match current {
        Some(current) => current.rules == proxy && current.bypass_rules == bypass_rules,
        None => proxy.is_empty() && no_proxy.is_empty(),
    };
    if proxy.contains('@') || unchanged {
        return None;
    }
    Some(SessionProxy { rules: proxy, bypass_rules })
}

pub fn current_session_proxy() -> Option<SessionProxy> {
    SESSION_PROXY.lock().unwrap().clone()
}

pub fn set_session_proxy(proxy: SessionProxy) {
    *SESSION_PROXY.lock().unwrap() = Some(proxy);
}

pub fn set_proxy_authorization(authorization: Option<String>) {
    *PROXY_AUTHORIZATION.lock().unwrap() = authorization;
}

/// The CFNetwork proxy dictionary of Chromium's `proxyRules` (`[scheme://]host[:port]`, one proxy for every
/// request; empty means direct) and `proxyBypassRules` (hosts, `<local>` for names without a dot).
fn proxy_dictionary(proxy: &SessionProxy) -> Retained<NSDictionary> {
    let number = |value: i64| NSNumber::numberWithLongLong(value).into_super().into_super();
    let string = |value: &str| NSString::from_str(value).into_super();
    let mut keys = Vec::new();
    let mut values = Vec::new();
    let (scheme, address) = proxy.rules.split_once("://").unwrap_or(("http", &proxy.rules));
    let (host, port) = match address.rsplit_once(':') {
        Some((host, port)) if port.parse::<u16>().is_ok() => (host, port.parse::<i64>().unwrap()),
        _ => (address, match scheme { "https" => 443, "socks" | "socks4" | "socks5" => 1080, _ => 80 }),
    };
    let enabled = !host.is_empty();
    match scheme {
        "socks" | "socks4" | "socks5" => {
            keys.extend(["SOCKSEnable", "SOCKSProxy", "SOCKSPort"]);
            values.extend([number(enabled as i64), string(host), number(port)]);
        }
        _ => {
            keys.extend(["HTTPEnable", "HTTPProxy", "HTTPPort", "HTTPSEnable", "HTTPSProxy", "HTTPSPort"]);
            values.extend([number(enabled as i64), string(host), number(port), number(enabled as i64), string(host), number(port)]);
        }
    }
    let bypass: Vec<&str> = proxy.bypass_rules.split(',').map(str::trim).filter(|rule| !rule.is_empty()).collect();
    let exceptions: Vec<Retained<NSString>> = bypass.iter().filter(|rule| **rule != "<local>").map(|rule| NSString::from_str(rule)).collect();
    keys.extend(["ExceptionsList", "ExcludeSimpleHostnames"]);
    values.extend([NSArray::from_retained_slice(&exceptions).into_super(), number(bypass.contains(&"<local>") as i64)]);
    let keys: Vec<Retained<NSString>> = keys.into_iter().map(NSString::from_str).collect();
    let keys: Vec<&NSString> = keys.iter().map(|key| &**key).collect();
    let dictionary = NSDictionary::<NSString, NSObject>::from_retained_objects(&keys, &values);
    // SAFETY: only the key and value types are erased, as connectionProxyDictionary takes them.
    unsafe { Retained::cast_unchecked(dictionary) }
}

pub struct Request<'a> {
    pub url: &'a str,
    pub method: &'a str,
    pub headers: &'a [(&'a str, &'a str)],
    pub body: Option<&'a [u8]>,
    pub timeout: Duration,
}

impl<'a> Request<'a> {
    pub fn get(url: &'a str) -> Self {
        Request { url, method: "GET", headers: &[], body: None, timeout: Duration::from_secs(60) }
    }
}

#[derive(Debug)]
pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

impl Response {
    /// `isSuccess`: 2xx, or 1223 (IE's 204).
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status) || self.status == 1223
    }

    /// `hasNoContent`.
    pub fn has_no_content(&self) -> bool {
        self.status == 204
    }

    /// `asJson`: null for 204, an error for other statuses than success.
    pub fn as_json(&self) -> anyhow::Result<serde_json::Value> {
        if !self.is_success() {
            bail!("Server returned {}", self.status);
        }
        if self.has_no_content() {
            return Ok(serde_json::Value::Null);
        }
        serde_json::from_slice(&self.body).map_err(|error| anyhow::anyhow!("{error}:\n{}", String::from_utf8_lossy(&self.body)))
    }

    /// `asTextOrError`.
    pub fn as_text(&self) -> anyhow::Result<Option<String>> {
        if !self.is_success() {
            bail!("Server returned {}", self.status);
        }
        if self.has_no_content() {
            return Ok(None);
        }
        Ok(Some(String::from_utf8_lossy(&self.body).into_owned()))
    }
}

/// Sends the request and blocks the calling thread until the whole body arrived. NSURLSession decodes gzip.
pub fn request(options: &Request) -> anyhow::Result<Response> {
    let proxy = current_session_proxy();
    let authorization = PROXY_AUTHORIZATION.lock().unwrap().clone();
    send(options, proxy.as_ref(), authorization.as_deref())
}

fn send(options: &Request, proxy: Option<&SessionProxy>, proxy_authorization: Option<&str>) -> anyhow::Result<Response> {
    let url = NSURL::URLWithString(&NSString::from_str(options.url)).with_context(|| format!("invalid URL {}", options.url))?;
    let request = NSMutableURLRequest::requestWithURL(&url);
    request.setHTTPMethod(&NSString::from_str(options.method));
    request.setTimeoutInterval(options.timeout.as_secs_f64());
    for (name, value) in options.headers {
        request.setValue_forHTTPHeaderField(Some(&NSString::from_str(value)), &NSString::from_str(name));
    }
    if let Some(authorization) = proxy_authorization {
        request.setValue_forHTTPHeaderField(Some(&NSString::from_str(authorization)), &NSString::from_str("Proxy-Authorization"));
    }
    if let Some(body) = options.body {
        request.setHTTPBody(Some(&NSData::with_bytes(body)));
    }
    let (sender, receiver) = mpsc::sync_channel(1);
    let completion = RcBlock::new(move |data: *mut NSData, response: *mut NSURLResponse, error: *mut NSError| {
        // SAFETY: NSURLSession passes valid objects or null.
        let result = unsafe {
            match (response.as_ref(), error.as_ref()) {
                (_, Some(error)) => Err(error.localizedDescription().to_string()),
                (Some(response), None) => {
                    let status = response.downcast_ref::<NSHTTPURLResponse>().map_or(200, |response| response.statusCode() as u16);
                    Ok(Response { status, body: data.as_ref().map(|data| data.to_vec()).unwrap_or_default() })
                }
                (None, None) => Err("no response".to_owned()),
            }
        };
        let _ = sender.send(result);
    });
    let session = match proxy {
        Some(proxy) => {
            let configuration = NSURLSessionConfiguration::defaultSessionConfiguration();
            // SAFETY: the dictionary holds the CFNetwork proxy keys with string, number and string array values.
            unsafe { configuration.setConnectionProxyDictionary(Some(&proxy_dictionary(proxy))) };
            NSURLSession::sessionWithConfiguration(&configuration)
        }
        None => NSURLSession::sharedSession(),
    };
    // SAFETY: the completion block only moves owned data into a channel, so it may run on the session's queue.
    let task = unsafe { session.dataTaskWithRequest_completionHandler(&request, &completion) };
    task.resume();
    if proxy.is_some() {
        session.finishTasksAndInvalidate();
    }
    let result = receiver.recv().context("the request was dropped")?;
    result.map_err(|error| anyhow::anyhow!(error))
}

/// `IDownloadService.download`: the body of a successful GET written to `target`.
pub fn download(url: &str, target: &std::path::Path) -> anyhow::Result<()> {
    let response = request(&Request::get(url))?;
    if response.status != 200 {
        bail!("Expected 200, got back {} instead.\n\n{}", response.status, String::from_utf8_lossy(&response.body));
    }
    Ok(std::fs::write(target, response.body)?)
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    use super::*;

    /// One local HTTP exchange: answers `reply` and hands back the raw request.
    fn serve_once(reply: &'static str) -> (String, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/path", listener.local_addr().unwrap());
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut received = Vec::new();
            let mut buffer = [0; 4096];
            loop {
                let read = stream.read(&mut buffer).unwrap();
                received.extend_from_slice(&buffer[..read]);
                let text = String::from_utf8_lossy(&received);
                if let Some(end) = text.find("\r\n\r\n") {
                    let length = text.lines().find_map(|line| line.to_ascii_lowercase().strip_prefix("content-length: ").map(|value| value.trim().parse::<usize>().unwrap())).unwrap_or(0);
                    if received.len() >= end + 4 + length {
                        break;
                    }
                }
            }
            stream.write_all(reply.as_bytes()).unwrap();
            String::from_utf8_lossy(&received).into_owned()
        });
        (url, handle)
    }

    #[test]
    fn posts_with_headers_and_reads_json() {
        let (url, server) = serve_once("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 11\r\n\r\n{\"a\": true}");
        let response = request(&Request { url: &url, method: "POST", headers: &[("X-Market-Client-Id", "VSCode 1.147.0")], body: Some(b"{}"), timeout: Duration::from_secs(10) }).unwrap();
        assert_eq!(response.as_json().unwrap(), serde_json::json!({ "a": true }));
        let received = server.join().unwrap();
        assert!(received.starts_with("POST /path"));
        assert!(received.contains("X-Market-Client-Id: VSCode 1.147.0"));
        assert!(received.ends_with("{}"));
    }

    #[test]
    fn session_proxy_carries_requests_and_the_proxy_authorization() {
        let (url, proxy) = serve_once("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
        let rules = url.trim_end_matches("/path").to_owned();
        let proxy_settings = SessionProxy { rules, bypass_rules: "<local>".into() };
        let response = send(&Request::get("http://example.invalid/path"), Some(&proxy_settings), Some("Basic dTpw")).unwrap();
        assert_eq!(response.as_text().unwrap().as_deref(), Some("ok"));
        let received = proxy.join().unwrap();
        assert!(received.starts_with("GET http://example.invalid/path"), "{received}");
        assert!(received.contains("Proxy-Authorization: Basic dTpw"), "{received}");
    }

    #[test]
    fn session_proxy_reads_the_setting_then_the_environment() {
        let env = |key: &str| match key {
            "HTTPS_PROXY" => Some("http://env:3128".to_owned()),
            "no_proxy" => Some("internal.example".to_owned()),
            _ => None,
        };
        let none = |_: &str| None;
        let proxy = |rules: &str, bypass: &str| Some(SessionProxy { rules: rules.into(), bypass_rules: bypass.into() });
        assert_eq!(session_proxy(" http://user:secret@proxy:8080/ ", &["a.example ".into(), "b".into()], &none, None), proxy("http://proxy:8080", "a.example,b,<local>"));
        assert_eq!(session_proxy("", &[], &env, None), proxy("http://env:3128", "internal.example,<local>"));
        assert_eq!(session_proxy("", &[], &none, None), None);
        assert_eq!(session_proxy("user@proxy:8080", &[], &none, None), None);
        let current = SessionProxy { rules: "http://proxy:8080".into(), bypass_rules: "<local>".into() };
        assert_eq!(session_proxy("http://proxy:8080", &[], &none, Some(&current)), None);
        assert_eq!(session_proxy("", &[], &none, Some(&current)), proxy("", "<local>"));
    }

    /// Electron's `net.request` ignores requestService.ts's `rejectUnauthorized` (`http.proxyStrictSSL`), so a
    /// certificate the system does not trust fails the request whatever the setting.
    #[test]
    fn a_self_signed_server_certificate_fails_the_request() {
        let dir = std::env::temp_dir().join(format!("vsrustium-request-tls-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let openssl = |args: &[&str]| {
            let mut command = std::process::Command::new("/usr/bin/openssl");
            command.args(args).current_dir(&dir).stderr(std::process::Stdio::null()).stdout(std::process::Stdio::null());
            command
        };
        assert!(openssl(&["req", "-x509", "-newkey", "rsa:2048", "-nodes", "-subj", "/CN=127.0.0.1", "-keyout", "key.pem", "-out", "cert.pem", "-days", "1"]).status().unwrap().success());
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let mut server = openssl(&["s_server", "-accept", &port.to_string(), "-cert", "cert.pem", "-key", "key.pem", "-www"]).spawn().unwrap();
        while std::net::TcpStream::connect(("127.0.0.1", port)).is_err() {
            std::thread::sleep(Duration::from_millis(50));
        }
        let result = request(&Request::get(&format!("https://127.0.0.1:{port}/")));
        server.kill().unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(result.is_err(), "{:?}", result.map(|response| response.status));
    }

    #[test]
    fn error_status_is_not_json() {
        let (url, server) = serve_once("HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
        let response = request(&Request::get(&url)).unwrap();
        assert_eq!(response.status, 404);
        assert_eq!(response.as_json().unwrap_err().to_string(), "Server returned 404");
        server.join().unwrap();
    }

    #[test]
    fn no_content_is_null() {
        let (url, server) = serve_once("HTTP/1.1 204 No Content\r\n\r\n");
        let response = request(&Request::get(&url)).unwrap();
        assert_eq!(response.as_json().unwrap(), serde_json::Value::Null);
        assert_eq!(response.as_text().unwrap(), None);
        server.join().unwrap();
    }
}
