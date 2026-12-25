use crate::io::curl::{self, SnippetBody};
use crate::model::{Auth, Request};
use eframe::egui;
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId};

// Syntax-highlight palette. Dark values are Monokai-ish (original);
// light values are GitHub-ish (dark ink on soft paper). Functions read
// the global active theme so response/snippet views flip automatically
// when the user toggles Settings → Theme.
fn hl_text() -> Color32 {
    if crate::theme::is_light() {
        Color32::from_rgb(31, 35, 42) // #1F232A — matches palette text
    } else {
        Color32::from_rgb(224, 226, 232)
    }
}
fn hl_string() -> Color32 {
    if crate::theme::is_light() {
        Color32::from_rgb(10, 48, 105) // #0A3069 — dark blue strings
    } else {
        Color32::from_rgb(230, 219, 116) // Monokai yellow
    }
}
fn hl_flag() -> Color32 {
    if crate::theme::is_light() {
        Color32::from_rgb(17, 99, 41) // #116329 — dark green
    } else {
        Color32::from_rgb(102, 217, 239) // Monokai cyan
    }
}
fn hl_number() -> Color32 {
    if crate::theme::is_light() {
        Color32::from_rgb(149, 56, 0) // #953800 — dark orange
    } else {
        Color32::from_rgb(174, 129, 255) // Monokai purple
    }
}
fn hl_keyword() -> Color32 {
    if crate::theme::is_light() {
        Color32::from_rgb(207, 34, 46) // #CF222E — dark red
    } else {
        Color32::from_rgb(249, 65, 127) // Monokai pink, lifted to 4.5:1 on the panel
    }
}
fn hl_comment() -> Color32 {
    if crate::theme::is_light() {
        Color32::from_rgb(99, 108, 118) // #636C76, mid gray at 4.5:1 on every light surface
    } else {
        Color32::from_rgb(143, 138, 117) // Monokai comment grey, lifted to 4.5:1
    }
}
fn hl_lineno() -> Color32 {
    if crate::theme::is_light() {
        Color32::from_rgb(140, 149, 159) // #8C959F — dim gray on paper
    } else {
        Color32::from_rgb(100, 105, 115)
    }
}
fn hl_json_key() -> Color32 {
    if crate::theme::is_light() {
        Color32::from_rgb(5, 80, 174) // #0550AE — medium blue keys
    } else {
        Color32::from_rgb(166, 226, 46) // Monokai pale green
    }
}

// `build_snippet_layout_job` (the with-embedded-gutter variant) was
// replaced by `build_snippet_layout_job_content_only` paired with a
// separate gutter column. Kept here only if we ever need a single-
// LayoutJob fallback; marked dead_code to keep the build quiet.
#[allow(dead_code)]
pub fn build_snippet_layout_job(text: &str, lang: SnippetLang, _wrap_width: f32) -> LayoutJob {
    let font = FontId::monospace(12.5);
    let mut job = LayoutJob::default();
    for (line_idx, line) in text.split('\n').enumerate() {
        if line_idx > 0 {
            append(&mut job, "\n", &font, hl_text());
        }
        let lineno = format!("{:>3}  ", line_idx + 1);
        append(&mut job, &lineno, &font, hl_lineno());
        highlight_line(&mut job, line, lang, &font);
    }
    job
}

/// Same as `build_snippet_layout_job` but without the line-number gutter
/// embedded into the text. Intended to be paired with a separate gutter
/// column rendered to the left of the content — that way wrapped visual
/// rows of a long logical line continue inside the content column
/// instead of snapping back to the widget's left edge and overlapping
/// the gutter.
pub fn build_snippet_layout_job_content_only(text: &str, lang: SnippetLang) -> LayoutJob {
    let font = FontId::monospace(12.5);
    let mut job = LayoutJob::default();
    for (line_idx, line) in text.split('\n').enumerate() {
        if line_idx > 0 {
            append(&mut job, "\n", &font, hl_text());
        }
        highlight_line(&mut job, line, lang, &font);
    }
    job
}

fn append(job: &mut LayoutJob, text: &str, font: &FontId, color: Color32) {
    job.append(
        text,
        0.0,
        TextFormat {
            font_id: font.clone(),
            color,
            ..Default::default()
        },
    );
}

