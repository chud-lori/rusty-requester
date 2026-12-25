use crate::model::{Auth, BodyExt, HttpMethod, KvRow, Request};
use crate::net::ensure_url_scheme;
use crate::privacy;
use uuid::Uuid;

pub fn to_curl(req: &Request) -> String {
    to_curl_inner(req, false)
}

pub fn to_curl_redacted(req: &Request) -> String {
    to_curl_inner(req, true)
}

pub fn bearer_token_from_authorization_header(value: &str) -> Option<String> {
    let mut parts = value.trim().splitn(2, char::is_whitespace);
    let scheme = parts.next()?.trim();
    if !scheme.eq_ignore_ascii_case("bearer") {
        return None;
    }
    let token = parts.next()?.trim();
    if token.is_empty() {
        None
    } else {
        Some(token.to_string())
    }
}

fn parse_cookie_header(value: &str) -> Vec<KvRow> {
    value
        .split(';')
        .filter_map(|part| {
            let part = part.trim();
            if part.is_empty() {
                return None;
            }
            let (key, value) = part.split_once('=')?;
            Some(KvRow::new(key.trim(), value.trim()))
        })
        .collect()
}

fn to_curl_inner(req: &Request, redact: bool) -> String {
    let mut parts: Vec<String> = Vec::new();
    parts.push("curl".to_string());
    parts.push(format!("-X {}", req.method));

    let full_url = build_full_url(&ensure_url_scheme(&req.url), &req.query_params);
    let full_url = if redact {
        privacy::redact_url_sensitive_query_values(&full_url)
    } else {
        full_url
    };
    parts.push(format!("'{}'", esc(&full_url)));

    for h in &req.headers {
        if !h.enabled || h.key.trim().is_empty() {
            continue;
        }
        let value = if redact {
            privacy::redact_header_value(&h.key, &h.value)
        } else {
            h.value.clone()
        };
        parts.push(format!("-H '{}: {}'", esc(&h.key), esc(&value)));
    }

    match &req.auth {
        Auth::Bearer { token } if !token.is_empty() => {
            let token = if redact {
                privacy::REDACTED_VALUE
            } else {
                token
            };
            parts.push(format!("-H 'Authorization: Bearer {}'", esc(token)));
        }
        Auth::OAuth2(s) if !s.access_token.is_empty() => {
            let token = if redact {
                privacy::REDACTED_VALUE
            } else {
                &s.access_token
            };
            parts.push(format!("-H 'Authorization: Bearer {}'", esc(token)));
        }
        Auth::Basic { username, password } if !username.is_empty() => {
            let password = if redact {
                privacy::REDACTED_VALUE
            } else {
                password
            };
            parts.push(format!("-u '{}:{}'", esc(username), esc(password)));
        }
        _ => {}
    }

    let cookie_str = req
        .cookies
        .iter()
        .filter(|c| c.enabled && !c.key.is_empty())
        .map(|c| {
            let value = if redact {
                privacy::REDACTED_VALUE
            } else {
                &c.value
            };
            format!("{}={}", c.key, value)
        })
        .collect::<Vec<_>>()
        .join("; ");
    if !cookie_str.is_empty() {
        parts.push(format!("-b '{}'", esc(&cookie_str)));
    }

    match snippet_body(req, redact) {
        SnippetBody::None => {}
        SnippetBody::Text { content_type, text } => {
            if let Some(ct) = content_type {
                parts.push(format!("-H 'Content-Type: {}'", ct));
            }
            parts.push(format!("--data-raw '{}'", esc(&text)));
        }
        SnippetBody::Multipart(fields) => {
            for (k, v) in fields {
                parts.push(format!("--form-string '{}={}'", esc(&k), esc(&v)));
            }
        }
    }

    parts.join(" \\\n  ")
}

/// The body a request sends, in the shape the send path builds it (`net.rs`).
pub enum SnippetBody {
    None,
    /// `content_type` is set when the body mode implies one and no header sets it.
    Text {
        content_type: Option<&'static str>,
        text: String,
    },
    Multipart(Vec<(String, String)>),
}

