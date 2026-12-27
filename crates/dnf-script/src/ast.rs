use crate::lexer::Span;

#[derive(Clone, Debug, PartialEq)]
pub struct NumberValue {
    pub raw: String,
    pub value: f64,
    pub unit: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Word(String),
    String(String),
    Number(NumberValue),
    Range(i64, i64),
}

impl Value {
    pub fn as_word(&self) -> Option<&str> {
        match self {
            Self::Word(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Number(v) => Some(v.value),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        let value = self.as_f64()?;
        (value.fract() == 0.0).then_some(value as i64)
    }

    pub fn unit(&self) -> Option<&str> {
        match self {
            Self::Number(v) => v.unit.as_deref(),
            _ => None,
        }
    }

    pub fn display(&self) -> String {
        match self {
            Self::Word(v) => v.clone(),
            Self::String(v) => format!("\"{}\"", v.replace('"', "\\\"")),
            Self::Number(v) => v.raw.clone(),
            Self::Range(a, b) => format!("{a}..{b}"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub key: String,
    pub values: Vec<Value>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub kind: String,
    pub header: Vec<Value>,
    pub fields: Vec<Field>,
    pub blocks: Vec<Block>,
    pub span: Span,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Document {
    pub blocks: Vec<Block>,
}