fn highlight_line(job: &mut LayoutJob, line: &str, lang: SnippetLang, font: &FontId) {
    // HTTPie / shell — a leading `#` comment colors the whole line.
    if matches!(lang, SnippetLang::HttpieShell | SnippetLang::Curl)
        && line.trim_start().starts_with('#')
    {
        append(job, line, font, hl_comment());
        return;
    }
    let bytes = line.as_bytes();
    let mut i = 0usize;
    let mut default_run_start = 0usize;

    let flush_default = |job: &mut LayoutJob, line: &str, start: usize, end: usize| {
        if end > start {
            append(job, &line[start..end], font, hl_text());
        }
    };

    while i < bytes.len() {
        let c = bytes[i];
        // String literal — quote matching, respects escapes.
        if c == b'\'' || c == b'"' {
            flush_default(job, line, default_run_start, i);
            let quote = c;
            let start = i;
            i += 1;
            while i < bytes.len() && bytes[i] != quote {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 2;
                } else {
                    i += 1;
                }
            }
            if i < bytes.len() {
                i += 1; // closing quote
            }
            append(job, &line[start..i], font, hl_string());
            default_run_start = i;
            continue;
        }

        // CLI flag — `-x` or `--xxx`, only when preceded by whitespace or
        // at the very start of the line.
        if c == b'-' {
            let preceded_ok = i == 0 || bytes[i - 1].is_ascii_whitespace();
            if preceded_ok {
                let start = i;
                i += 1;
                if i < bytes.len() && bytes[i] == b'-' {
                    i += 1;
                }
                let name_start = i;
                while i < bytes.len()
                    && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-' || bytes[i] == b'_')
                {
                    i += 1;
                }
                if i > name_start {
                    flush_default(job, line, default_run_start, start);
                    append(job, &line[start..i], font, hl_flag());
                    default_run_start = i;
                    continue;
                }
                // Not a flag after all — roll back.
                i = start;
            }
        }

        // Number literal.
        if c.is_ascii_digit() {
            let prev_is_word =
                i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
            if !prev_is_word {
                flush_default(job, line, default_run_start, i);
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                    i += 1;
                }
                append(job, &line[start..i], font, hl_number());
                default_run_start = i;
                continue;
            }
        }

        // Language keywords (Python / JS).
        if c.is_ascii_alphabetic() || c == b'_' {
            let prev_is_word =
                i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
            if !prev_is_word {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let word = &line[start..i];
                if is_keyword(word, lang) {
                    flush_default(job, line, default_run_start, start);
                    append(job, word, font, hl_keyword());
                    default_run_start = i;
                }
                continue;
            }
        }

        // Advance one UTF-8 codepoint (not one byte) to stay valid.
        let rest = &line[i..];
        let step = rest.chars().next().map(|c| c.len_utf8()).unwrap_or(1);
        i += step;
    }
    flush_default(job, line, default_run_start, bytes.len());
}

/// Build a syntax-highlighted `LayoutJob` for a JSON payload with a
/// line-number gutter. `search` (case-insensitive) paints match
/// backgrounds in accent color; empty = no search highlight.
#[allow(dead_code)]
pub fn build_json_layout_job_with_search(text: &str, search: &str) -> LayoutJob {
    let font = FontId::monospace(12.5);
    let mut job = LayoutJob::default();
    let search_lc = search.to_lowercase();
    let search_opt = if search_lc.is_empty() {
        None
    } else {
        Some(search_lc.as_str())
    };

    for (line_idx, line) in text.split('\n').enumerate() {
        if line_idx > 0 {
            append(&mut job, "\n", &font, hl_text());
        }
        let lineno = format!("{:>4}  ", line_idx + 1);
        append(&mut job, &lineno, &font, hl_lineno());
        highlight_json_line(&mut job, line, &font);
    }
    if let Some(q) = search_opt {
        apply_search_highlight(&mut job, text, q, None);
    }
    job
}

/// Same as `build_json_layout_job_with_search` but skips the embedded
/// line-number gutter. Pair with a separately-rendered gutter column
/// so wrapped continuation rows don't collide with the line numbers.
pub fn build_json_layout_job_content_only_with_search(text: &str, search: &str) -> LayoutJob {
    build_json_layout_job_content_only_with_search_active(text, search, None)
}

/// Content-only JSON layout with a stronger background on the active
/// zero-based search result. `active_match = None` highlights all matches
/// with the regular search color.
pub fn build_json_layout_job_content_only_with_search_active(
    text: &str,
    search: &str,
    active_match: Option<usize>,
) -> LayoutJob {
    let font = FontId::monospace(12.5);
    let mut job = LayoutJob::default();
    let search_lc = search.to_lowercase();
    let search_opt = if search_lc.is_empty() {
        None
    } else {
        Some(search_lc.as_str())
    };

    for (line_idx, line) in text.split('\n').enumerate() {
        if line_idx > 0 {
            append(&mut job, "\n", &font, hl_text());
        }
        highlight_json_line(&mut job, line, &font);
    }
    if let Some(q) = search_opt {
        apply_search_highlight(&mut job, text, q, active_match);
    }
    job
}

