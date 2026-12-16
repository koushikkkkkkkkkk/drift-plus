//! Experimental Apple Music vertical slice: independent credentials, browser
//! authorization and catalog access. No DRM playback or YouTube ID conversion.
use std::fs;
#[cfg(unix)]
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const HEADER_LIMIT: usize = 8192;
const BODY_LIMIT: usize = 16384;

#[derive(Serialize, Deserialize)]
struct Credentials { user_token: String }

fn credentials_path() -> Result<PathBuf> {
    Ok(crate::store::config_base().context("No configuration directory")?
        .join("drift-plus").join("apple").join("credentials.json"))
}

fn developer_token() -> Result<String> {
    let token = std::env::var("DRIFT_PLUS_APPLE_DEVELOPER_TOKEN").unwrap_or_default();
    let token = token.trim();
    if token.is_empty() {
        bail!("Apple Music needs a MusicKit developer token. Set DRIFT_PLUS_APPLE_DEVELOPER_TOKEN in your local environment. Drift+ does not use vibez's private token broker. Never paste tokens into chat. See docs/apple-music.md.");
    }
    if token.len() > BODY_LIMIT || token.bytes().any(|b| b.is_ascii_control()) {
        bail!("Invalid developer-token format");
    }
    Ok(token.into())
}

fn random_state() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| anyhow!("OS random generator unavailable"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn script_string(text: &str) -> String {
    // JSON escaping alone does not prevent closing an inline script element.
    serde_json::to_string(text).expect("string serialization cannot fail")
        .replace('<', "\\u003c").replace('>', "\\u003e").replace('&', "\\u0026")
}

#[cfg(unix)]
fn save_credentials(credentials: &Credentials) -> Result<()> {
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
    let path = credentials_path()?;
    let parent = path.parent().context("Invalid credential path")?;
    fs::DirBuilder::new().recursive(true).mode(0o700).create(parent)?;
    if fs::symlink_metadata(parent)?.file_type().is_symlink() {
        bail!("Apple credential directory must not be a symlink");
    }
    fs::set_permissions(parent, fs::Permissions::from_mode(0o700))?;
    let temporary = parent.join(format!(".credentials-{}", random_state()?));
    let result = (|| -> Result<()> {
        let mut file = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&temporary)?;
        file.write_all(serde_json::to_string(credentials)?.as_bytes())?;
        file.sync_all()?;
        fs::rename(&temporary, path)?;
        Ok(())
    })();
    if result.is_err() { let _ = fs::remove_file(temporary); }
    result
}

#[cfg(not(unix))]
fn save_credentials(_: &Credentials) -> Result<()> {
    bail!("Apple credential storage is currently implemented only on Unix; Windows secure storage is pending")
}

fn user_token() -> Result<String> {
    let path = credentials_path()?;
    let metadata = fs::symlink_metadata(&path).context("Not signed in; run drift-plus apple native login")?;
    if !metadata.is_file() || metadata.len() > BODY_LIMIT as u64 {
        bail!("Invalid Apple credential file");
    }
    #[cfg(unix)] {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o077 != 0 {
            bail!("Apple credential file has unsafe permissions; restrict it to mode 600");
        }
    }
    let credentials: Credentials = serde_json::from_slice(&fs::read(path)?)
        .map_err(|_| anyhow!("Invalid Apple credential file; sign in again"))?;
    if credentials.user_token.is_empty() { bail!("Empty Apple user token; sign in again"); }
    Ok(credentials.user_token)
}

struct Request { method: String, path: String, headers: Vec<(String, String)>, body: Vec<u8> }
impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(key, _)| key.eq_ignore_ascii_case(name)).map(|(_, value)| value.as_str())
    }
}

