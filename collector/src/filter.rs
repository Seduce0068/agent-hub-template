use std::path::Path;

const SENSITIVE_SEGMENTS: &[&str] = &[
    "profile",
    "secrets",
    "secret",
    "tokens",
    "credentials",
    ".ssh",
    "private",
    "tier2",
];

const SENSITIVE_SUFFIXES: &[&str] = &[".env", ".key", ".pem", ".crt", ".p12", ".pfx"];

/// コンポーネント名に部分一致したら機密とみなす断片
/// （`secrets.txt` / `tokens.ndjson` / `credentials.yaml` 等を取りこぼさない）。
const SENSITIVE_NAME_PARTS: &[&str] = &["secret", "credential", "token"];

/// 拡張子に依存しない鍵ファイル名。
const SENSITIVE_FILENAMES: &[&str] = &["id_rsa", "id_ed25519", "id_ecdsa", "id_dsa", ".netrc"];

const SYSTEMD_UNIT_SUFFIXES: &[&str] = &[
    ".service",
    ".timer",
    ".socket",
    ".scope",
    ".target",
    ".mount",
    ".automount",
    ".swap",
    ".path",
    ".slice",
    ".device",
];

const SK_KEY_PREFIXES: &[&str] = &["proj-", "ant-", "svcacct-", "admin-", "live-", "test-"];

fn is_token_boundary(text: &str, idx: usize) -> bool {
    if idx == 0 {
        return true;
    }
    let prev = text.as_bytes()[idx - 1];
    !(prev.is_ascii_alphanumeric() || matches!(prev, b'_' | b'-'))
}

/// `sk-` は識別子内の部分一致（`task-list` 等）を避け、語境界かつ鍵形式のときだけ検知する。
fn contains_sk_key(text: &str) -> bool {
    let mut search_from = 0;
    while let Some(rel) = text[search_from..].find("sk-") {
        let idx = search_from + rel;
        if is_token_boundary(text, idx) {
            let rest = &text[idx + 3..];
            let token_len = rest
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
                .count();
            if SK_KEY_PREFIXES
                .iter()
                .any(|prefix| rest.starts_with(prefix))
                && token_len >= 16
            {
                return true;
            }
            let alnum_len = rest
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric())
                .count();
            if alnum_len >= 20 {
                return true;
            }
        }
        search_from = idx + 3;
    }
    false
}

/// 読み取り・書き込み対象から除外すべきパスかどうか。
pub fn is_sensitive_path(path: &Path) -> bool {
    path.components().any(|component| {
        let name = component.as_os_str().to_string_lossy().to_lowercase();
        SENSITIVE_SEGMENTS.contains(&name.as_str())
            || SENSITIVE_SUFFIXES
                .iter()
                .any(|suffix| name.ends_with(suffix))
            || name.starts_with(".env")
            || SENSITIVE_NAME_PARTS.iter().any(|part| name.contains(part))
            || SENSITIVE_FILENAMES.contains(&name.as_str())
    })
}

/// ラベル付き資格情報の検出マーカー（小文字化し、区切り直前の引用符を除いた本文に対して検査する）。
/// `:` と `=` の両方の区切り、`-` / `_` の両表記を対象にする。
const SENSITIVE_MARKERS: &[&str] = &[
    "bearer ",
    "bearer\t",
    "authorization:",
    "authorization=",
    "proxy-authorization:",
    "proxy-authorization=",
    "token=",
    "token:",
    "api_key",
    "api-key",
    "apikey",
    "x-api-key",
    "password=",
    "password:",
    "passwd=",
    "passwd:",
    "client_secret",
    "client-secret",
    "secret=",
    "secret:",
    "-----begin ",
];

/// Hub・ログへ出してはいけない文字列を含むかどうか。
pub fn contains_sensitive_text(text: &str) -> bool {
    // `{"token": "..."}` / `{'password': '...'}` のような JSON・dict 形式も
    // 同じマーカーで照合できるよう、区切り（`:` / `=`）直前の引用符だけを除く。
    // `HTTPS Bearer"` のような通常の引用は残し、過検出を避ける。
    let lower = text.to_lowercase();
    let mut probe = String::with_capacity(lower.len());
    let mut chars = lower.chars().peekable();
    while let Some(c) = chars.next() {
        if matches!(c, '"' | '\'') && matches!(chars.peek().copied(), Some(':' | '=')) {
            continue;
        }
        probe.push(c);
    }
    if SENSITIVE_MARKERS
        .iter()
        .any(|marker| probe.contains(marker))
    {
        return true;
    }
    if [
        "ghp_",
        "gho_",
        "ghu_",
        "ghs_",
        "ghr_",
        "github_pat_",
        "AKIA",
        "AIza",
        "xoxb-",
        "xoxp-",
    ]
    .iter()
    .any(|prefix| text.contains(prefix))
    {
        return true;
    }
    if contains_sk_key(text) {
        return true;
    }
    if text.contains("/home/")
        || text.contains("/Users/")
        || lower.contains("c:\\users\\")
        || lower.contains("c:/users/")
    {
        return true;
    }
    looks_like_email(text) || contains_private_ipv4(text)
}