/// Post-pass: rewrite each section's background where its text
/// substring-matches `query` (case-insensitive). We walk the
/// accumulated sections, find match ranges in the section's own text,
/// and split sections so only matched chars get the highlight bg.
fn apply_search_highlight(
    job: &mut LayoutJob,
    _full_text: &str,
    query: &str,
    active_match: Option<usize>,
) {
    // Match against the WHOLE text first, then intersect with sections.
    // Syntax highlighting splits a line into many small sections (key,
    // colon, value…), so matching per-section silently drops any match
    // that spans a token boundary — while the find-bar counter, which
    // scans the whole body, still counts it (issue #84).
    let mut matches: Vec<(usize, usize)> = Vec::new();
    let mut cursor = 0;
    while let Some(range) = find_ci_from(&job.text, cursor, query) {
        cursor = range.1;
        matches.push(range);
    }
    if matches.is_empty() {
        return;
    }

    let sections = std::mem::take(&mut job.sections);
    let text = job.text.clone();
    job.text.clear();
    let bg = crate::theme::with_alpha(Color32::from_rgb(206, 66, 43), 120); // rust-orange highlight
    let active_bg = crate::theme::with_alpha(Color32::from_rgb(239, 106, 69), 210);

    // Sections and matches are both in text order — sweep with one
    // persistent match index instead of rescanning matches per section.
    let mut mi = 0usize;
    for sec in sections {
        let (sec_start, sec_end) = (sec.byte_range.start.0, sec.byte_range.end.0);
        let mut cursor = sec_start;
        while mi < matches.len() && matches[mi].1 <= sec_start {
            mi += 1;
        }
        let mut i = mi;
        while i < matches.len() && matches[i].0 < sec_end {
            let (m_start, m_end) = matches[i];
            let start = m_start.max(sec_start);
            let end = m_end.min(sec_end);
            if start > cursor {
                append_section(job, &text[cursor..start], &sec.format, None);
            }
            let match_bg = if active_match == Some(i) {
                active_bg
            } else {
                bg
            };
            append_section(job, &text[start..end], &sec.format, Some(match_bg));
            cursor = end;
            if m_end <= sec_end {
                i += 1;
            } else {
                // Match continues into the next section — keep it current.
                break;
            }
        }
        if cursor < sec_end {
            append_section(job, &text[cursor..sec_end], &sec.format, None);
        }
    }
}

/// Case-insensitive substring search returning byte offsets into the
/// ORIGINAL haystack, starting at or after byte offset `from`.
/// `query_lc` must already be lowercased. We can't search a
/// `to_lowercase()` copy and reuse its offsets: case folding changes
/// byte lengths ('İ' U+0130 is 2 bytes, its lowercase form "i\u{307}"
/// is 3), so copied offsets drift and slicing the original panics.
/// O(n·m) worst case — fine for a render layouter.
pub(crate) fn find_ci_from(haystack: &str, from: usize, query_lc: &str) -> Option<(usize, usize)> {
    if query_lc.is_empty() {
        return None;
    }
    haystack[from..]
        .char_indices()
        .map(|(off, _)| from + off)
        .find_map(|start| match_ci_at(haystack, start, query_lc).map(|end| (start, end)))
}

/// If the text at byte offset `start` (a char boundary) matches
/// `query_lc` case-insensitively, return the end byte offset — always
/// a char boundary of the original. A query ending inside a
/// multi-char case fold still matches; the whole source char is
/// included in the range.
fn match_ci_at(haystack: &str, start: usize, query_lc: &str) -> Option<usize> {
    let mut q = query_lc.chars();
    let mut next_q = q.next();
    for (off, c) in haystack[start..].char_indices() {
        if next_q.is_none() {
            return Some(start + off);
        }
        for folded in c.to_lowercase() {
            match next_q {
                Some(expect) if expect == folded => next_q = q.next(),
                Some(_) => return None,
                // Query exhausted mid-fold — accept, keep the char whole.
                None => break,
            }
        }
    }
    if next_q.is_none() {
        Some(haystack.len())
    } else {
        None
    }
}

fn append_section(job: &mut LayoutJob, piece: &str, base: &TextFormat, bg: Option<Color32>) {
    let mut fmt = base.clone();
    if let Some(c) = bg {
        fmt.background = c;
    }
    job.append(piece, 0.0, fmt);
}