fn read_request(stream: &mut TcpStream) -> Result<Request> {
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut bytes = Vec::new();
    // Bytewise bounded headers avoid accidentally consuming the body twice.
    while !bytes.ends_with(b"\r\n\r\n") {
        if Instant::now() >= deadline { bail!("Request timed out"); }
        if bytes.len() >= HEADER_LIMIT { bail!("Headers too large"); }
        let mut byte = [0]; stream.read_exact(&mut byte)?; bytes.push(byte[0]);
    }
    let text = std::str::from_utf8(&bytes)?;
    let mut lines = text.split("\r\n");
    let mut first = lines.next().unwrap_or_default().split_whitespace();
    let method = first.next().context("Missing method")?.to_string();
    let path = first.next().context("Missing path")?.to_string();
    let mut headers: Vec<(String, String)> = Vec::new();
    for line in lines.filter(|line| !line.is_empty()) {
        let (key, value) = line.split_once(':').context("Invalid header")?;
        if headers.iter().any(|(old, _)| old.eq_ignore_ascii_case(key)) { bail!("Duplicate header"); }
        headers.push((key.into(), value.trim().into()));
    }
    let mut request = Request { method, path, headers, body: Vec::new() };
    if request.header("Transfer-Encoding").is_some() { bail!("Unsupported transfer encoding"); }
    let length: usize = request.header("Content-Length").unwrap_or("0").parse()?;
    if length > BODY_LIMIT { bail!("Body too large"); }
    request.body.resize(length, 0);
    stream.read_exact(&mut request.body)?;
    Ok(request)
}

fn reply(stream: &mut TcpStream, status: &str, content_type: &str, body: &str) -> Result<()> {
    write!(stream, "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nX-Frame-Options: DENY\r\nConnection: close\r\n\r\n{body}", body.len())?;
    Ok(())
}

fn valid_callback(request: &Request, host: &str, origin: &str, state: &str) -> bool {
    request.method == "POST" && request.path == "/callback"
        && request.header("Host") == Some(host)
        && request.header("Origin") == Some(origin)
        && request.header("X-Drift-State") == Some(state)
        && request.header("Content-Type") == Some("application/json")
}

fn login() -> Result<()> {
    let developer = developer_token()?;
    let state = random_state()?;
    // Intentionally loopback-only: this listener carries account credentials,
    // and must NOT be exposed as a remote development preview.
    let listener = TcpListener::bind("127.0.0.1:0")?;
    listener.set_nonblocking(true)?;
    let host = listener.local_addr()?.to_string();
    let origin = format!("http://{host}");
    let login_path = format!("/login/{state}");
    let url = format!("{origin}{login_path}");
    let html = include_str!("apple/login.html")
        .replace("__DEVELOPER_TOKEN__", &script_string(&developer))
        .replace("__STATE__", &script_string(&state));
    println!("Opening Apple Music sign-in. Complete it within five minutes.\nIf the browser does not open, visit this local URL:\n{url}");
    crate::sys::open_url(&url);
    let deadline = Instant::now() + Duration::from_secs(300);
    while Instant::now() < deadline {
        let (mut stream, _) = match listener.accept() {
            Ok(connection) => connection,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(50)); continue;
            }
            Err(e) => return Err(e.into()),
        };
        stream.set_read_timeout(Some(Duration::from_secs(2)))?;
        stream.set_write_timeout(Some(Duration::from_secs(2)))?;
        let request = match read_request(&mut stream) {
            Ok(request) => request,
            Err(_) => { let _ = reply(&mut stream, "400 Bad Request", "text/plain", "Invalid request"); continue; }
        };
        if request.method == "GET" && request.path == login_path && request.header("Host") == Some(host.as_str()) {
            let _ = reply(&mut stream, "200 OK", "text/html; charset=utf-8", &html);
        } else if valid_callback(&request, &host, &origin, &state) {
            let credentials = serde_json::from_slice::<Credentials>(&request.body).ok()
                .filter(|c| !c.user_token.is_empty() && c.user_token.len() <= BODY_LIMIT
                    && !c.user_token.bytes().any(|b| b.is_ascii_control()));
            if let Some(credentials) = credentials {
                // Verify this account token against Apple before storing it.
                if storefront(&developer, &credentials.user_token).is_err() {
                    let _ = reply(&mut stream, "401 Unauthorized", "text/plain", "Apple could not validate this token");
                    continue;
                }
                save_credentials(&credentials)?;
                let _ = reply(&mut stream, "200 OK", "application/json", "{}");
                println!("Apple Music connected. Native Apple playback is not implemented yet.");
                return Ok(());
            }
            let _ = reply(&mut stream, "400 Bad Request", "text/plain", "Invalid token");
        } else { let _ = reply(&mut stream, "403 Forbidden", "text/plain", "Forbidden"); }
    }
    bail!("Apple sign-in timed out; run drift-plus apple native login to retry")
}

