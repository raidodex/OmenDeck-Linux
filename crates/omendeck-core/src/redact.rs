//! Diagnostic secret/PII redaction utilities.

/// Placeholder emitted when redacting sensitive host identifiers.
pub const REDACTED: &str = "[REDACTED]";

/// Replaces an optional sensitive identifier (serial, UUID, machine-id, hostname) when `redact` is true.
pub fn redact_value(value: Option<&str>, redact: bool) -> Option<String> {
    match (value, redact) {
        (None, _) => None,
        (Some(v), false) => Some(v.to_string()),
        (Some(v), true) if v.trim().is_empty() => None,
        (Some(_), true) => Some(REDACTED.to_string()),
    }
}

/// Scrubs `/home/<user>/...` path segments without touching system paths.
pub fn redact_path_usernames(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(idx) = rest.find("/home/") {
        out.push_str(&rest[..idx + "/home/".len()]);
        let after = &rest[idx + "/home/".len()..];
        match after.find('/') {
            Some(slash) => {
                out.push_str(REDACTED);
                rest = &after[slash..];
            }
            None => {
                out.push_str(REDACTED);
                return out;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Redacts MAC-address-like tokens, UUIDs, and `/home/<user>` segments while preserving spacing.
pub fn redact_text(input: &str) -> String {
    let scrubbed = redact_path_usernames(input);
    let mut out = String::with_capacity(scrubbed.len());
    let mut token = String::new();
    for ch in scrubbed.chars() {
        if ch.is_whitespace() {
            if !token.is_empty() {
                push_redacted_token(&token, &mut out);
                token.clear();
            }
            out.push(ch);
        } else {
            token.push(ch);
        }
    }
    if !token.is_empty() {
        push_redacted_token(&token, &mut out);
    }
    out
}

fn push_redacted_token(tok: &str, out: &mut String) {
    const PUNCT: [char; 6] = [',', ';', '(', ')', '"', '\''];
    let trimmed = tok.trim_matches(PUNCT);
    if looks_like_mac(trimmed) || looks_like_uuid(trimmed) {
        let prefix_len = tok.len() - tok.trim_start_matches(PUNCT).len();
        let suffix_len = tok.len() - tok.trim_end_matches(PUNCT).len();
        out.push_str(&tok[..prefix_len]);
        out.push_str(REDACTED);
        if suffix_len > 0 {
            out.push_str(&tok[tok.len() - suffix_len..]);
        }
    } else {
        out.push_str(tok);
    }
}

fn looks_like_mac(s: &str) -> bool {
    let parts: Vec<&str> = s.split(':').collect();
    parts.len() == 6
        && parts
            .iter()
            .all(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn looks_like_uuid(s: &str) -> bool {
    let parts: Vec<&str> = s.split('-').collect();
    let expected = [8, 4, 4, 4, 12];
    parts.len() == 5
        && parts
            .iter()
            .zip(expected.iter())
            .all(|(p, &len)| p.len() == len && p.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_home_paths_uuids_and_mac_addresses_preserving_hardware_info() {
        assert_eq!(
            redact_path_usernames("/home/alice/docs/report.json"),
            "/home/[REDACTED]/docs/report.json"
        );
        assert_eq!(
            redact_text(
                "8C78 i7-14650HX\nmac=aa:bb:cc:dd:ee:ff uuid 11111111-2222-3333-4444-555555555555"
            ),
            "8C78 i7-14650HX\nmac=aa:bb:cc:dd:ee:ff uuid [REDACTED]"
        );
        assert_eq!(
            redact_text("adapter aa:bb:cc:dd:ee:ff, at /home/bob/file"),
            "adapter [REDACTED], at /home/[REDACTED]/file"
        );
        assert_eq!(
            redact_value(Some("SN123456"), true).as_deref(),
            Some(REDACTED)
        );
        assert_eq!(
            redact_text(
                "(\"aa:bb:cc:dd:ee:ff\") (11111111-2222-3333-4444-555555555555) /home/eve/a /home/max/b RTX 4060 620.85.02 2026-12-31"
            ),
            "(\"[REDACTED]\") ([REDACTED]) /home/[REDACTED]/a /home/[REDACTED]/b RTX 4060 620.85.02 2026-12-31"
        );
    }
}