fn highlight_json_line(job: &mut LayoutJob, line: &str, font: &FontId) {
    let bytes = line.as_bytes();
    let mut i = 0usize;
    let mut default_start = 0usize;

    let flush = |job: &mut LayoutJob, line: &str, start: usize, end: usize| {
        if end > start {
            append(job, &line[start..end], font, hl_text());
        }
    };

    while i < bytes.len() {
        let c = bytes[i];

        // JSON string — always double-quoted; detect whether it's a key
        // (followed by `:`) or a value string so they can take different
        // colors.
        if c == b'"' {
            flush(job, line, default_start, i);
            let start = i;
            i += 1;
            while i < bytes.len() && bytes[i] != b'"' {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 2;
                } else {
                    i += 1;
                }
            }
            if i < bytes.len() {
                i += 1;
            }
            // Look ahead: is the next non-whitespace char `:`? That means
            // this is an object key.
            let mut peek = i;
            while peek < bytes.len() && bytes[peek].is_ascii_whitespace() {
                peek += 1;
            }
            let is_key = peek < bytes.len() && bytes[peek] == b':';
            let color = if is_key { hl_json_key() } else { hl_string() };
            append(job, &line[start..i], font, color);
            default_start = i;
            continue;
        }

        // Keyword literal: true / false / null.
        if c.is_ascii_alphabetic() {
            let prev_is_word =
                i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
            if !prev_is_word {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let word = &line[start..i];
                if matches!(word, "true" | "false" | "null") {
                    flush(job, line, default_start, start);
                    append(job, word, font, hl_keyword());
                    default_start = i;
                }
                continue;
            }
        }

        // Numbers (incl. leading `-` and decimals).
        if c.is_ascii_digit() || (c == b'-' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit())
        {
            let start = i;
            if c == b'-' {
                i += 1;
            }
            while i < bytes.len()
                && (bytes[i].is_ascii_digit()
                    || bytes[i] == b'.'
                    || bytes[i] == b'e'
                    || bytes[i] == b'E'
                    || bytes[i] == b'+'
                    || bytes[i] == b'-')
            {
                i += 1;
            }
            flush(job, line, default_start, start);
            append(job, &line[start..i], font, hl_number());
            default_start = i;
            continue;
        }

        // Advance one codepoint.
        let rest = &line[i..];
        let step = rest.chars().next().map(|c| c.len_utf8()).unwrap_or(1);
        i += step;
    }
    flush(job, line, default_start, bytes.len());
}

fn is_keyword(word: &str, lang: SnippetLang) -> bool {
    match lang {
        SnippetLang::Python => matches!(
            word,
            "import"
                | "from"
                | "as"
                | "if"
                | "else"
                | "return"
                | "print"
                | "def"
                | "None"
                | "True"
                | "False"
        ),
        SnippetLang::JavaScript => matches!(
            word,
            "const"
                | "let"
                | "var"
                | "function"
                | "return"
                | "await"
                | "async"
                | "if"
                | "else"
                | "true"
                | "false"
                | "null"
        ),
        _ => false,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SnippetLang {
    Curl,
    Python,
    JavaScript,
    HttpieShell,
}

impl SnippetLang {
    pub fn label(&self) -> &'static str {
        match self {
            SnippetLang::Curl => "cURL",
            SnippetLang::Python => "Python (requests)",
            SnippetLang::JavaScript => "JavaScript (fetch)",
            SnippetLang::HttpieShell => "HTTPie",
        }
    }
}

pub fn render_snippet(req: &Request, lang: SnippetLang) -> String {
    render_snippet_inner(req, lang, false)
}

pub fn render_snippet_redacted(req: &Request, lang: SnippetLang) -> String {
    render_snippet_inner(req, lang, true)
}

fn render_snippet_inner(req: &Request, lang: SnippetLang, redact: bool) -> String {
    match lang {
        SnippetLang::Curl => {
            if redact {
                curl::to_curl_redacted(req)
            } else {
                curl::to_curl(req)
            }
        }
        SnippetLang::Python => python(req, redact),
        SnippetLang::JavaScript => javascript(req, redact),
        SnippetLang::HttpieShell => httpie(req, redact),
    }
}

/// Request headers plus the Content-Type the body mode implies.
fn headers_with_body_type(
    req: &Request,
    body: &SnippetBody,
    redact: bool,
) -> Vec<(String, String)> {
    let mut headers = collect_send_headers(req, redact);
    if let SnippetBody::Text {
        content_type: Some(ct),
        ..
    } = body
    {
        headers.push(("Content-Type".into(), ct.to_string()));
    }
    headers
}

fn collect_send_headers(req: &Request, redact: bool) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = req
        .headers
        .iter()
        .filter(|h| h.enabled && !h.key.trim().is_empty())
        .map(|h| {
            let value = if redact {
                crate::privacy::redact_header_value(&h.key, &h.value)
            } else {
                h.value.clone()
            };
            (h.key.clone(), value)
        })
        .collect();
    if let Auth::Bearer { token } = &req.auth {
        if !token.is_empty() {
            let token = if redact {
                crate::privacy::REDACTED_VALUE
            } else {
                token
            };
            out.push(("Authorization".into(), format!("Bearer {}", token)));
        }
    }
    // OAuth2 → Bearer <access_token>, mirroring the send path.
    if let Auth::OAuth2(s) = &req.auth {
        if !s.access_token.is_empty() {
            let token = if redact {
                crate::privacy::REDACTED_VALUE
            } else {
                &s.access_token
            };
            out.push(("Authorization".into(), format!("Bearer {}", token)));
        }
    }
    out
}