fn is_systemd_unit_char(c: char, allow_dot: bool) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ':' | '\\') || (allow_dot && c == '.')
}

/// `name@instance.<unit_type>` 形式の厳密な systemd テンプレートユニット名のみ許容する。
/// 複数 `@` やインスタンス部のドット（例: `alice@mail.example.service`）はメール様文字列として拒否する。
fn is_systemd_unit_token(token: &str) -> bool {
    let Some((prefix, rest)) = token.split_once('@') else {
        return false;
    };
    if prefix.is_empty() || rest.contains('@') {
        return false;
    }
    let lower_rest = rest.to_ascii_lowercase();
    let Some(suffix) = SYSTEMD_UNIT_SUFFIXES
        .iter()
        .find(|suffix| lower_rest.ends_with(*suffix))
    else {
        return false;
    };
    let instance = &rest[..rest.len() - suffix.len()];
    prefix.chars().all(|c| is_systemd_unit_char(c, true))
        && instance.chars().all(|c| is_systemd_unit_char(c, false))
}

fn looks_like_email(text: &str) -> bool {
    for raw in text.split(|c: char| c.is_whitespace() || c == '"' || c == '\'') {
        let word = raw
            .trim_start_matches(['(', '[', '<'])
            .trim_end_matches(['.', ',', ';', ':', ')', ']', '>']);
        if let Some(at) = word.find('@') {
            let (local, domain) = word.split_at(at);
            let domain = &domain[1..];
            if !local.is_empty()
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
                && !is_systemd_unit_token(word)
            {
                return true;
            }
        }
    }
    false
}

/// RFC 1918 (`10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`) および
/// CGNAT / RFC 6598 (`100.64.0.0/10`) のプライベート IPv4 を検知する。
fn contains_private_ipv4(text: &str) -> bool {
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0;

    while i < len {
        if !bytes[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        while i < len && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
            i += 1;
        }
        let end = i;

        let prev_is_alnum = start > 0 && bytes[start - 1].is_ascii_alphanumeric();
        let next_is_alnum = end < len && bytes[end].is_ascii_alphanumeric();
        if prev_is_alnum || next_is_alnum {
            continue;
        }

        let token = text[start..end].trim_end_matches('.');
        if is_private_ipv4(token) {
            return true;
        }
    }
    false
}

fn is_private_ipv4(token: &str) -> bool {
    let mut parts = token.split('.');
    let Some(a) = parts.next().and_then(parse_ipv4_octet) else {
        return false;
    };
    let Some(b) = parts.next().and_then(parse_ipv4_octet) else {
        return false;
    };
    let Some(_) = parts.next().and_then(parse_ipv4_octet) else {
        return false;
    };
    let Some(_) = parts.next().and_then(parse_ipv4_octet) else {
        return false;
    };
    if parts.next().is_some() {
        return false;
    }

    a == 10
        || (a == 172 && (16..=31).contains(&b))
        || (a == 192 && b == 168)
        || (a == 100 && (64..=127).contains(&b))
}

