use std::fmt;

use crate::ast::{Block, Document, Field, Value};
use crate::lexer::{Span, Token, TokenKind, lex};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    pub span: Span,
    pub message: String,
}

impl ParseError {
    pub fn new(span: Span, message: impl Into<String>) -> Self {
        Self {
            span,
            message: message.into(),
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.span, self.message)
    }
}

impl std::error::Error for ParseError {}

struct Parser {
    tokens: Vec<Token>,
    at: usize,
}

impl Parser {
    fn peek(&self) -> &Token {
        &self.tokens[self.at.min(self.tokens.len() - 1)]
    }

    fn bump(&mut self) -> Token {
        let t = self.peek().clone();
        self.at = (self.at + 1).min(self.tokens.len() - 1);
        t
    }

    fn err<T>(&self, span: Span, message: impl Into<String>) -> Result<T, ParseError> {
        Err(ParseError::new(span, message))
    }

    fn skip_separators(&mut self) {
        while matches!(
            self.peek().kind,
            TokenKind::Newline | TokenKind::Semicolon | TokenKind::Comma
        ) {
            self.bump();
        }
    }

    fn value(&self, token: &Token) -> Result<Value, ParseError> {
        match &token.kind {
            TokenKind::Word(v) => Ok(Value::Word(v.clone())),
            TokenKind::String(v) => Ok(Value::String(v.clone())),
            TokenKind::Number { raw, value, unit } => Ok(Value::Number(crate::ast::NumberValue {
                raw: raw.clone(),
                value: *value,
                unit: unit.clone(),
            })),
            TokenKind::Range(a, b) => Ok(Value::Range(*a, *b)),
            _ => self.err(token.span, "这里需要值"),
        }
    }

    fn parse_body(&mut self) -> Result<(Vec<Field>, Vec<Block>), ParseError> {
        let mut fields = Vec::new();
        let mut blocks = Vec::new();
        loop {
            self.skip_separators();
            match self.peek().kind.clone() {
                TokenKind::RBrace => {
                    self.bump();
                    return Ok((fields, blocks));
                }
                TokenKind::Eof => {
                    return self.err(self.peek().span, "块缺少右花括号 }");
                }
                TokenKind::Word(key) => {
                    let head = self.bump();
                    let mut values = Vec::new();
                    loop {
                        match self.peek().kind.clone() {
                            TokenKind::Newline
                            | TokenKind::Semicolon
                            | TokenKind::Comma
                            | TokenKind::Eof => {
                                if matches!(self.peek().kind, TokenKind::Comma) {
                                    self.bump();
                                    continue;
                                }
                                self.bump();
                                fields.push(Field {
                                    key,
                                    values,
                                    span: head.span,
                                });
                                break;
                            }
                            TokenKind::RBrace => {
                                fields.push(Field {
                                    key,
                                    values,
                                    span: head.span,
                                });
                                break;
                            }
                            TokenKind::LBrace => {
                                self.bump();
                                let (child_fields, child_blocks) = self.parse_body()?;
                                blocks.push(Block {
                                    kind: key,
                                    header: values,
                                    fields: child_fields,
                                    blocks: child_blocks,
                                    span: head.span,
                                });
                                break;
                            }
                            _ => {
                                let token = self.bump();
                                values.push(self.value(&token)?);
                            }
                        }
                    }
                }
                _ => {
                    return self.err(
                        self.peek().span,
                        format!("块内需要字段名或 }}，得到 {:?}", self.peek().kind),
                    );
                }
            }
        }
    }

    fn parse_document(&mut self) -> Result<Document, ParseError> {
        let mut blocks = Vec::new();
        loop {
            self.skip_separators();
            match self.peek().kind.clone() {
                TokenKind::Eof => return Ok(Document { blocks }),
                TokenKind::Word(kind) => {
                    let head = self.bump();
                    let mut header = Vec::new();
                    loop {
                        match self.peek().kind.clone() {
                            TokenKind::LBrace => {
                                self.bump();
                                let (fields, children) = self.parse_body()?;
                                blocks.push(Block {
                                    kind,
                                    header,
                                    fields,
                                    blocks: children,
                                    span: head.span,
                                });
                                break;
                            }
                            TokenKind::Newline | TokenKind::Semicolon | TokenKind::Eof => {
                                return self.err(head.span, format!("顶层 {kind} 缺少 {{"));
                            }
                            _ => {
                                let token = self.bump();
                                header.push(self.value(&token)?);
                            }
                        }
                    }
                }
                _ => {
                    return self.err(
                        self.peek().span,
                        format!("顶层需要脚本块，得到 {:?}", self.peek().kind),
                    );
                }
            }
        }
    }
}

pub fn parse_document(source: &str) -> Result<Document, ParseError> {
    let tokens = lex(source).map_err(|e| ParseError::new(e.span, e.message))?;
    Parser { tokens, at: 0 }.parse_document()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_blocks_and_inline_headers() {
        let doc = parse_document(
            "motion \"demo\" schema 1 {\n frame 0 { time 100ms }\n layer \"x\" {\n  order 2\n }\n}\n",
        )
        .unwrap();
        assert_eq!(doc.blocks.len(), 1);
        let motion = &doc.blocks[0];
        assert_eq!(motion.kind, "motion");
        assert_eq!(motion.blocks.len(), 2);
        assert_eq!(motion.blocks[0].fields[0].key, "time");
        assert_eq!(motion.blocks[1].fields[0].values[0].as_i64(), Some(2));
    }

    #[test]
    fn rejects_missing_block_brace() {
        let err = parse_document("motion \"demo\"\n").unwrap_err();
        assert!(err.message.contains("缺少 {"), "{err}");
    }
}
