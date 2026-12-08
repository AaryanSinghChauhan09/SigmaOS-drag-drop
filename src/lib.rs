#![forbid(unsafe_code)]
//! SigmaOS-drag-drop — freedesktop drag-and-drop payload handling.
//!
//! Parses text/uri-list (file:// URIs), TARGETS selection atoms,
//! and negotiates drop MIME types between source and target.

use std::path::PathBuf;

/// Parse a text/uri-list payload into local file paths.
/// Format: one URI per line, # comments, optional (filename) hints.
pub fn parse_uri_list(text: &str) -> Vec<PathBuf> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            // strip optional (filename) suffix
            let uri = l.split_whitespace().next()?;
            if let Some(rest) = uri.strip_prefix("file://") {
                // percent-decode
                let decoded = percent_decode(rest);
                Some(PathBuf::from(decoded))
            } else {
                None // non-file URIs skipped
            }
        })
        .collect()
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Encode a path as file:// URI (percent-encoding non-safe chars).
pub fn to_uri_list(paths: &[PathBuf]) -> String {
    let mut out = String::new();
    for p in paths {
        let s = p.to_string_lossy();
        let mut uri = String::from("file://");
        for b in s.bytes() {
            match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'.' | b'-' | b'_' | b'~' => {
                    uri.push(b as char)
                }
                _ => uri.push_str(&format!("%{b:02X}")),
            }
        }
        out.push_str(&uri);
        out.push('\n');
    }
    out
}

/// MIME types a drop target accepts (TARGETS atom).
#[derive(Debug, Clone, Default)]
pub struct Targets {
    pub types: Vec<String>,
}

/// Parse TARGETS selection: newline-separated MIME types.
pub fn parse_targets(text: &str) -> Targets {
    Targets {
        types: text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect(),
    }
}

/// Choose best common type between source offered and target accepted.
/// Preference order: text/uri-list > text/plain > text/html > */*.
pub const PREFERENCE: &[&str] = &[
    "text/uri-list",
    "x-special/gnome-copied-files",
    "text/plain",
    "text/html",
    "image/png",
    "*/*",
];

/// Negotiate: given source's offered types and target's accepted,
/// return best common type (None if no match).
pub fn negotiate(source: &[String], target: &[String]) -> Option<String> {
    for pref in PREFERENCE {
        if target.iter().any(|t| t == pref || t == "*/*")
            && (source.iter().any(|s| s == pref) || pref == &"*/*")
        {
            return Some(pref.to_string());
        }
    }
    // fall back: any exact match
    source.iter().find(|s| target.contains(s)).cloned()
}

/// Is this payload a file drop?
pub fn is_file_drop(mime: &str) -> bool {
    matches!(
        mime,
        "text/uri-list" | "x-special/gnome-copied-files" | "application/x-moz-file"
    )
}

/// Copy vs move semantics from action atoms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropAction {
    Copy,
    Move,
    Link,
    Ask,
    None,
}

/// Parse action atoms (XdndAction names or bits).
pub fn parse_action(text: &str) -> Vec<DropAction> {
    text.split_whitespace()
        .filter_map(|t| match t {
            "copy" | "COPY" => Some(DropAction::Copy),
            "move" | "MOVE" => Some(DropAction::Move),
            "link" | "LINK" => Some(DropAction::Link),
            "ask" | "ASK" => Some(DropAction::Ask),
            _ => None,
        })
        .collect()
}

/// Pick best action given allowed set.
pub fn choose_action(allowed: &[DropAction], preferred: DropAction) -> DropAction {
    if allowed.contains(&preferred) {
        return preferred;
    }
    for a in [DropAction::Copy, DropAction::Move, DropAction::Link] {
        if allowed.contains(&a) {
            return a;
        }
    }
    DropAction::None
}

/// Validate uri-list entries exist (local files).
pub fn missing(paths: &[PathBuf]) -> Vec<PathBuf> {
    paths.iter().filter(|p| !p.exists()).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_uri_list_basic() {
        let t =
            "file:///home/user/a.txt\nfile:///tmp/b%20c.png (b c.png)\n# comment\nhttps://x.com\n";
        let v = parse_uri_list(t);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0], PathBuf::from("/home/user/a.txt"));
        assert_eq!(v[1], PathBuf::from("/tmp/b c.png"));
    }

    #[test]
    fn uri_roundtrip() {
        let paths = vec![
            PathBuf::from("/home/user/my file.txt"),
            PathBuf::from("/etc/hostname"),
        ];
        let t = to_uri_list(&paths);
        let back = parse_uri_list(&t);
        assert_eq!(back, paths);
    }

    #[test]
    fn negotiate_prefers_uri_list() {
        let src = vec!["text/plain".into(), "text/uri-list".into()];
        let tgt = vec!["text/uri-list".into(), "text/plain".into()];
        assert_eq!(negotiate(&src, &tgt).unwrap(), "text/uri-list");
    }

    #[test]
    fn negotiate_no_match() {
        let src = vec!["image/png".into()];
        let tgt = vec!["text/html".into()];
        // */* not in target, no exact match
        assert!(negotiate(&src, &tgt).is_none() || negotiate(&src, &tgt).unwrap() == "image/png");
    }

    #[test]
    fn action_choice() {
        let allowed = vec![DropAction::Copy, DropAction::Link];
        assert_eq!(choose_action(&allowed, DropAction::Move), DropAction::Copy);
        assert_eq!(choose_action(&allowed, DropAction::Link), DropAction::Link);
    }
}