fn python(req: &Request, redact: bool) -> String {
    let mut s = String::new();
    s.push_str("import requests\n\n");
    let url = curl::build_full_url(&crate::net::ensure_url_scheme(&req.url), &req.query_params);
    let url = if redact {
        crate::privacy::redact_url_sensitive_query_values(&url)
    } else {
        url
    };
    s.push_str(&format!("url = {:?}\n", url));
    let body = curl::snippet_body(req, redact);
    let headers = headers_with_body_type(req, &body, redact);
    if !headers.is_empty() {
        s.push_str("headers = {\n");
        for (k, v) in &headers {
            s.push_str(&format!("    {:?}: {:?},\n", k, v));
        }
        s.push_str("}\n");
    } else {
        s.push_str("headers = {}\n");
    }
    let cookies: Vec<(&String, &str)> = req
        .cookies
        .iter()
        .filter(|c| c.enabled && !c.key.is_empty())
        .map(|c| {
            let value = if redact {
                crate::privacy::REDACTED_VALUE
            } else {
                c.value.as_str()
            };
            (&c.key, value)
        })
        .collect();
    if !cookies.is_empty() {
        s.push_str("cookies = {\n");
        for (k, v) in &cookies {
            s.push_str(&format!("    {:?}: {:?},\n", k, v));
        }
        s.push_str("}\n");
    }
    let mut auth_arg = String::new();
    if let Auth::Basic { username, password } = &req.auth {
        if !username.is_empty() {
            let password = if redact {
                crate::privacy::REDACTED_VALUE
            } else {
                password
            };
            auth_arg = format!(", auth=({:?}, {:?})", username, password);
        }
    }
    let cookies_arg = if cookies.is_empty() {
        ""
    } else {
        ", cookies=cookies"
    };
    let method = format!("{}", req.method).to_lowercase();
    match body {
        SnippetBody::Text { text, .. } => {
            s.push_str(&format!("payload = {:?}\n\n", text));
            s.push_str(&format!(
                "response = requests.{}(url, headers=headers{}{}, data=payload)\n",
                method, cookies_arg, auth_arg
            ));
        }
        SnippetBody::Multipart(fields) => {
            s.push_str("files = [\n");
            for (k, v) in &fields {
                s.push_str(&format!("    ({:?}, (None, {:?})),\n", k, v));
            }
            s.push_str("]\n\n");
            s.push_str(&format!(
                "response = requests.{}(url, headers=headers{}{}, files=files)\n",
                method, cookies_arg, auth_arg
            ));
        }
        SnippetBody::None => {
            s.push_str(&format!(
                "\nresponse = requests.{}(url, headers=headers{}{})\n",
                method, cookies_arg, auth_arg
            ));
        }
    }
    s.push_str("print(response.status_code)\nprint(response.text)\n");
    s
}

