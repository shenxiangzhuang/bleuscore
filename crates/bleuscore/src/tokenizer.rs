const CLS_NORMAL: u8 = 0;
const CLS_DIGIT: u8 = 1;
const CLS_ASCII_WS: u8 = 2;
const CLS_RULE1: u8 = 3;
const CLS_DOT_COMMA: u8 = 4;
const CLS_DASH: u8 = 5;
const CLS_NON_ASCII: u8 = 6;

const fn build_char_class_table() -> [u8; 256] {
    let mut table = [CLS_NORMAL; 256];
    let mut i = 0usize;
    while i < 256 {
        let b = i as u8;
        table[i] = if b >= 0x80 {
            CLS_NON_ASCII
        } else if b.is_ascii_digit() {
            CLS_DIGIT
        } else if matches!(b, b' ' | 0x09..=0x0D | 0x1C..=0x1F) {
            CLS_ASCII_WS
        } else if b == b'.' || b == b',' {
            CLS_DOT_COMMA
        } else if b == b'-' {
            CLS_DASH
        } else if matches!(
            b,
            0x21..=0x26 | 0x28..=0x2B | 0x2F | 0x3A..=0x40 | 0x5B..=0x60 | 0x7B..=0x7E
        ) {
            CLS_RULE1
        } else {
            CLS_NORMAL
        };
        i += 1;
    }
    table
}

static CHAR_CLASS: [u8; 256] = build_char_class_table();

#[inline]
fn scan_tokens<'a, const PAD: bool, const DECODE_ENTITIES: bool, const CHECK_BAIL: bool>(
    s: &'a str,
    mut emit: impl FnMut(&'a str) -> bool,
) -> bool {
    macro_rules! emit_or_stop {
        ($tok:expr) => {
            if !emit($tok) {
                return false;
            }
        };
    }

    let bytes = s.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut tok_start = usize::MAX;
    let mut prev_consumed_by_r2 = false;

    while i < len {
        let b = bytes[i];
        let cls = CHAR_CLASS[b as usize];

        if cls <= CLS_DIGIT {
            if tok_start == usize::MAX {
                tok_start = i;
            }
            prev_consumed_by_r2 = false;
            i += 1;
            while i + 8 <= len {
                let w = u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
                let not_lower = (w
                    | w.wrapping_add(0x0505_0505_0505_0505)
                    | !w.wrapping_add(0x1f1f_1f1f_1f1f_1f1f))
                    & 0x8080_8080_8080_8080;
                if not_lower == 0 {
                    i += 8;
                    continue;
                }
                i += (not_lower.trailing_zeros() >> 3) as usize;
                break;
            }
            while i < len && CHAR_CLASS[bytes[i] as usize] <= CLS_DIGIT {
                i += 1;
            }
            if i < len && bytes[i] == b' ' {
                emit_or_stop!(&s[tok_start..i]);
                tok_start = usize::MAX;
                i += 1;
                while i < len && bytes[i] == b' ' {
                    i += 1;
                }
            }
            continue;
        }

        match cls {
            CLS_ASCII_WS => {
                if CHECK_BAIL && b == b'\n' && i > 0 && bytes[i - 1] == b'-' {
                    return false;
                }
                if tok_start != usize::MAX {
                    emit_or_stop!(&s[tok_start..i]);
                    tok_start = usize::MAX;
                }
                prev_consumed_by_r2 = false;
                i += 1;
            }
            CLS_RULE1 => {
                if CHECK_BAIL && b == b'<' && bytes[i..].starts_with(b"<skipped>") {
                    return false;
                }
                if tok_start != usize::MAX {
                    emit_or_stop!(&s[tok_start..i]);
                    tok_start = usize::MAX;
                }
                prev_consumed_by_r2 = false;
                if DECODE_ENTITIES && b == b'&' {
                    let rem = &bytes[i..];
                    if rem.starts_with(b"&quot;") {
                        emit_or_stop!("\"");
                        i += 6;
                        continue;
                    }
                    if rem.starts_with(b"&amp;") {
                        let after = &rem[5..];
                        if after.starts_with(b"lt;") {
                            emit_or_stop!("<");
                            i += 8;
                            continue;
                        }
                        if after.starts_with(b"gt;") {
                            emit_or_stop!(">");
                            i += 8;
                            continue;
                        }
                        emit_or_stop!("&");
                        i += 5;
                        continue;
                    }
                    if rem.starts_with(b"&lt;") {
                        emit_or_stop!("<");
                        i += 4;
                        continue;
                    }
                    if rem.starts_with(b"&gt;") {
                        emit_or_stop!(">");
                        i += 4;
                        continue;
                    }
                }
                emit_or_stop!(&s[i..i + 1]);
                i += 1;
            }
            CLS_DOT_COMMA => {
                let prev_non_digit = if i == 0 {
                    PAD
                } else {
                    !bytes[i - 1].is_ascii_digit()
                };
                let split = if prev_non_digit && !prev_consumed_by_r2 {
                    prev_consumed_by_r2 = true;
                    true
                } else {
                    prev_consumed_by_r2 = false;
                    if i + 1 == len {
                        PAD
                    } else {
                        !bytes[i + 1].is_ascii_digit()
                    }
                };
                if split {
                    if tok_start != usize::MAX {
                        emit_or_stop!(&s[tok_start..i]);
                        tok_start = usize::MAX;
                    }
                    emit_or_stop!(&s[i..i + 1]);
                } else if tok_start == usize::MAX {
                    tok_start = i;
                }
                i += 1;
            }
            CLS_DASH => {
                prev_consumed_by_r2 = false;
                if i > 0 && bytes[i - 1].is_ascii_digit() {
                    if tok_start != usize::MAX {
                        emit_or_stop!(&s[tok_start..i]);
                        tok_start = usize::MAX;
                    }
                    emit_or_stop!(&s[i..i + 1]);
                } else if tok_start == usize::MAX {
                    tok_start = i;
                }
                i += 1;
            }
            _ => {
                let ch = s[i..].chars().next().unwrap();
                let ch_len = ch.len_utf8();
                prev_consumed_by_r2 = false;
                if ch.is_whitespace() {
                    if tok_start != usize::MAX {
                        emit_or_stop!(&s[tok_start..i]);
                        tok_start = usize::MAX;
                    }
                } else if tok_start == usize::MAX {
                    tok_start = i;
                }
                i += ch_len;
            }
        }
    }

    if tok_start != usize::MAX {
        emit_or_stop!(&s[tok_start..len]);
    }
    true
}

