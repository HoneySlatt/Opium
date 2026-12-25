//! The secrets taken out of a line, in the one place every line goes through.
//!
//! The crates put no secret in what they say (ADR-0078), and their tests hold them to it. This is
//! the second fence, for what they did not foresee: a service's answer quoted by a parser, a
//! library's error that names the address it asked. It knows no secret in advance: it goes by
//! where a secret stands (after `token=`, in an address's query) and by what it looks like (a long
//! run that is no word). It would rather hide too much: a long id is hidden too, but for a song's of
//! Navidrome's. One shape is known to pass, which nothing in Opium writes: a short secret beside its
//! name in a pair, as Rust prints it (`("password", "…")`).
//!
//! What is personal and no secret (a title, a folder, a device's name, the server's address) stays,
//! as the owner decided: a user reads the log before giving it (ADR-0093).

use std::ops::Range;

/// What stands where a secret stood.
const HIDDEN: &str = "<hidden>";

/// The longest a line is kept, in bytes: an answer quoted whole would push the rest out.
const LONGEST: usize = 4 * 1024;

/// How much of a line is read: past it, it is cut before it is searched for secrets.
const READ: usize = 4 * LONGEST;

/// The shortest run taken for a secret by its look alone.
const LONG: usize = 20;

/// What the name of a secret holds, in lower case.
const NAMES: [&str; 19] = [
    "token",
    "secret",
    "passw",
    "passphrase",
    "authorization",
    "cookie",
    "datadome",
    "oauth",
    "bearer",
    "signature",
    "credential",
    "client_id",
    "clientid",
    "apikey",
    "licence",
    "license",
    "challenge",
    "refresh",
    "salt",
];

/// `line` on one line, without its secrets, cut if it is long.
pub(crate) fn clean(line: &str) -> String {
    let read = if line.len() > READ {
        // Back to a word's end: a secret cut short would no longer look like one.
        let cut = &line[..line.floor_char_boundary(READ)];
        &cut[..cut.rfind(char::is_whitespace).unwrap_or(0)]
    } else {
        line
    };
    // What a service sends must not make lines of its own, nor move the terminal's cursor.
    let one: String = read
        .trim_end()
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let mut clean = without_long_runs(&without_named(&without_queries(&one)));
    if clean.len() > LONGEST || read.len() < line.len() {
        clean.truncate(clean.floor_char_boundary(LONGEST));
        clean.push_str(" […]");
    }
    clean
}

/// `text` with each of `parts`, in order and apart, replaced by [`HIDDEN`].
fn hide(text: &str, parts: &[Range<usize>]) -> String {
    let mut shown = String::with_capacity(text.len());
    let mut at = 0;
    for part in parts {
        shown.push_str(&text[at..part.start]);
        shown.push_str(HIDDEN);
        at = part.end;
    }
    shown.push_str(&text[at..]);
    shown
}

/// The runs of characters that `within` takes, as ranges of `text`.
fn runs(text: &str, within: impl Fn(char) -> bool) -> Vec<Range<usize>> {
    let mut found: Vec<Range<usize>> = Vec::new();
    for (at, c) in text.char_indices().filter(|(_, c)| within(*c)) {
        let end = at + c.len_utf8();
        match found.last_mut() {
            Some(run) if run.end == at => run.end = end,
            _ => found.push(at..end),
        }
    }
    found
}

/// What follows the name of a secret (`token=…`, `"password": "…"`, `Cookie: …`) or of a way to
/// sign in (`Bearer …`).
fn without_named(text: &str) -> String {
    let mut parts: Vec<Range<usize>> = Vec::new();
    for name in runs(text, |c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        if parts.last().is_some_and(|last| name.start < last.end) {
            continue;
        }
        let lower = text[name.clone()].to_ascii_lowercase();
        let value = if is_secrets_name(&lower) {
            value_after(text, name.end, &lower)
        } else {
            None
        };
        let value = value.or_else(|| {
            let scheme = matches!(&*lower, "bearer" | "oauth" | "basic");
            let word = word_at(
                text,
                name.end + text[name.end..].strip_prefix(' ').map(|_| 1)?,
            );
            (scheme && looks_secret(&text[word.clone()])).then_some(word)
        });
        parts.extend(value.filter(|value| !value.is_empty()));
    }
    hide(text, &parts)
}