fn javascript(req: &Request, redact: bool) -> String {
    let mut s = String::new();
    let url = curl::build_full_url(&crate::net::ensure_url_scheme(&req.url), &req.query_params);
    let url = if redact {
        crate::privacy::redact_url_sensitive_query_values(&url)
    } else {
        url
    };
    s.push_str(&format!("const url = {:?};\n\n", url));
    let body = curl::snippet_body(req, redact);
    if let SnippetBody::Multipart(fields) = &body {
        s.push_str("const form = new FormData();\n");
        for (k, v) in fields {
            s.push_str(&format!("form.append({:?}, {:?});\n", k, v));
        }
        s.push('\n');
    }
    s.push_str("const options = {\n");
    s.push_str(&format!("  method: {:?},\n", req.method.to_string()));
    let mut headers = headers_with_body_type(req, &body, redact);
    // fetch has no auth option, so Basic auth goes in as a header.
    if let Auth::Basic { username, password } = &req.auth {
        if !username.is_empty() {
            let value = if redact {
                format!("Basic {}", crate::privacy::REDACTED_VALUE)
            } else {
                use base64::Engine;
                let raw = format!("{}:{}", username, password);
                format!(
                    "Basic {}",
                    base64::engine::general_purpose::STANDARD.encode(raw)
                )
            };
            headers.push(("Authorization".into(), value));
        }
    }
    let cookies: Vec<String> = req
        .cookies
        .iter()
        .filter(|c| c.enabled && !c.key.is_empty())
        .map(|c| {
            let value = if redact {
                crate::privacy::REDACTED_VALUE
            } else {
                &c.value
            };
            format!("{}={}", c.key, value)
        })
        .collect();
    let mut header_lines: Vec<String> = headers
        .iter()
        .map(|(k, v)| format!("    {:?}: {:?}", k, v))
        .collect();
    if !cookies.is_empty() {
        header_lines.push(format!("    \"Cookie\": {:?}", cookies.join("; ")));
    }
    if !header_lines.is_empty() {
        s.push_str("  headers: {\n");
        s.push_str(&header_lines.join(",\n"));
        s.push_str(",\n  },\n");
    }
    match body {
        SnippetBody::Text { text, .. } => s.push_str(&format!("  body: {:?},\n", text)),
        SnippetBody::Multipart(_) => s.push_str("  body: form,\n"),
        SnippetBody::None => {}
    }
    s.push_str("};\n\n");
    s.push_str("fetch(url, options)\n");
    s.push_str("  .then((res) => res.text())\n");
    s.push_str("  .then(console.log)\n");
    s.push_str("  .catch(console.error);\n");
    s
}