pub fn snippet_body(req: &Request, redact: bool) -> SnippetBody {
    let fields = |rows: &[KvRow]| -> Vec<(String, String)> {
        rows.iter()
            .filter(|f| f.enabled && !f.key.is_empty())
            .map(|f| (f.key.clone(), f.value.clone()))
            .collect()
    };
    let redact_text = |text: String| {
        if redact {
            privacy::redact_body_text(&text)
        } else {
            text
        }
    };
    let typed = |ct: &'static str, text: String| {
        let has_ct = req
            .headers
            .iter()
            .any(|h| h.enabled && h.key.trim().eq_ignore_ascii_case("content-type"));
        SnippetBody::Text {
            content_type: (!has_ct).then_some(ct),
            text: redact_text(text),
        }
    };
    match &req.body_ext {
        None if req.body.is_empty() => SnippetBody::None,
        None => SnippetBody::Text {
            content_type: None,
            text: redact_text(req.body.clone()),
        },
        Some(BodyExt::FormUrlEncoded { fields: rows }) => {
            let pairs = fields(rows);
            if pairs.is_empty() {
                return SnippetBody::None;
            }
            let text = pairs
                .iter()
                .map(|(k, v)| format!("{}={}", url_encode(k), url_encode(v)))
                .collect::<Vec<_>>()
                .join("&");
            typed("application/x-www-form-urlencoded", text)
        }
        Some(BodyExt::MultipartForm { fields: rows, .. }) => {
            let pairs: Vec<(String, String)> = fields(rows)
                .into_iter()
                .map(|(k, v)| {
                    let v = if redact {
                        privacy::redact_sensitive_value(&k, &v)
                    } else {
                        v
                    };
                    (k, v)
                })
                .collect();
            if pairs.is_empty() {
                SnippetBody::None
            } else {
                SnippetBody::Multipart(pairs)
            }
        }
        Some(BodyExt::GraphQL { variables }) => {
            let variables: serde_json::Value =
                serde_json::from_str(variables).unwrap_or(serde_json::json!({}));
            let body = serde_json::json!({ "query": req.body, "variables": variables });
            typed("application/json", body.to_string())
        }
    }
}

pub fn build_full_url(base: &str, params: &[KvRow]) -> String {
    let enabled: Vec<&KvRow> = params
        .iter()
        .filter(|p| p.enabled && !p.key.is_empty())
        .collect();
    if enabled.is_empty() {
        return base.to_string();
    }
    let query = enabled
        .iter()
        .map(|p| format!("{}={}", url_encode(&p.key), url_encode(&p.value)))
        .collect::<Vec<_>>()
        .join("&");
    let sep = if base.contains('?') { '&' } else { '?' };
    format!("{}{}{}", base, sep, query)
}