fn is_secrets_name(lower: &str) -> bool {
    NAMES.iter().any(|name| lower.contains(name))
        || matches!(lower, "key" | "sig" | "pssh")
        || lower.ends_with("_key")
        || lower.ends_with("-key")
}

/// The value given to the secret named `lower`, whose name ends at `at`; none when nothing is, or
/// when what follows is only a sentence going on (`the token: no space left`).
fn value_after(text: &str, at: usize, lower: &str) -> Option<Range<usize>> {
    let rest = text[at..]
        .trim_start_matches(['\\', '"', '\''])
        .trim_start();
    let given = rest.strip_prefix('=');
    let told = rest.strip_prefix(':').filter(|rest| !rest.starts_with(':'));
    let after = given.or(told)?;
    let value = unwrapped(after.trim_start());
    let start = text.len() - value.len();

    let quoted = value.trim_start_matches('\\');
    let slashes = value.len() - quoted.len();
    if let Some(quote) = quoted.chars().next().filter(|c| matches!(c, '"' | '\'')) {
        let start = start + slashes + 1;
        return Some(start..closing(text, start, quote, slashes));
    }
    if value.starts_with(['[', '{']) {
        // Bytes, or an object whose own names tell its secrets.
        let bytes = value.starts_with('[');
        let end = value.find(']').map_or(text.len(), |end| start + end + 1);
        return bytes.then_some(start..end);
    }
    let word = word_at(text, start);
    if lower.contains("cookie") || lower.contains("authorization") {
        // A header's: several words.
        let line = text[start..].split_whitespace();
        let secret = |word: &str| word.contains('=') || looks_secret(word);
        return line.into_iter().any(secret).then_some(start..text.len());
    }
    // A password may be a plain word.
    let password = lower.contains("passw") || lower.contains("passphrase");
    let next_to_it = given.is_some() || password || after.len() == value.len();
    (next_to_it || looks_secret(&text[word.clone()])).then_some(word)
}

/// `value` out of the types it is shown in: `Some(`, `Password(`.
fn unwrapped(value: &str) -> &str {
    let name = value
        .find(|c: char| !c.is_ascii_alphanumeric())
        .unwrap_or(value.len());
    match value[name..].strip_prefix('(') {
        Some(inside) if value.starts_with(|c: char| c.is_ascii_uppercase()) => unwrapped(inside),
        _ => value,
    }
}

/// Where the string opened by `quote`, after `slashes` backslashes, and starting at `start` ends:
/// before the same quote after as many, or at the text's end.
fn closing(text: &str, start: usize, quote: char, slashes: usize) -> usize {
    let mut before = 0;
    for (at, c) in text[start..].char_indices() {
        match c {
            '\\' => before += 1,
            c if c == quote && before == slashes => return start + at - slashes,
            _ => before = 0,
        }
    }
    text.len()
}

/// The word that starts at `at`, up to what ends a value.
fn word_at(text: &str, at: usize) -> Range<usize> {
    let ends =
        |c: char| c.is_whitespace() || matches!(c, '&' | ',' | ';' | ')' | '}' | ']' | '"' | '\'');
    let rest = &text[at..];
    at..at + rest.find(ends).unwrap_or(rest.len())
}

/// Whether a word after a secret's name is that secret, rather than the sentence going on.
fn looks_secret(word: &str) -> bool {
    word.len() >= LONG || word.contains(|c: char| c.is_ascii_digit())
}

