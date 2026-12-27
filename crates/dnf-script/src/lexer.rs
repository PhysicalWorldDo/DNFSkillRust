use std::fmt;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub line: usize,
    pub column: usize,
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.line, self.column)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum TokenKind {
    Word(String),
    Number {
        raw: String,
        value: f64,
        unit: Option<String>,
    },
    Range(i64, i64),
    String(String),
    LBrace,
    RBrace,
    Newline,
    Semicolon,
    Comma,
    Eof,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LexError {
    pub span: Span,
    pub message: String,
}

impl fmt::Display for LexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.span, self.message)
    }
}

impl std::error::Error for LexError {}

struct Lexer<'a> {
    src: Vec<char>,
    at: usize,
    line: usize,
    column: usize,
    _marker: std::marker::PhantomData<&'a str>,
}

impl<'a> Lexer<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            src: source.chars().collect(),
            at: 0,
            line: 1,
            column: 1,
            _marker: std::marker::PhantomData,
        }
    }

    fn span(&self) -> Span {
        Span {
            line: self.line,
            column: self.column,
        }
    }

    fn peek(&self) -> Option<char> {
        self.src.get(self.at).copied()
    }

    fn peek_n(&self, n: usize) -> Option<char> {
        self.src.get(self.at + n).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.at += 1;
        if c == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        Some(c)
    }

    fn error<T>(&self, span: Span, message: impl Into<String>) -> Result<T, LexError> {
        Err(LexError {
            span,
            message: message.into(),
        })
    }

    fn string(&mut self, start: Span) -> Result<Token, LexError> {
        debug_assert_eq!(self.peek(), Some('"'));
        self.bump();
        let mut out = String::new();
        loop {
            let Some(c) = self.bump() else {
                return self.error(start, "字符串没有闭合");
            };
            match c {
                '"' => break,
                '\\' => {
                    let Some(escaped) = self.bump() else {
                        return self.error(start, "字符串转义没有结束");
                    };
                    out.push(match escaped {
                        'n' => '\n',
                        'r' => '\r',
                        't' => '\t',
                        '"' => '"',
                        '\\' => '\\',
                        other => other,
                    });
                }
                '\n' => return self.error(start, "字符串里不能直接换行"),
                other => out.push(other),
            }
        }
        Ok(Token {
            kind: TokenKind::String(out),
            span: start,
        })
    }

    fn number(&mut self, start: Span) -> Result<Token, LexError> {
        let begin = self.at;
        if self.peek() == Some('-') {
            self.bump();
        }
        let mut integer = String::new();
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                integer.push(c);
                self.bump();
            } else {
                break;
            }
        }
        if integer.is_empty() {
            return self.error(start, "数字格式无效");
        }

        if self.peek() == Some('.') && self.peek_n(1) == Some('.') {
            let left: i64 = integer.parse().map_err(|_| LexError {
                span: start,
                message: "范围左端不是整数".into(),
            })?;
            self.bump();
            self.bump();
            let mut right = String::new();
            while let Some(c) = self.peek() {
                if c.is_ascii_digit() {
                    right.push(c);
                    self.bump();
                } else {
                    break;
                }
            }
            let right: i64 = right.parse().map_err(|_| LexError {
                span: start,
                message: "范围右端不是整数".into(),
            })?;
            if left < 0 || right < left {
                return self.error(start, "帧范围必须是非负且左端不大于右端");
            }
            return Ok(Token {
                kind: TokenKind::Range(left, right),
                span: start,
            });
        }

        if self.peek() == Some('.') && self.peek_n(1).is_some_and(|c| c.is_ascii_digit()) {
            self.bump();
            integer.push('.');
            while let Some(c) = self.peek() {
                if c.is_ascii_digit() {
                    integer.push(c);
                    self.bump();
                } else {
                    break;
                }
            }
        }

        let mut raw: String = self.src[begin..self.at].iter().collect();
        let mut unit = None;
        if self.peek() == Some('%') {
            raw.push('%');
            self.bump();
            unit = Some("%".to_string());
        } else if self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            let mut u = String::new();
            while let Some(c) = self.peek() {
                if c.is_ascii_alphabetic() {
                    u.push(c);
                    raw.push(c);
                    self.bump();
                } else {
                    break;
                }
            }
            unit = Some(u);
        }
        let numeric: String = raw
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
            .collect();
        let value: f64 = numeric.parse().map_err(|_| LexError {
            span: start,
            message: format!("数字无法解析：{raw}"),
        })?;
        Ok(Token {
            kind: TokenKind::Number { raw, value, unit },
            span: start,
        })
    }

    fn word(&mut self, start: Span) -> Token {
        let mut out = String::new();
        while let Some(c) = self.peek() {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                out.push(c);
                self.bump();
            } else {
                break;
            }
        }
        Token {
            kind: TokenKind::Word(out),
            span: start,
        }
    }

    fn run(mut self) -> Result<Vec<Token>, LexError> {
        let mut out = Vec::new();
        loop {
            let start = self.span();
            let Some(c) = self.peek() else {
                out.push(Token {
                    kind: TokenKind::Eof,
                    span: start,
                });
                return Ok(out);
            };
            match c {
                ' ' | '\t' | '\r' => {
                    self.bump();
                }
                '\n' => {
                    self.bump();
                    out.push(Token {
                        kind: TokenKind::Newline,
                        span: start,
                    });
                }
                '#' => {
                    while self.peek().is_some_and(|c| c != '\n') {
                        self.bump();
                    }
                }
                '{' => {
                    self.bump();
                    out.push(Token {
                        kind: TokenKind::LBrace,
                        span: start,
                    });
                }
                '}' => {
                    self.bump();
                    out.push(Token {
                        kind: TokenKind::RBrace,
                        span: start,
                    });
                }
                ';' => {
                    self.bump();
                    out.push(Token {
                        kind: TokenKind::Semicolon,
                        span: start,
                    });
                }
                ',' => {
                    self.bump();
                    out.push(Token {
                        kind: TokenKind::Comma,
                        span: start,
                    });
                }
                '"' => out.push(self.string(start)?),
                '-' if self.peek_n(1).is_some_and(|c| c.is_ascii_digit()) => {
                    out.push(self.number(start)?)
                }
                '.' if self.peek_n(1).is_some_and(|c| c.is_ascii_digit()) => {
                    out.push(self.number(start)?)
                }
                c if c.is_ascii_digit() => out.push(self.number(start)?),
                c if c.is_ascii_alphabetic() || c == '_' => out.push(self.word(start)),
                other => return self.error(start, format!("无法识别的字符 {other:?}")),
            }
        }
    }
}

pub fn lex(source: &str) -> Result<Vec<Token>, LexError> {
    Lexer::new(source).run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lexes_units_strings_ranges_and_comments() {
        let tokens = lex("\"a\\\"b\" -30px 1.5 2..4 # note\nnext").unwrap();
        assert_eq!(tokens[0].kind, TokenKind::String("a\"b".into()));
        assert!(matches!(
            &tokens[1].kind,
            TokenKind::Number { raw, unit: Some(unit), .. } if raw == "-30px" && unit == "px"
        ));
        assert_eq!(
            tokens[2].kind,
            TokenKind::Number {
                raw: "1.5".into(),
                value: 1.5,
                unit: None
            }
        );
        assert_eq!(tokens[3].kind, TokenKind::Range(2, 4));
        assert_eq!(tokens[4].kind, TokenKind::Newline);
        assert_eq!(tokens[5].kind, TokenKind::Word("next".into()));
    }

    #[test]
    fn reports_unclosed_string_with_location() {
        let err = lex("\"hello").unwrap_err();
        assert_eq!(err.span, Span { line: 1, column: 1 });
    }
}