fn esc(s: &str) -> String {
    s.replace('\'', "'\\''")
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

pub fn parse_curl(input: &str) -> Result<Request, String> {
    let tokens = tokenize(input).map_err(|e| format!("Tokenize error: {}", e))?;
    if tokens.is_empty() {
        return Err("Empty input".to_string());
    }

    let mut method: Option<HttpMethod> = None;
    let mut url: Option<String> = None;
    let mut headers: Vec<KvRow> = Vec::new();
    let mut cookies: Vec<KvRow> = Vec::new();
    let mut body = String::new();
    let mut auth = Auth::None;
    let mut data_given = false;
    let mut form_fields: Vec<KvRow> = Vec::new();
    let mut form_files: Vec<KvRow> = Vec::new();
    let mut positional: Vec<String> = Vec::new();

    let start = if tokens[0].eq_ignore_ascii_case("curl") {
        1
    } else {
        0
    };
    let mut i = start;
    while i < tokens.len() {
        let tok = &tokens[i];
        match tok.as_str() {
            "-X" | "--request" => {
                i += 1;
                if i < tokens.len() {
                    method = Some(parse_method(&tokens[i]));
                }
            }
            "-H" | "--header" => {
                i += 1;
                if i < tokens.len() {
                    if let Some((k, v)) = split_header(&tokens[i]) {
                        headers.push(KvRow::new(k, v));
                    }
                }
            }
            "-d" | "--data" | "--data-raw" | "--data-binary" | "--data-ascii" => {
                i += 1;
                if i < tokens.len() {
                    let val = &tokens[i];
                    let part = if val.starts_with('@') {
                        format!("// file ref skipped: {}", val)
                    } else {
                        val.clone()
                    };
                    push_data(&mut body, &part);
                    data_given = true;
                }
            }
            "-F" | "--form" | "--form-string" => {
                i += 1;
                if i < tokens.len() {
                    if let Some((name, value)) = tokens[i].split_once('=') {
                        match value.strip_prefix('@') {
                            // shortcut: drops ;type= and ;filename= options, until someone needs them.
                            Some(path) if tok != "--form-string" => form_files
                                .push(KvRow::new(name, path.split(';').next().unwrap_or(path))),
                            _ => form_fields.push(KvRow::new(name, value)),
                        }
                        data_given = true;
                    }
                }
            }
            "--data-urlencode" => {
                i += 1;
                if i < tokens.len() {
                    push_data(&mut body, &tokens[i]);
                    data_given = true;
                }
            }
            "--json" => {
                i += 1;
                if i < tokens.len() {
                    body.push_str(&tokens[i]);
                    data_given = true;
                    headers.push(KvRow::new("Content-Type", "application/json"));
                    headers.push(KvRow::new("Accept", "application/json"));
                }
            }
            "-u" | "--user" => {
                i += 1;
                if i < tokens.len() {
                    let val = &tokens[i];
                    let (u, p) = match val.split_once(':') {
                        Some((u, p)) => (u.to_string(), p.to_string()),
                        None => (val.clone(), String::new()),
                    };
                    auth = Auth::Basic {
                        username: u,
                        password: p,
                    };
                }
            }
            "--oauth2-bearer" => {
                i += 1;
                if i < tokens.len() && matches!(auth, Auth::None) {
                    auth = Auth::Bearer {
                        token: tokens[i].trim().to_string(),
                    };
                }
            }
            "--url" => {
                i += 1;
                if i < tokens.len() {
                    url = Some(tokens[i].clone());
                }
            }
            "-A" | "--user-agent" => {
                i += 1;
                if i < tokens.len() {
                    headers.push(KvRow::new("User-Agent", tokens[i].clone()));
                }
            }
            "-b" | "--cookie" => {
                i += 1;
                if i < tokens.len() {
                    cookies.extend(parse_cookie_header(&tokens[i]));
                }
            }
            "-e" | "--referer" => {
                i += 1;
                if i < tokens.len() {
                    headers.push(KvRow::new("Referer", tokens[i].clone()));
                }
            }
            "-I" | "--head" => {
                method = Some(HttpMethod::HEAD);
            }
            "-G" | "--get" => {
                method = Some(HttpMethod::GET);
            }
            // Flags without args — ignore
            "-L" | "--location" | "-k" | "--insecure" | "--compressed" | "-s" | "--silent"
            | "-v" | "--verbose" | "-i" | "--include" | "-f" | "--fail" => {}
            // Flags with one ignored arg
            "-o" | "--output" | "-m" | "--max-time" | "--connect-timeout" | "--resolve" | "-w"
            | "--write-out" | "-x" | "--proxy" => {
                i += 1;
            }
            s if s.starts_with("--") || (s.starts_with('-') && s.len() > 1) => {
                // Unknown flag — skip; if next token doesn't look like a flag/URL, skip it too
            }
            _ => positional.push(tok.clone()),
        }
        i += 1;
    }

    // An unknown flag's argument also lands here, so prefer a token with a scheme.
    let url = url.or_else(|| {
        positional
            .iter()
            .find(|t| t.contains("://"))
            .or(positional.first())
            .cloned()
    });
    let full_url = url.ok_or_else(|| "No URL found".to_string())?;
    let (base_url, query_params) = split_url(&full_url);

    let method = method.unwrap_or(if data_given {
        HttpMethod::POST
    } else {
        HttpMethod::GET
    });

    let mut filtered_headers: Vec<KvRow> = Vec::new();
    for h in headers {
        if h.key.eq_ignore_ascii_case("Authorization") {
            if let Some(token) = bearer_token_from_authorization_header(&h.value) {
                if matches!(auth, Auth::None) {
                    auth = Auth::Bearer { token };
                    continue;
                }
            }
        }
        if h.key.eq_ignore_ascii_case("Cookie") {
            let parsed = parse_cookie_header(&h.value);
            if !parsed.is_empty() {
                cookies.extend(parsed);
                continue;
            }
        }
        filtered_headers.push(h);
    }

    Ok(Request {
        id: Uuid::new_v4().to_string(),
        name: "Imported from cURL".to_string(),
        description: String::new(),
        method,
        url: base_url,
        query_params,
        path_params: Vec::new(),
        headers: filtered_headers,
        cookies,
        body,
        body_ext: if form_fields.is_empty() && form_files.is_empty() {
            None
        } else {
            Some(BodyExt::MultipartForm {
                fields: form_fields,
                files: form_files,
            })
        },
        auth,
        extractors: Vec::new(),
        assertions: Vec::new(),
        source: None,
    })
}

/// curl joins repeated `-d` values with `&`.
fn push_data(body: &mut String, part: &str) {
    if !body.is_empty() {
        body.push('&');
    }
    body.push_str(part);
}

fn parse_method(s: &str) -> HttpMethod {
    match s.to_ascii_uppercase().as_str() {
        "GET" => HttpMethod::GET,
        "POST" => HttpMethod::POST,
        "PUT" => HttpMethod::PUT,
        "DELETE" => HttpMethod::DELETE,
        "PATCH" => HttpMethod::PATCH,
        "QUERY" => HttpMethod::QUERY,
        "HEAD" => HttpMethod::HEAD,
        "OPTIONS" => HttpMethod::OPTIONS,
        _ => HttpMethod::GET,
    }
}

fn split_header(s: &str) -> Option<(String, String)> {
    let (k, v) = s.split_once(':')?;
    Some((k.trim().to_string(), v.trim().to_string()))
}

pub fn split_url(full: &str) -> (String, Vec<KvRow>) {
    match full.split_once('?') {
        None => (full.to_string(), Vec::new()),
        Some((base, query)) => {
            let params = query
                .split('&')
                .filter(|p| !p.is_empty())
                .map(|p| match p.split_once('=') {
                    Some((k, v)) => KvRow::new(url_decode(k), url_decode(v)),
                    None => KvRow::new(url_decode(p), ""),
                })
                .collect();
            (base.to_string(), params)
        }
    }
}

fn url_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(b) => {
                        out.push(b);
                        i += 3;
                    }
                    Err(_) => {
                        out.push(bytes[i]);
                        i += 1;
                    }
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn tokenize(input: &str) -> Result<Vec<String>, String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut chars = input.chars().peekable();
    let mut in_single = false;
    let mut in_double = false;
    let mut in_ansi_c = false;
    let mut has_content = false;

    while let Some(c) = chars.next() {
        if in_single {
            if c == '\'' {
                in_single = false;
            } else {
                cur.push(c);
            }
            continue;
        }
        if in_ansi_c {
            if c == '\'' {
                in_ansi_c = false;
            } else if c == '\\' {
                if let Some(&next) = chars.peek() {
                    chars.next();
                    match next {
                        'n' => cur.push('\n'),
                        'r' => cur.push('\r'),
                        't' => cur.push('\t'),
                        '\\' => cur.push('\\'),
                        '\'' => cur.push('\''),
                        '"' => cur.push('"'),
                        '?' => cur.push('?'),
                        'a' => cur.push('\x07'),
                        'b' => cur.push('\x08'),
                        'e' | 'E' => cur.push('\x1B'),
                        'f' => cur.push('\x0C'),
                        'v' => cur.push('\x0B'),
                        '0' => cur.push('\0'),
                        'x' => {
                            let mut hex = String::new();
                            for _ in 0..2 {
                                if let Some(&h) = chars.peek() {
                                    if h.is_ascii_hexdigit() {
                                        chars.next();
                                        hex.push(h);
                                        continue;
                                    }
                                }
                                break;
                            }
                            if let Ok(b) = u32::from_str_radix(&hex, 16) {
                                if let Some(ch) = char::from_u32(b) {
                                    cur.push(ch);
                                }
                            }
                        }
                        'u' => {
                            let mut hex = String::new();
                            for _ in 0..4 {
                                if let Some(&h) = chars.peek() {
                                    if h.is_ascii_hexdigit() {
                                        chars.next();
                                        hex.push(h);
                                        continue;
                                    }
                                }
                                break;
                            }
                            if let Ok(b) = u32::from_str_radix(&hex, 16) {
                                if let Some(ch) = char::from_u32(b) {
                                    cur.push(ch);
                                }
                            }
                        }
                        'U' => {
                            let mut hex = String::new();
                            for _ in 0..8 {
                                if let Some(&h) = chars.peek() {
                                    if h.is_ascii_hexdigit() {
                                        chars.next();
                                        hex.push(h);
                                        continue;
                                    }
                                }
                                break;
                            }
                            if let Ok(b) = u32::from_str_radix(&hex, 16) {
                                if let Some(ch) = char::from_u32(b) {
                                    cur.push(ch);
                                }
                            }
                        }
                        _ => {
                            cur.push('\\');
                            cur.push(next);
                        }
                    }
                }
            } else {
                cur.push(c);
            }
            continue;
        }
        if in_double {
            match c {
                '"' => in_double = false,
                '\\' => {
                    if let Some(&next) = chars.peek() {
                        match next {
                            '"' | '\\' | '$' | '`' | '\n' => {
                                chars.next();
                                if next != '\n' {
                                    cur.push(next);
                                }
                            }
                            _ => cur.push('\\'),
                        }
                    }
                }
                _ => cur.push(c),
            }
            continue;
        }
        match c {
            '$' if matches!(chars.peek(), Some('\'')) => {
                chars.next();
                in_ansi_c = true;
                has_content = true;
            }
            '$' if matches!(chars.peek(), Some('"')) => {
                chars.next();
                in_double = true;
                has_content = true;
            }
            '\'' => {
                in_single = true;
                has_content = true;
            }
            '"' => {
                in_double = true;
                has_content = true;
            }
            '\\' => {
                if let Some(&next) = chars.peek() {
                    if next == '\n' || next == '\r' {
                        chars.next();
                        if next == '\r' {
                            if let Some(&'\n') = chars.peek() {
                                chars.next();
                            }
                        }
                        continue;
                    }
                    chars.next();
                    cur.push(next);
                    has_content = true;
                }
            }
            c if c.is_whitespace() => {
                if has_content {
                    tokens.push(std::mem::take(&mut cur));
                    has_content = false;
                }
            }
            _ => {
                cur.push(c);
                has_content = true;
            }
        }
    }
    if in_single || in_double || in_ansi_c {
        return Err("Unclosed quote".to_string());
    }
    if has_content {
        tokens.push(cur);
    }
    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenize_simple() {
        let toks = tokenize("curl -X POST 'https://x.com' -H 'A: B'").unwrap();
        assert_eq!(
            toks,
            vec!["curl", "-X", "POST", "https://x.com", "-H", "A: B"]
        );
    }

    #[test]
    fn parse_basic_get() {
        let r = parse_curl("curl https://example.com/path?a=1&b=2").unwrap();
        assert_eq!(r.method, HttpMethod::GET);
        assert_eq!(r.url, "https://example.com/path");
        assert_eq!(r.query_params.len(), 2);
    }

    #[test]
    fn parse_post_with_body_and_bearer() {
        let r = parse_curl(
            "curl -X POST 'https://api.example.com/v1/thing' \\\n  -H 'Content-Type: application/json' \\\n  -H 'Authorization: Bearer abc123' \\\n  -d '{\"k\":\"v\"}'",
        )
        .unwrap();
        assert_eq!(r.method, HttpMethod::POST);
        assert_eq!(r.body, "{\"k\":\"v\"}");
        assert!(matches!(r.auth, Auth::Bearer { token } if token == "abc123"));
        assert_eq!(r.headers.len(), 1);
    }

    #[test]
    fn parse_bearer_header_without_space_after_colon() {
        let r =
            parse_curl("curl https://api.example.com -H 'Authorization:Bearer abc123'").unwrap();

        assert!(matches!(r.auth, Auth::Bearer { token } if token == "abc123"));
        assert!(r.headers.is_empty());
    }

    #[test]
    fn parse_oauth2_bearer_flag() {
        let r = parse_curl("curl https://api.example.com --oauth2-bearer abc123").unwrap();

        assert!(matches!(r.auth, Auth::Bearer { token } if token == "abc123"));
        assert!(r.headers.is_empty());
    }

    #[test]
    fn parse_cookie_header_into_cookies_tab() {
        let r =
            parse_curl("curl https://api.example.com -H 'Cookie: sid=abc; theme=dark'").unwrap();

        assert!(r.headers.is_empty());
        assert_eq!(r.cookies.len(), 2);
        assert_eq!(r.cookies[0].key, "sid");
        assert_eq!(r.cookies[0].value, "abc");
        assert_eq!(r.cookies[1].key, "theme");
        assert_eq!(r.cookies[1].value, "dark");
    }

    #[test]
    fn parse_query_with_body() {
        let r = parse_curl(
            "curl -X QUERY 'https://api.example.com/search' \\\n  -H 'Content-Type: application/json' \\\n  --data-raw '{\"filter\":\"active\"}'",
        )
        .unwrap();

        assert_eq!(r.method, HttpMethod::QUERY);
        assert_eq!(r.url, "https://api.example.com/search");
        assert_eq!(r.body, "{\"filter\":\"active\"}");
    }

    #[test]
    fn parse_data_implies_post() {
        let r = parse_curl("curl https://x.com -d 'hello'").unwrap();
        assert_eq!(r.method, HttpMethod::POST);
        assert_eq!(r.body, "hello");
    }

    #[test]
    fn parse_ansi_c_quoted_body() {
        let r = parse_curl(
            "curl -X PUT https://x.com --data-raw $'{\"a\":\"line1\\nline2\",\"b\":\"hi\\u0021\"}'",
        )
        .unwrap();
        assert!(
            !r.body.starts_with('$'),
            "body kept literal $ prefix: {}",
            r.body
        );
        assert!(r.body.contains('\n'), "\\n not decoded: {:?}", r.body);
        assert!(r.body.contains('!'), "\\u0021 not decoded: {:?}", r.body);
    }

    #[test]
    fn parse_edge_flags_cookies_and_decoded_query() {
        let r = parse_curl(
            "curl --url 'https://api.example.com/search?q=rust%20lang&tag=a+b' \
             -A 'Rusty Test/1.0' \
             -e 'https://ref.example.com/start' \
             -b 'sid=abc; theme=dark' \
             -u 'alice:secret' \
             --compressed",
        )
        .unwrap();

        assert_eq!(r.method, HttpMethod::GET);
        assert_eq!(r.url, "https://api.example.com/search");
        assert_eq!(r.query_params.len(), 2);
        assert_eq!(r.query_params[0].key, "q");
        assert_eq!(r.query_params[0].value, "rust lang");
        assert_eq!(r.query_params[1].key, "tag");
        assert_eq!(r.query_params[1].value, "a b");
        assert_eq!(r.headers.len(), 2);
        assert_eq!(r.headers[0].key, "User-Agent");
        assert_eq!(r.headers[0].value, "Rusty Test/1.0");
        assert_eq!(r.headers[1].key, "Referer");
        assert_eq!(r.headers[1].value, "https://ref.example.com/start");
        assert_eq!(r.cookies.len(), 2);
        assert_eq!(r.cookies[0].key, "sid");
        assert_eq!(r.cookies[0].value, "abc");
        assert_eq!(r.cookies[1].key, "theme");
        assert_eq!(r.cookies[1].value, "dark");
        assert!(
            matches!(r.auth, Auth::Basic { username, password } if username == "alice" && password == "secret")
        );
    }

    #[test]
    fn parse_takes_url_after_unhandled_flags_and_joins_data() {
        let r =
            parse_curl("curl -F name=ada -c jar.txt https://api.example.com/upload -d a=1 -d b=2")
                .unwrap();
        assert_eq!(r.url, "https://api.example.com/upload");
        assert_eq!(r.body, "a=1&b=2");

        let r = parse_curl(r#"curl --json '{"a":1}' https://api.example.com/x"#).unwrap();
        assert_eq!(r.url, "https://api.example.com/x");
        assert_eq!(r.method, HttpMethod::POST);
        assert_eq!(r.body, r#"{"a":1}"#);
        assert!(r
            .headers
            .iter()
            .any(|h| h.key == "Content-Type" && h.value == "application/json"));
    }

    #[test]
    fn parse_head_and_file_data_reference() {
        let r = parse_curl("curl -I https://api.example.com/upload --data-binary @payload.json")
            .unwrap();

        assert_eq!(r.method, HttpMethod::HEAD);
        assert_eq!(r.url, "https://api.example.com/upload");
        assert_eq!(r.body, "// file ref skipped: @payload.json");
    }

    #[test]
    fn parse_get_keeps_body_when_get_flag_is_explicit() {
        let r = parse_curl("curl -G https://api.example.com/search --data-urlencode 'q=rust lang'")
            .unwrap();

        assert_eq!(r.method, HttpMethod::GET);
        assert_eq!(r.body, "q=rust lang");
    }

    #[test]
    fn to_curl_round_trip_shape() {
        let r = Request {
            id: "x".into(),
            name: "n".into(),
            description: String::new(),
            method: HttpMethod::POST,
            url: "https://a.com".into(),
            query_params: vec![KvRow::new("q", "1")],
            path_params: Vec::new(),
            headers: vec![KvRow::new("X-Foo", "bar")],
            cookies: vec![],
            body: "{}".into(),
            body_ext: None,
            auth: Auth::None,
            extractors: vec![],
            assertions: vec![],
            source: None,
        };
        let s = to_curl(&r);
        assert!(s.contains("curl"));
        assert!(s.contains("-X POST"));
        assert!(s.contains("https://a.com?q=1"));
        assert!(s.contains("-H 'X-Foo: bar'"));
        assert!(s.contains("--data-raw '{}'"));
    }

    #[test]
    fn to_curl_redacted_preserves_shape_without_secrets() {
        let r = Request {
            id: "x".into(),
            name: "n".into(),
            description: String::new(),
            method: HttpMethod::POST,
            url: "https://a.com/login?token=base-secret".into(),
            query_params: vec![
                KvRow::new("page", "1"),
                KvRow::new("api_key", "query-secret"),
            ],
            path_params: Vec::new(),
            headers: vec![
                KvRow::new("Authorization", "Bearer header-secret"),
                KvRow::new("Set-Cookie", "sid=set-secret; Path=/"),
                KvRow::new("X-Trace", "trace-1"),
            ],
            cookies: vec![KvRow::new("sid", "cookie-secret")],
            body: r#"{"username":"ada","password":"body-secret"}"#.into(),
            body_ext: None,
            auth: Auth::Basic {
                username: "ada".into(),
                password: "basic-secret".into(),
            },
            extractors: vec![],
            assertions: vec![],
            source: None,
        };

        let s = to_curl_redacted(&r);
        assert!(s.contains("-X POST"));
        assert!(s.contains("https://a.com/login?token=<redacted>&page=1&api_key=<redacted>"));
        assert!(s.contains("-H 'Authorization: Bearer <redacted>'"));
        assert!(s.contains("-H 'Set-Cookie: sid=<redacted>; Path=<redacted>'"));
        assert!(s.contains("-H 'X-Trace: trace-1'"));
        assert!(s.contains("-b 'sid=<redacted>'"));
        assert!(s.contains("-u 'ada:<redacted>'"));
        assert!(s.contains("\"password\": \"<redacted>\""));
        assert!(!s.contains("secret"));
    }

    #[test]
    fn form_flags_import_as_multipart_text_and_file_parts() {
        let r = parse_curl(
            "curl https://api.example.com/upload -F 'title=Q3 report' \\
             -F 'doc=@/tmp/report.pdf;type=application/pdf' --form-string 'handle=@ada'",
        )
        .unwrap();
        assert_eq!(r.method, HttpMethod::POST);
        assert_eq!(
            r.body_ext,
            Some(BodyExt::MultipartForm {
                fields: vec![
                    KvRow::new("title", "Q3 report"),
                    KvRow::new("handle", "@ada")
                ],
                files: vec![KvRow::new("doc", "/tmp/report.pdf")],
            })
        );
    }
}