#[inline]
pub(crate) fn try_for_each_token_13a<'a>(s: &'a str, mut emit: impl FnMut(&'a str)) -> bool {
    scan_tokens::<true, true, true>(s, |tok| {
        emit(tok);
        true
    })
}

#[inline]
pub(crate) fn try_for_each_token_13a_while<'a>(
    s: &'a str,
    emit: impl FnMut(&'a str) -> bool,
) -> bool {
    scan_tokens::<true, true, true>(s, emit)
}

pub(crate) fn normalize_13a_slow(line: &str, scratch: &mut String) {
    let owned = line
        .replace("<skipped>", "")
        .replace("-\n", "")
        .replace('\n', " ");
    scratch.clear();
    scratch.push_str(&owned);
}

#[inline]
pub(crate) fn for_each_token_13a_normalized<'a>(s: &'a str, mut emit: impl FnMut(&'a str)) {
    let _ = scan_tokens::<true, true, false>(s, |tok| {
        emit(tok);
        true
    });
}

pub trait Tokenizer {
    fn signature(&self) -> &str;
    fn tokenize(&self, line: &str) -> Vec<String>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct TokenizerRegex;

impl TokenizerRegex {
    pub fn new() -> Self {
        Self
    }
}

impl Tokenizer for TokenizerRegex {
    fn signature(&self) -> &str {
        "re"
    }