fn parse_ipv4_octet(part: &str) -> Option<u8> {
    if part.is_empty() || part.len() > 3 || (part.len() > 1 && part.starts_with('0')) {
        return None;
    }
    part.parse::<u8>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn rejects_profile_and_secret_paths() {
        for path in [
            "/home/user/.agents/profile/memo.md",
            "/home/user/.config/app/.env",
            "/home/user/secrets/key.txt",
            "/home/user/.ssh/id_ed25519",
            "/home/user/agent-hub/memory/tier2/memo.md",
        ] {
            assert!(is_sensitive_path(&PathBuf::from(path)), "{path}");
        }
    }

    #[test]
    fn accepts_normal_paths() {
        for path in [
            "/home/user/agent-hub/state/current.json",
            "/home/user/.agents/AGENTS.md",
            "/home/user/.config/opencode/AGENTS.md",
        ] {
            assert!(!is_sensitive_path(&PathBuf::from(path)), "{path}");
        }
    }

    #[test]
    fn rejects_sensitive_text() {
        for text in [
            "Authorization: Bearer abc",
            "api_key=123",
            "mail me at someone@example.com",
            "contact: someone@example.com,",
            "user@sub.service.example.com",
            "alice@mail.example.service",
            "a@b@c.service",
            "path /home/user/agent-hub",
        ] {
            assert!(contains_sensitive_text(text), "{text}");
        }
    }

    #[test]
    fn accepts_systemd_template_units_with_at_sign() {
        for text in [
            "foo@bar.service",
            "- user@1000.service",
            "\"docker-volume@1.timer\",",
            "container@app.socket",
            "session@0.scope",
            "org.freedesktop.foo@1.service",
            "dev-disk@uuid.automount",
            "media@backup.mount",
            "swap@0.swap",
            "block@nvme0.device",
            "(user@1000.service)",
            "<foo@bar.service>",
            "restarted user@1000.service.",
        ] {
            assert!(!contains_sensitive_text(text), "must accept unit: {text}");
        }
    }

    #[test]
    fn rejects_rfc1918_and_cgnat_private_ipv4() {
        for text in [
            "10.0.0.1",
            "host=10.255.255.254:8080",
            "http://172.16.0.1/status",
            "peer 172.31.255.254.",
            "lan (192.168.1.10)",
            "tailscale 100.64.0.1",
            "node=100.127.255.254",
        ] {
            assert!(contains_sensitive_text(text), "must reject: {text}");
        }
    }

    #[test]
    fn accepts_public_ipv4_loopback_and_versions() {
        for text in [
            "dsh=active repos=4 dirty=0 failed=0",
            "forward_auth 127.0.0.1:14181",
            "dns 1.1.1.1 and 8.8.8.8",
            "boundary 172.15.255.255 and 172.32.0.1",
            "cgnat boundary 100.63.255.255 and 100.128.0.1",
            "version v10.0.0.1 and 10.0.1 and 192.168.1",
            "invalid octet 10.0.0.256 or 192.168.01.1 or 10.0.0.1.2",
            "schema_version: 1.0.0, dsh 0.2.3-alpha.3",
        ] {
            assert!(!contains_sensitive_text(text), "must accept: {text}");
        }
    }

    #[test]
    fn rejects_sensitive_path_variants() {
        for path in [
            "/home/user/docs/secrets.txt",
            "/home/user/.config/app/.env.local",
            "/home/user/.config/app/.env.production",
            "/home/user/data/tokens.ndjson",
            "/home/user/config/credentials.yaml",
            "/home/user/.ssh/id_rsa",
            "/home/user/.netrc",
        ] {
            assert!(is_sensitive_path(&PathBuf::from(path)), "{path}");
        }
    }

    #[test]
    fn rejects_sensitive_text_label_variants() {
        for text in [
            "X-Api-Key: abc123",
            "token: abc123",
            "client_secret=abc123",
            "password: abc123",
            "-----BEGIN OPENSSH PRIVATE KEY-----",
            "ghp_exampletokenvalue",
            "gho_exampletokenvalue",
            "AIzaSyExampleKeyValue",
            "xoxb-1234567890",
            "Authorization: Bearer\tabc123",
            r"C:\Users\alice\project",
            r"c:\users\alice\project",
            "C:/Users/alice/project",
            "ghr_exampleRefreshTokenValue",
        ] {
            assert!(contains_sensitive_text(text), "{text}");
        }
    }

    #[test]
    fn rejects_sensitive_text_json_labels() {
        for text in [
            r#"{"token": "abc123"}"#,
            r#"{"password": "placeholder"}"#,
            r#"{"secret": "abc"}"#,
            r#"{"api_key": "abc123"}"#,
            r#"{"Authorization": "Bearer abc123"}"#,
            r#"{'client_secret': 'abc123'}"#,
        ] {
            assert!(contains_sensitive_text(text), "must reject: {text}");
        }
    }

    #[test]
    fn accepts_plain_json_summaries() {
        for text in [
            r#"{"status": "ok", "repos": 4}"#,
            r#"{"message": "token bucket refilled"}"#,
            r#"{"name": "secret santa"}"#,
            r#"gemini: "Native Pc Bridge MCP / HTTPS Bearer" { style.border-radius: 10 }"#,
        ] {
            assert!(!contains_sensitive_text(text), "must accept: {text}");
        }
    }

    #[test]
    fn accepts_plain_summary() {
        assert!(!contains_sensitive_text(
            "dsh=active repos=4 dirty=0 failed=0"
        ));
    }

    #[test]
    fn accepts_sk_substrings_in_identifiers() {
        for text in [
            "task-list",
            "disk-usage",
            "risk-free",
            "flask-app",
            "gpui-task-manager",
            "task-list-service-extended",
            "disk-usage-monitoring-service",
            "gpui-task-manager-extended-service",
        ] {
            assert!(
                !contains_sensitive_text(text),
                "must accept identifier: {text}"
            );
        }
    }

    #[test]
    fn rejects_sk_keys_at_word_boundary() {
        for text in [
            "sk-proj-ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789",
            "sk-ant-api03-ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789",
            "key=sk-ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789",
            "\"sk-abcdefghijklmnopqrstuvwx\"",
        ] {
            assert!(contains_sensitive_text(text), "must reject key: {text}");
        }
    }
}