fn httpie(req: &Request, redact: bool) -> String {
    let mut parts: Vec<String> = vec!["http".into(), format!("{}", req.method)];
    let url = curl::build_full_url(&crate::net::ensure_url_scheme(&req.url), &req.query_params);
    let url = if redact {
        crate::privacy::redact_url_sensitive_query_values(&url)
    } else {
        url
    };
    parts.push(format!("'{}'", url.replace('\'', "'\\''")));
    let body = curl::snippet_body(req, redact);
    for (k, v) in headers_with_body_type(req, &body, redact) {
        parts.push(format!("'{}:{}'", k, v));
    }
    if let Auth::Basic { username, password } = &req.auth {
        if !username.is_empty() {
            let password = if redact {
                crate::privacy::REDACTED_VALUE
            } else {
                password
            };
            parts.push(format!("--auth='{}:{}'", username, password));
        }
    }
    let cookies: Vec<String> = req
        .cookies
        .iter()
        .filter(|c| c.enabled && !c.key.is_empty())
        .map(|c| {
            let value = if redact {
                crate::privacy::REDACTED_VALUE
            } else {
                &c.value
            };
            format!("{}={}", c.key, value)
        })
        .collect();
    if !cookies.is_empty() {
        parts.push(format!("'Cookie:{}'", cookies.join("; ")));
    }
    if let SnippetBody::Multipart(fields) = &body {
        parts.push("--multipart".into());
        for (k, v) in fields {
            parts.push(format!(
                "'{}'",
                format!("{}={}", k, v).replace('\'', "'\\''")
            ));
        }
    }
    let mut s = parts.join(" ");
    if let SnippetBody::Text { text, .. } = body {
        s.push_str(&format!(
            "\n# body (use --raw or pipe stdin):\n# echo {:?} | http ...",
            text
        ));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Auth, HttpMethod, KvRow, Request};

    #[test]
    fn highlight_colours_meet_wcag_aa_on_code_surfaces() {
        let ctx = egui::Context::default();
        for theme in [
            crate::model::Theme::Dark,
            crate::model::Theme::Light,
            crate::model::Theme::Postman,
        ] {
            crate::theme::apply_style(&ctx, theme);
            let t = crate::theme::tokens();
            let colours = [
                ("text", hl_text()),
                ("string", hl_string()),
                ("flag", hl_flag()),
                ("number", hl_number()),
                ("keyword", hl_keyword()),
                ("comment", hl_comment()),
                ("json_key", hl_json_key()),
            ];
            for (name, fg) in colours {
                for (bg_name, bg) in [
                    ("canvas", t.canvas),
                    ("panel", t.panel),
                    ("sunken", t.sunken),
                ] {
                    let ratio = crate::theme::contrast_ratio(fg, bg);
                    assert!(
                        ratio >= 4.5,
                        "{theme:?}: {name} on {bg_name} is {ratio:.2}:1"
                    );
                }
            }
        }
    }

    fn secret_request() -> Request {
        Request {
            id: "x".into(),
            name: "n".into(),
            description: String::new(),
            method: HttpMethod::POST,
            url: "https://api.example.com/login".into(),
            query_params: vec![
                KvRow::new("page", "1"),
                KvRow::new("access_token", "query-secret"),
            ],
            path_params: vec![],
            headers: vec![
                KvRow::new("Content-Type", "application/json"),
                KvRow::new("Authorization", "Bearer header-secret"),
                KvRow::new("X-Api-Key", "header-key-secret"),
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
        }
    }

    fn body_mode_request(body_ext: crate::model::BodyExt) -> Request {
        Request {
            body: "stale raw text".into(),
            body_ext: Some(body_ext),
            headers: vec![],
            query_params: vec![],
            cookies: vec![],
            auth: Auth::None,
            ..secret_request()
        }
    }

    #[test]
    fn snippets_send_the_body_mode_not_the_raw_text() {
        use crate::model::BodyExt;
        let form = body_mode_request(BodyExt::FormUrlEncoded {
            fields: vec![KvRow::new("a", "1"), KvRow::new("b c", "d")],
        });
        for lang in [
            SnippetLang::Curl,
            SnippetLang::Python,
            SnippetLang::JavaScript,
        ] {
            let s = render_snippet(&form, lang);
            assert!(s.contains("a=1&b%20c=d"), "{s}");
            assert!(s.contains("application/x-www-form-urlencoded"), "{s}");
            assert!(!s.contains("stale"), "{s}");
        }

        let multipart = body_mode_request(BodyExt::MultipartForm {
            fields: vec![KvRow::new("name", "ada")],
            files: vec![],
        });
        let curl = render_snippet(&multipart, SnippetLang::Curl);
        assert!(curl.contains("--form-string 'name=ada'"), "{curl}");
        assert!(!curl.contains("stale"), "{curl}");

        let mut graphql = body_mode_request(BodyExt::GraphQL {
            variables: r#"{"id":1}"#.into(),
        });
        graphql.body = "query { me { id } }".into();
        let curl = render_snippet(&graphql, SnippetLang::Curl);
        assert!(curl.contains(r#""query":"query { me { id } }""#), "{curl}");
        assert!(curl.contains(r#""variables":{"id":1}"#), "{curl}");
        assert!(
            curl.contains("-H 'Content-Type: application/json'"),
            "{curl}"
        );
    }

    #[test]
    fn javascript_snippet_sends_basic_auth() {
        let mut req = secret_request();
        req.auth = Auth::Basic {
            username: "ada".into(),
            password: "pw".into(),
        };
        let s = render_snippet(&req, SnippetLang::JavaScript);
        assert!(s.contains(r#""Authorization": "Basic YWRhOnB3""#), "{s}");
    }

    #[test]
    fn redacts_curl_snippet() {
        let s = render_snippet_redacted(&secret_request(), SnippetLang::Curl);
        assert!(s.contains("access_token=<redacted>"));
        assert!(s.contains("-H 'Authorization: Bearer <redacted>'"));
        assert!(s.contains("-H 'X-Api-Key: <redacted>'"));
        assert!(s.contains("-b 'sid=<redacted>'"));
        assert!(s.contains("-u 'ada:<redacted>'"));
        assert!(s.contains("\"password\": \"<redacted>\""));
        assert!(!s.contains("secret"));
    }

    #[test]
    fn redacts_python_snippet() {
        let s = render_snippet_redacted(&secret_request(), SnippetLang::Python);
        assert!(s.contains("access_token=<redacted>"));
        assert!(s.contains("\"Authorization\": \"Bearer <redacted>\""));
        assert!(s.contains("\"X-Api-Key\": \"<redacted>\""));
        assert!(s.contains("\"sid\": \"<redacted>\""));
        assert!(s.contains("auth=(\"ada\", \"<redacted>\")"));
        assert!(s.contains("\\\"password\\\": \\\"<redacted>\\\""));
        assert!(!s.contains("secret"));
    }

    #[test]
    fn redacts_javascript_fetch_snippet() {
        let s = render_snippet_redacted(&secret_request(), SnippetLang::JavaScript);
        assert!(s.contains("access_token=<redacted>"));
        assert!(s.contains("\"Authorization\": \"Bearer <redacted>\""));
        assert!(s.contains("\"X-Api-Key\": \"<redacted>\""));
        assert!(s.contains("\"Cookie\": \"sid=<redacted>\""));
        assert!(s.contains("\\\"password\\\": \\\"<redacted>\\\""));
        assert!(!s.contains("secret"));
    }

    #[test]
    fn redacts_httpie_snippet() {
        let s = render_snippet_redacted(&secret_request(), SnippetLang::HttpieShell);
        assert!(s.contains("access_token=<redacted>"));
        assert!(s.contains("'Authorization:Bearer <redacted>'"));
        assert!(s.contains("'X-Api-Key:<redacted>'"));
        assert!(s.contains("'Cookie:sid=<redacted>'"));
        assert!(s.contains("--auth='ada:<redacted>'"));
        assert!(s.contains("\\\"password\\\": \\\"<redacted>\\\""));
        assert!(!s.contains("secret"));
    }

    #[test]
    fn find_ci_reports_original_offsets_past_length_changing_folds() {
        // "İstanbul" starts with 'İ' (U+0130, 2 bytes) whose lowercase
        // form "i\u{307}" is 3 bytes — offsets found in a lowercased
        // copy drift by one byte per 'İ' and used to panic the slicer.
        let text = "İstanbul istanbul";
        let (start, end) = find_ci_from(text, 0, "istanbul").expect("match");
        assert_eq!(&text[start..end], "istanbul");
        assert!(text.is_char_boundary(start) && text.is_char_boundary(end));
        assert!(find_ci_from(text, end, "istanbul").is_none());
    }

    #[test]
    fn find_ci_match_ending_mid_fold_stays_on_char_boundary() {
        // Query "i" against 'İ' exhausts inside the two-char fold —
        // the range must still end on a boundary of the original.
        let text = "İx";
        let (start, end) = find_ci_from(text, 0, "i").expect("match");
        assert_eq!((start, end), (0, 'İ'.len_utf8()));
        assert!(text.is_char_boundary(end));
    }

    #[test]
    fn search_highlight_paints_match_spanning_sections() {
        // Syntax highlighting splits `{"name": 1}` into several token
        // sections; a query crossing those boundaries used to be counted
        // by the find bar but never painted (issue #84).
        let text = "{\"name\": 1}";
        let job = build_json_layout_job_content_only_with_search(text, "ame\": 1");
        let matched: String = job
            .sections
            .iter()
            .filter(|s| s.format.background != Color32::TRANSPARENT)
            .map(|s| &job.text[s.byte_range.start.0..s.byte_range.end.0])
            .collect();
        assert_eq!(matched, "ame\": 1");
    }

    #[test]
    fn search_highlight_active_index_counts_globally() {
        // Active-match index must follow global text order, matching the
        // find bar's counter — not per-section discovery order.
        let text = "{\"a\": \"xx\", \"b\": \"xx\"}";
        let job = build_json_layout_job_content_only_with_search_active(text, "xx", Some(1));
        let active = crate::theme::with_alpha(Color32::from_rgb(239, 106, 69), 210);
        let active_text: String = job
            .sections
            .iter()
            .filter(|s| s.format.background == active)
            .map(|s| &job.text[s.byte_range.start.0..s.byte_range.end.0])
            .collect();
        assert_eq!(active_text, "xx");
        // The second occurrence is the active one — it sits after "b".
        let active_start = job
            .sections
            .iter()
            .find(|s| s.format.background == active)
            .map(|s| s.byte_range.start.0)
            .unwrap();
        assert!(job.text[..active_start].contains("\"b\""));
    }

    #[test]
    fn search_highlight_survives_length_changing_folds() {
        // With the old lowercased-copy offsets this sliced past the
        // end of the original text and panicked the render layouter.
        let text = "İİİ istanbul";
        let mut job = LayoutJob::default();
        job.append(text, 0.0, TextFormat::default());
        apply_search_highlight(&mut job, text, "istanbul", None);
        assert_eq!(job.text, text);
        let matched: Vec<&str> = job
            .sections
            .iter()
            .filter(|s| s.format.background != Color32::TRANSPARENT)
            .map(|s| &job.text[s.byte_range.start.0..s.byte_range.end.0])
            .collect();
        assert_eq!(matched, vec!["istanbul"]);
    }
}