fn api(path: &str, developer: &str, user: &str) -> Result<Value> {
    // No redirects: never forward account headers to another host.
    let agent = ureq::Agent::new_with_config(ureq::Agent::config_builder()
        .max_redirects(0).timeout_global(Some(Duration::from_secs(20))).build());
    let response = agent.get(&format!("https://api.music.apple.com/v1/{path}"))
        .header("Authorization", &format!("Bearer {developer}"))
        .header("Music-User-Token", user).call()
        .map_err(|_| anyhow!("Apple Music request failed; check connectivity, subscription and token validity"))?;
    response.into_body().read_json::<Value>().map_err(|_| anyhow!("Invalid Apple Music response"))
}

fn storefront(developer: &str, user: &str) -> Result<String> {
    let value = api("me/storefront", developer, user)?;
    let code = value["data"][0]["id"].as_str().context("Apple returned no storefront")?;
    if code.len() != 2 || !code.bytes().all(|b| b.is_ascii_alphabetic()) { bail!("Invalid Apple storefront"); }
    Ok(code.to_ascii_lowercase())
}

fn encode(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
        (b as char).to_string()
    } else { format!("%{b:02X}") }).collect()
}

/// Default Apple sessions use the installed release's authentication/playback.
/// Independent MusicKit probes remain opt-in and do not share those credentials.
pub fn run(args: &[String]) -> Result<()> {
    match args.first().map(String::as_str) {
        None => crate::vibez::run(false),
        Some("start") if args.len() == 1 => crate::vibez::run(true),
        Some("login") if args.len() == 1 => {
            let status = std::process::Command::new("vibez").args(["auth", "login"])
                .status().context("Cannot run vibez; install its official release first")?;
            if !status.success() { bail!("Vibez sign-in failed; check its terminal message"); }
            Ok(())
        }
        Some("native") => run_native(&args[1..]),
        _ => bail!("Usage: drift-plus apple [start|login|native <action>]. Search/library selection currently happens in vibez; see docs/vibez-helper.md."),
    }
}