/// The addresses' queries, which are signed or say what was searched, and the user and password an
/// address may hold.
fn without_queries(text: &str) -> String {
    let within = |c: char| {
        !c.is_whitespace() && !matches!(c, '"' | '\'' | '`' | '<' | '>' | '{' | '}' | '\\')
    };
    let mut parts = Vec::new();
    for run in runs(text, within) {
        let piece = &text[run.clone()];
        let host = piece.find("://").map(|at| at + 3);
        let mut from = 0;
        if let Some(host) = host
            && let Some(at) = piece.rfind('@').filter(|at| *at >= host)
        {
            if piece[host..at].contains(['?', '#']) {
                // The end of a password, or a query's: no telling which.
                parts.push(run.start + host..run.end);
                continue;
            }
            // To the last `@`, as a password may hold any character.
            parts.push(run.start + host..run.start + at);
            from = at;
        }
        let asked = piece[from..].find(['?', '#']).map(|at| from + at + 1);
        let Some(asked) = asked else { continue };
        let query = piece[asked..].trim_end_matches([':', ';', ',', '.', ')']);
        if !query.is_empty() && (host.is_some() || query.contains('=')) {
            let start = run.start + asked;
            parts.push(start..start + query.len());
        }
    }
    hide(text, &parts)
}

/// The long runs that are no words: tokens, keys, signatures, and ids that look like them.
fn without_long_runs(text: &str) -> String {
    let within = |c: char| c.is_ascii_alphanumeric() || "_+=%~-/.".contains(c);
    let mut parts = Vec::new();
    for run in runs(text, within) {
        let piece = &text[run.clone()];
        if is_navidrome_id(&text[..run.start], piece) {
            continue;
        }
        let segments = runs(piece, |c| c != '/' && c != '.');
        let secret =
            |segment: &Range<usize>| segment.len() >= LONG && !is_words(&piece[segment.clone()]);
        // A path's folders and file are judged one by one, and the rest of it stays; standard
        // base64 holds `/` too, and `+` or `=`, which few paths do.
        let path = piece.starts_with(['/', '~', '.']) && !piece.contains(['+', '=']);
        if path {
            let here = |s: Range<usize>| run.start + s.start..run.start + s.end;
            parts.extend(segments.into_iter().filter(secret).map(here));
        } else if segments.iter().any(secret) || (piece.len() >= 2 * LONG && !is_words(piece)) {
            parts.push(run);
        }
    }
    hide(text, &parts)
}

