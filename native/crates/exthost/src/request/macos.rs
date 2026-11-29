//! request.rs `send` over NSURLSession, which takes the system proxy settings as Electron's `net` module does,
//! until `set_session_proxy` replaces them.

use std::sync::mpsc;

use anyhow::Context;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2_foundation::{
    NSArray, NSData, NSDictionary, NSError, NSHTTPURLResponse, NSMutableURLRequest, NSNumber, NSObject, NSString, NSURL, NSURLResponse, NSURLSession, NSURLSessionConfiguration,
};

use super::{Request, Response, SessionProxy};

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

pub(super) fn send(options: &Request, proxy: Option<&SessionProxy>, proxy_authorization: Option<&str>) -> anyhow::Result<Response> {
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