fn run_native(args: &[String]) -> Result<()> {
    match args.first().map(String::as_str) {
        Some("login") if args.len() == 1 => login(),
        Some("logout") if args.len() == 1 => {
            match fs::remove_file(credentials_path()?) {
                Ok(()) => {}, Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}, Err(e) => return Err(e.into()),
            }
            println!("Apple Music credentials removed. YouTube state is unchanged."); Ok(())
        }
        Some("status") if args.len() == 1 => {
            let storefront = storefront(&developer_token()?, &user_token()?)?;
            println!("Apple Music authentication verified · storefront {storefront}\nNative playback: not implemented yet"); Ok(())
        }
        Some("search") if args.len() > 1 => {
            let developer = developer_token()?;
            let user = user_token()?;
            let storefront = storefront(&developer, &user)?;
            let path = format!("catalog/{storefront}/search?types=songs&limit=25&term={}", encode(&args[1..].join(" ")));
            let value = api(&path, &developer, &user)?;
            if let Some(tracks) = value["results"]["songs"]["data"].as_array() {
                for track in tracks {
                    let a = &track["attributes"];
                    println!("{} — {} [{}]", a["name"].as_str().unwrap_or("Unknown"),
                        a["artistName"].as_str().unwrap_or("Unknown"), track["id"].as_str().unwrap_or(""));
                }
            }
            Ok(())
        }
        None => {
            println!("Apple Music backend · experimental\n\nAvailable:\n  drift-plus apple native login\n  drift-plus apple native status\n  drift-plus apple native search <query>\n  drift-plus apple native logout\n\nNative Apple playback and the shared player UI are not implemented yet.\nYouTube remains available with drift-plus youtube."); Ok(())
        }
        _ => bail!("Usage: drift-plus apple [login|status|search <query>|logout]"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse_wire_request(bytes: &[u8]) -> Result<Request> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let mut client = TcpStream::connect(listener.local_addr()?)?;
        client.write_all(bytes)?;
        client.shutdown(std::net::Shutdown::Write)?;
        let (mut server, _) = listener.accept()?;
        server.set_read_timeout(Some(Duration::from_secs(1)))?;
        read_request(&mut server)
    }

    #[test]
    fn bounded_http_parser_rejects_ambiguous_and_oversized_requests() {
        let request = parse_wire_request(b"POST /callback HTTP/1.1\r\nHost: 127.0.0.1:1\r\nContent-Length: 2\r\n\r\n{}").unwrap();
        assert_eq!(request.body, b"{}");
        for bytes in [
            b"POST /callback HTTP/1.1\r\nContent-Length: 2\r\ncontent-length: 3\r\n\r\n{}".as_slice(),
            b"POST /callback HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n".as_slice(),
            b"POST /callback HTTP/1.1\r\nContent-Length: 999999\r\n\r\n".as_slice(),
            b"POST /callback HTTP/1.1\r\nContent-Length: 4\r\n\r\n{}".as_slice(),
        ] {
            assert!(parse_wire_request(bytes).is_err());
        }
        let oversized = format!("GET / HTTP/1.1\r\nX-Padding: {}", "x".repeat(HEADER_LIMIT));
        assert!(parse_wire_request(oversized.as_bytes()).is_err());
    }

    #[test]
    fn login_page_escapes_developer_token_and_random_states_differ() {
        let a = random_state().unwrap();
        let b = random_state().unwrap();
        assert_eq!(a.len(), 64);
        assert_ne!(a, b);
        assert!(a.bytes().all(|b| b.is_ascii_hexdigit()));
        let page = include_str!("apple/login.html")
            .replace("__DEVELOPER_TOKEN__", &script_string("</script>"))
            .replace("__STATE__", &script_string(&a));
        assert!(!page.contains("__DEVELOPER_TOKEN__"));
        assert!(page.contains("\\u003c/script\\u003e"));
    }

    #[test]
    fn inline_script_values_cannot_close_script() {
        assert!(!script_string("</script><script>&").contains('<'));
        assert_eq!(serde_json::from_str::<String>(&script_string("a\"b")).unwrap(), "a\"b");
    }
    #[test]
    fn query_encoding_cannot_inject_parameters() {
        assert_eq!(encode("Drake & x=1/é"), "Drake%20%26%20x%3D1%2F%C3%A9");
    }
    #[test]
    fn callback_requires_host_origin_state_and_json() {
        let mut request = Request { method: "POST".into(), path: "/callback".into(), body: Vec::new(),
            headers: vec![("Host".into(), "127.0.0.1:1234".into()),
                ("Origin".into(), "http://127.0.0.1:1234".into()),
                ("X-Drift-State".into(), "nonce".into()),
                ("Content-Type".into(), "application/json".into())] };
        assert!(valid_callback(&request, "127.0.0.1:1234", "http://127.0.0.1:1234", "nonce"));
        assert!(!valid_callback(&request, "127.0.0.1:1234", "http://evil.test", "nonce"));
        assert!(!valid_callback(&request, "127.0.0.1:1234", "http://127.0.0.1:1234", "wrong"));
        request.method = "GET".into();
        assert!(!valid_callback(&request, "127.0.0.1:1234", "http://127.0.0.1:1234", "nonce"));
    }
}