/// Whether `run`, after `before`, is the id of a song or a list as Opium writes it
/// (`Navidrome:4tZrNPnFM2xqvfYQGzXPKB`): it looks like a secret, and it is all that names the song.
fn is_navidrome_id(before: &str, run: &str) -> bool {
    before.ends_with("Navidrome:")
        && run.len() <= 36
        && run.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// Whether `run` is made of words, short numbers and short codes: `playlist-artwork`,
/// `2026-12-25T01`, `mp4a`, `Caf%C3%A9`.
fn is_words(run: &str) -> bool {
    let mut words = run;
    let mut word = String::new();
    while let Some(c) = words.chars().next() {
        let escape = c == '%' && words.len() >= 3 && words.as_bytes()[1..3].is_ascii();
        words = &words[if escape { 3 } else { c.len_utf8() }..];
        if c.is_ascii_alphanumeric() {
            word.push(c);
        } else if !is_word(&word) {
            return false;
        } else {
            word.clear();
        }
    }
    is_word(&word)
}

fn is_word(word: &str) -> bool {
    let letters = word.len() <= LONG && word.bytes().all(|b| b.is_ascii_alphabetic());
    let tail = word.get(1..).unwrap_or_default();
    let one_case = tail.bytes().all(|b| b.is_ascii_lowercase())
        || word.bytes().all(|b| b.is_ascii_uppercase());
    word.len() <= 4 || (letters && one_case) || in_camel_case(word)
}

/// `IllegalStateException`: words of two letters or more, each with its capital, most of them longer.
fn in_camel_case(name: &str) -> bool {
    let starts: Vec<usize> = name
        .char_indices()
        .filter(|(_, c)| c.is_ascii_uppercase())
        .map(|(at, _)| at)
        .collect();
    let ends = starts.iter().skip(1).copied().chain([name.len()]);
    let parts: Vec<usize> = starts
        .iter()
        .zip(ends)
        .map(|(from, to)| to - from)
        .collect();
    name.bytes().all(|b| b.is_ascii_alphabetic())
        && starts.first() == Some(&0)
        && parts.iter().all(|len| (2..=LONG).contains(len))
        && parts.iter().sum::<usize>() >= 5 * parts.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made up, each of the shape of what Opium holds.
    const DEVELOPER: &str = "eyJhbGciOiJFUzI1NiIsImtpZCI6Ik1BREVVUCJ9.eyJpc3MiOiJNQURFVVAiLCJleHAiOjF9.c2lnbmF0dXJlLW1hZGUtdXA_x-9";
    const USER: &str = "0.Ajk3/bQ+x7Zp0dKf2/9vLq8+Rw1/Tt5yUu3iOo7p/aSdFgHjK==";
    const OAUTH: &str = "2-294371-123456789-AbCdEfGhIjKlMn";
    const CLIENT: &str = "a3e059563d7fd3372b49b37f00a00bcf";
    const HEX: &str = "26719a1196d2a940705a59634eb18eab";
    const PASSWORD: &str = "hunter2";

    #[test]
    fn a_secret_is_hidden_wherever_it_stands() {
        for secret in [DEVELOPER, USER, OAUTH, CLIENT, HEX] {
            for line in [
                format!("refused: {secret}"),
                format!("({secret})"),
                format!("[{secret}, 3]"),
                format!("invalid type: string \"{secret}\", expected a map"),
                format!("Authorization: OAuth {secret}"),
                format!("bearer {secret} refused"),
                format!("media-user-token={secret}; path=/"),
                format!(r#"{{"access_token":"{secret}","expires_in":3599}}"#),
                format!(r#"{{\"license\":\"{secret}\"}}"#),
                format!("Tokens {{ oauth: \"{secret}\", refresh: Some(\"{secret}\") }}"),
                format!("https://api.example.org/a?x=1&sig={secret}: timed out"),
                format!("https://api.example.org/{secret}/a.mp4 timed out"),
                format!("https://me:{secret}@example.org/"),
                format!("/rest/ping.view?u=me&t={secret}&s=1"),
            ] {
                let said = clean(&line);
                assert!(said.contains(HIDDEN), "{said}");
                for part in secret.split(['.', '/']).filter(|part| part.len() > 4) {
                    assert!(!said.contains(part), "{line}\n{said}");
                }
            }
        }
    }

    #[test]
    fn a_short_password_is_hidden_where_it_is_named() {
        for line in [
            format!("password={PASSWORD}"),
            format!("password: {PASSWORD}"),
            format!("Credentials {{ user: \"me\", password: \"{PASSWORD}\" }}"),
            format!(r#"{{"username":"me","password":"{PASSWORD}"}}"#),
            format!(r#"{{\"password\": \"{PASSWORD}\"}}"#),
            format!("https://me:{PASSWORD}@music.example.org/rest"),
            format!("https://me:a/b?{PASSWORD}#c@music.example.org"),
            format!("Cookie: datadome={PASSWORD}; other=1"),
            "password: letmein".to_owned(),
            "passphrase=\"letmein\"".to_owned(),
            "password: Password(\"letmein\")".to_owned(),
            "password: Some(Password(letmein))".to_owned(),
            "Set-Cookie: letmein=1; two=2".to_owned(),
            "password: \"two words\"".to_owned(),
            r#"password: "a \"quoted\" word""#.to_owned(),
        ] {
            let said = clean(&line);
            for never in [PASSWORD, "letmein", "two", "quoted", "a/b"] {
                assert!(!said.contains(never), "{said}");
            }
        }
    }

    #[test]
    fn what_was_searched_and_what_signs_an_address_go_and_the_rest_stays() {
        for (line, said) in [
            (
                "/v1/catalog/fr/search?term=words+of+mine&limit=25: HTTP 500",
                "/v1/catalog/fr/search?<hidden>: HTTP 500",
            ),
            (
                "error for url (https://a.b.org/x.m3u8?a#b)",
                "error for url (https://a.b.org/x.m3u8?<hidden>)",
            ),
            ("https://a.b.org/x#frag", "https://a.b.org/x#<hidden>"),
            (
                r#"{"a":"https://a.org/?x=1","b":"https://b.org/?y"}"#,
                r#"{"a":"https://a.org/?<hidden>","b":"https://b.org/?<hidden>"}"#,
            ),
        ] {
            assert_eq!(clean(line), said);
        }
    }

    /// Whatever its shape: the name alone tells.
    #[test]
    fn each_name_of_a_secret_hides_what_it_is_given() {
        for name in NAMES
            .into_iter()
            .chain(["key", "sig", "pssh", "aes_key", "x-key"])
        {
            for line in [
                format!("{name}=ab1"),
                format!("{name}: \"ab1\""),
                format!("{name}: Some(\"ab1\")"),
                format!("{name}: [171, 16, 9]"),
            ] {
                let said = clean(&line);
                assert!(!said.contains("ab1") && !said.contains("16"), "{said}");
                assert!(said.contains(name) && said.contains(HIDDEN), "{said}");
            }
        }
        for way in ["Bearer", "OAuth", "Basic", "basic"] {
            assert_eq!(
                clean(&format!("sent {way} ab1 once")),
                format!("sent {way} {HIDDEN} once")
            );
        }
        assert_eq!(
            clean("Basic English, bearer of news"),
            "Basic English, bearer of news"
        );
    }

    #[test]
    fn a_query_goes_whole_when_it_opens_on_a_secret() {
        for (line, said) in [
            (
                format!(
                    "https://a.org/search?client_id={CLIENT}&q=words+of+mine&limit=20: timed out"
                ),
                "https://a.org/search?<hidden>: timed out",
            ),
            (
                format!("https://a.org/rest/x?u=me@host.org&t={HEX}&s=ab1&p={PASSWORD}"),
                "https://<hidden>",
            ),
            (
                format!("/rest/ping.view?token={HEX}&s=ab1&p={PASSWORD}"),
                "/rest/ping.view?<hidden>",
            ),
        ] {
            assert_eq!(clean(&line), said);
        }
    }

    /// What the phone says of an error it did not foresee: its message may quote a sign-in.
    #[test]
    fn an_exceptions_name_stays_and_a_token_of_two_cases_goes() {
        for name in [
            "IllegalStateException",
            "UnrecoverableKeyException",
            "KeyPermanentlyInvalidatedException",
            "SocketTimeoutException",
            "ForegroundServiceStartNotAllowedException",
        ] {
            let line = format!("APPLE_MUSIC: couldn't sign in ({name})");
            assert_eq!(clean(&line), line);
        }
        for token in [
            "AbCdEfGhIjKlMnOpQrStUv",
            "qWertyUiopAsdfGhjklZx",
            "HTTPSConnectionRefusedX",
        ] {
            assert_eq!(clean(token), HIDDEN);
        }
    }

    /// The one long run that stays.
    #[test]
    fn only_an_id_right_after_navidromes_name_stays() {
        for line in [
            format!("Navidrome: {CLIENT}"),
            format!("SoundCloud:{CLIENT}"),
            format!("Navidrome:{CLIENT}{CLIENT}"),
            "Navidrome:bQ+x7Zp0dKf29vLq8+Rw1==".to_owned(),
        ] {
            let said = clean(&line);
            assert!(said.ends_with(HIDDEN), "{line}: {said}");
        }
    }

    /// A folder or a file that looks like a secret goes, and the path that leads to it stays.
    #[test]
    fn a_path_loses_only_the_parts_that_look_like_secrets() {
        assert_eq!(
            clean(&format!("/home/me/.cache/opium/{HEX}/cover.jpg: gone")),
            "/home/me/.cache/opium/<hidden>/cover.jpg: gone"
        );
    }

    /// What Opium says, and what the owner wants kept.
    #[test]
    fn a_line_without_a_secret_stays_as_it_is() {
        for line in [
            "2026-12-25T01:49:07.123456Z  INFO logging: Opium 0.1.0 starts, on Linux",
            "2026-12-25T01:49:07.123456Z  WARN opium_core::kept: /home/me/.config/opium/shared.json doesn't read: put aside as /home/me/.config/opium/shared.json.bad.1",
            "network error: Nothing answered at http://192.168.1.5:4533: check the address, and that the server is on",
            "unexpected response: licence: HTTP 429 Too Many Requests kind=\"rate limited\"",
            "couldn't keep the renewed token: No space left on device (os error 28)",
            "couldn't keep the cookie: Permission denied",
            "“Déjà vu? Again” by Édith Piaf, at #3: is it gone?",
            "/music/Boards of Canada/Music_Has_the_Right_to_Children/01-Wildlife_Analysis.flac: gone",
            "file:///music/Caf%C3%A9%20del%20Mar%20Volumen%20Uno/x.flac",
            "a paired device, 26719a1196d2a940, speaks Connect 3 and this one 2",
            "Songs of i.uUZAkT3 and pl.u-8aAVZAVuLdq8D",
            "offline: Navidrome:4tZrNPnFM2xqvfYQGzXPKB: network error",
            "Navidrome:c4ca4238a0b923820dcc509a6f75849b: gone",
        ] {
            assert_eq!(clean(line), line);
        }
    }

    #[test]
    fn a_line_stays_one_line_of_bounded_length() {
        assert_eq!(clean("one\ntwo\r\n\x1b[31mred\n"), "one two   [31mred");
        assert_eq!(clean(""), "");
        let long = "wörd ".repeat(100_000);
        let said = clean(&long);
        assert!(said.len() <= LONGEST + 10 && said.ends_with("[…]"));
        // A secret at every place the cut may fall.
        for shift in 0..CLIENT.len() * 2 {
            for bound in [READ, LONGEST] {
                let words = " ".repeat(bound - CLIENT.len() - shift);
                let said = clean(&format!("{words}{CLIENT} {}", "x ".repeat(READ)));
                assert!(!said.contains(&CLIENT[..12]), "{shift}");
            }
        }
        // Cut in two by the first bound, behind a query that is taken away: within the second.
        for shift in 1..CLIENT.len() {
            let query = format!("https://a.org/?{} ", "a".repeat(READ - shift - 16));
            assert_eq!(query.len(), READ - shift);
            let said = clean(&format!("{query}{CLIENT} {}", "x ".repeat(READ)));
            assert!(shift < 4 || !said.contains(&CLIENT[..4]), "{shift}: {said}");
        }
        assert!(!clean(&CLIENT.repeat(READ)).contains(&CLIENT[..8]));
    }

    /// Any text at all is cleaned without a panic, and a token in the middle of it goes.
    #[test]
    fn no_text_breaks_it() {
        let pieces = [
            "token", "=", ":", "\"", "\\", "'", "?", "#", "@", "://", "/", "%", "%é", "é", " ",
            "Some(", "[", "{", "}", "]", "cookie", "Bearer ", "key", "~", ".", "+", "\n", "a1",
            "…", "&",
        ];
        let mut seed = 1_u64;
        let mut next = |bound: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % bound as u64) as usize
        };
        for _ in 0..20_000 {
            let mut text =
                |n: usize| -> String { (0..n).map(|_| pieces[next(pieces.len())]).collect() };
            let (before, after) = (text(8), text(8));
            let line = format!("{before} {CLIENT} {after}");
            let said = clean(&line);
            assert!(!said.contains(CLIENT), "{line}\n{said}");
        }
    }
}
