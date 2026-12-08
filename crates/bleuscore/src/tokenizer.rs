use regex::Regex;
use std::sync::LazyLock;

pub static REGEX_ARRAY: LazyLock<[(Regex, &'static str); 4]> = LazyLock::new(|| {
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
        let mut res = std::borrow::Cow::Borrowed(line);
        for &(ref re_capture, re_replace) in REGEX_ARRAY.iter() {
            if let std::borrow::Cow::Owned(replaced) = re_capture.replace_all(&res, re_replace) {
                res = std::borrow::Cow::Owned(replaced);
            }
        }
        res.split_whitespace().map(str::to_string).collect()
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
        TokenizerRegex.tokenize(&format!(" {res} "))
    }
}

#[cfg(test)]
mod test {
    use crate::tokenizer::{Tokenizer, Tokenizer13a, TokenizerRegex};

    #[test]
    fn test_tokenize_regex() {
        let tokenizer_regex = TokenizerRegex::new();
        assert_eq!(
            tokenizer_regex.tokenize("Hello, World!"),
            vec!["Hello", ",", "World", "!"]
        );
        assert_eq!(
            tokenizer_regex.tokenize("/usr/sbin/sendmail - 0 errors, 12 warnings"),
            vec![
                "/", "usr", "/", "sbin", "/", "sendmail", "-", "0", "errors", ",", "12", "warnings"
            ]
        );
    }

    #[test]
    fn test_tokenize_13a_regex() {
        let tokenizer_13a = Tokenizer13a::new();
        assert_eq!(
            tokenizer_13a.tokenize("Hello, &quot;World!<skipped>"),
            vec!["Hello", ",", "\"", "World", "!"]
        );
        assert_eq!(
            tokenizer_13a.tokenize("/usr/sbin/sendmail - 0 errors, 12 warnings"),
            vec![
                "/", "usr", "/", "sbin", "/", "sendmail", "-", "0", "errors", ",", "12", "warnings"
            ]
        );
    }
}