    fn tokenize(&self, line: &str) -> Vec<String> {
        let mut tokens = Vec::with_capacity(line.len() / 5 + 1);
        scan_tokens::<false, false, false>(line, |tok| {
            tokens.push(tok.to_owned());
            true
        });
        tokens
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Tokenizer13a;

impl Tokenizer13a {
    pub fn new() -> Self {
        Self
    }
}

impl Tokenizer for Tokenizer13a {
    fn signature(&self) -> &str {
        "13a"
    }

    fn tokenize(&self, line: &str) -> Vec<String> {
        let mut tokens = Vec::with_capacity(line.len() / 5 + 1);
        if !try_for_each_token_13a(line, |tok| tokens.push(tok.to_owned())) {
            tokens.clear();
            let mut scratch = String::new();
            normalize_13a_slow(line, &mut scratch);
            for_each_token_13a_normalized(&scratch, |tok| tokens.push(tok.to_owned()));
        }
        tokens
    }
}

#[cfg(test)]
mod test {
    use crate::tokenizer::{try_for_each_token_13a_while, Tokenizer, Tokenizer13a, TokenizerRegex};
    use regex::Regex;
    use std::sync::LazyLock;

    static REF_REGEX: LazyLock<[(Regex, &'static str); 4]> = LazyLock::new(|| {
        [
            (
                Regex::new(r"([\{-\~\[-\` -\&\(-\+\:-\@\/])").unwrap(),
                r" $1 ",
            ),
            (Regex::new(r"([^0-9])([\.,])").unwrap(), r"$1 $2 "),
            (Regex::new(r"([\.,])([^0-9])").unwrap(), r" $1 $2"),
            (Regex::new(r"([0-9])(-)").unwrap(), r"$1 $2 "),
        ]
    });

    fn is_python_whitespace(c: char) -> bool {
        c.is_whitespace() || matches!(c, '\u{001C}'..='\u{001F}')
    }

    fn ref_regex(line: &str) -> Vec<String> {
        let mut res = line.to_string();
        for &(ref re, rep) in REF_REGEX.iter() {
            res = re.replace_all(&res, rep).into_owned();
        }
        res.split(is_python_whitespace)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect()
    }

    fn ref_13a(line: &str) -> Vec<String> {
        let mut res = line
            .replace("<skipped>", "")
            .replace("-\n", "")
            .replace('\n', " ");
        if res.contains('&') {
            res = res
                .replace("&quot;", "\"")
                .replace("&amp;", "&")
                .replace("&lt;", "<")
                .replace("&gt;", ">");
        }
        ref_regex(&format!(" {res} "))
    }

    #[test]
    fn test_tokenize_regex() {
        let t = TokenizerRegex::new();
        assert_eq!(
            t.tokenize("Hello, World!"),
            vec!["Hello", ",", "World", "!"]
        );
        assert_eq!(
            t.tokenize("/usr/sbin/sendmail - 0 errors, 12 warnings"),
            vec![
                "/", "usr", "/", "sbin", "/", "sendmail", "-", "0", "errors", ",", "12", "warnings"
            ]
        );
    }

    #[test]
    fn test_tokenize_13a_regex() {
        let t = Tokenizer13a::new();
        assert_eq!(
            t.tokenize("Hello, &quot;World!<skipped>"),
            vec!["Hello", ",", "\"", "World", "!"]
        );
        assert_eq!(
            t.tokenize("/usr/sbin/sendmail - 0 errors, 12 warnings"),
            vec![
                "/", "usr", "/", "sbin", "/", "sendmail", "-", "0", "errors", ",", "12", "warnings"
            ]
        );
    }

    #[test]
    fn test_exhaustive_differential_against_regex() {
        let re_tok = TokenizerRegex::new();
        let t13a = Tokenizer13a::new();

        let edge_cases = [
            "",
            " ",
            ".",
            ",",
            "-",
            ".1",
            "1.",
            "..1",
            "1..",
            "a..2",
            "a...2",
            "a....2",
            "1..2",
            "1...2",
            "1.2.3",
            "1,2,3",
            "1-2-3",
            "1--2",
            "1---2",
            "1.-2",
            "1-.2",
            "a-2",
            "1-",
            "a'b",
            "'1.2'",
            "a.,b",
            "0.,1",
            "0,.1",
            "1.\n2",
            "1-\n2",
            "-<skipped>\n2",
            "<<skipped>skipped> foo",
            "--<skipped>\n foo",
            "&quot;&amp;&lt;&gt;",
            "&amp;lt;",
            "&amp;gt;",
            "&amp;quot;",
            "&amp;amp;lt;",
            "&<skipped>quot;",
            "&q-\nuot;",
            "1.&quot;2",
            "&quot;.2",
            "1-&quot;",
            "&quot;-2",
            "世.1",
            "1.世",
            "a\u{00A0}b\u{3000}c",
            "1.\u{00A0}2",
            "a\x0bb\x0cc\rd\te",
            "a\u{001C}b\u{001D}c\u{001E}d\u{001F}e",
            "1.\u{001C}2,\u{001D}3-\u{001E}4\u{001F}",
        ];

        for case in edge_cases {
            assert_eq!(
                re_tok.tokenize(case),
                ref_regex(case),
                "TokenizerRegex mismatch on {case:?}"
            );
            assert_eq!(
                t13a.tokenize(case),
                ref_13a(case),
                "Tokenizer13a mismatch on {case:?}"
            );
        }

        let alphabet = ["a", "0", ".", ",", "-", "!", "'", " ", "\n", "世"];
        let mut buf = String::new();
        for &a in &alphabet {
            for &b in &alphabet {
                for &c in &alphabet {
                    for &d in &alphabet {
                        buf.clear();
                        buf.push_str(a);
                        buf.push_str(b);
                        buf.push_str(c);
                        buf.push_str(d);
                        assert_eq!(
                            re_tok.tokenize(&buf),
                            ref_regex(&buf),
                            "TokenizerRegex mismatch on {buf:?}"
                        );
                        assert_eq!(
                            t13a.tokenize(&buf),
                            ref_13a(&buf),
                            "Tokenizer13a mismatch on {buf:?}"
                        );
                    }
                }
            }
        }

        let mut seed: u64 = 0x1234_5678_9abc_def0;
        let mut next = || -> usize {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            (seed >> 33) as usize
        };
        let pieces = [
            "a",
            "Z",
            "0",
            "9",
            ".",
            ",",
            "-",
            "'",
            " ",
            "!",
            "/",
            ":",
            "{",
            "~",
            "[",
            "`",
            "\n",
            "-\n",
            "<skipped>",
            "&quot;",
            "&amp;",
            "&lt;",
            "&gt;",
            "&",
            "<",
            "世",
            "\u{00A0}",
        ];
        for _ in 0..5_000 {
            let n = 1 + next() % 20;
            buf.clear();
            for _ in 0..n {
                buf.push_str(pieces[next() % pieces.len()]);
            }
            assert_eq!(
                re_tok.tokenize(&buf),
                ref_regex(&buf),
                "TokenizerRegex fuzz mismatch on {buf:?}"
            );
            assert_eq!(
                t13a.tokenize(&buf),
                ref_13a(&buf),
                "Tokenizer13a fuzz mismatch on {buf:?}"
            );
        }
    }

    #[test]
    fn test_python_whitespace_control_separators() {
        let re_tok = TokenizerRegex::new();
        let t13a = Tokenizer13a::new();
        for sep in ['\u{001C}', '\u{001D}', '\u{001E}', '\u{001F}'] {
            let input = format!("a{sep}b");
            assert_eq!(re_tok.tokenize(&input), vec!["a", "b"]);
            assert_eq!(t13a.tokenize(&input), vec!["a", "b"]);
            assert_eq!(t13a.tokenize(&sep.to_string()), Vec::<String>::new());
        }
        assert_eq!(
            t13a.tokenize("a\u{001C}b\u{001D}c\u{001E}d\u{001F}e"),
            vec!["a", "b", "c", "d", "e"]
        );
    }

    #[test]
    fn test_try_for_each_token_13a_while_short_circuits() {
        let input = (0..100).map(|_| "tok").collect::<Vec<_>>().join(" ");
        let mut seen = 0usize;
        let completed = try_for_each_token_13a_while(&input, |_| {
            seen += 1;
            seen < 3
        });
        assert!(!completed);
        assert_eq!(seen, 3);
    }
}
