//! Projecting decoder for scip.proto; unneeded fields are skipped by prost.
use prost::Message;
#[derive(Clone, PartialEq, Message)]
pub(crate) struct Index {
    #[prost(message, repeated, tag = "2")]
    pub docs: Vec<Document>,
}
#[derive(Clone, PartialEq, Message)]
pub(crate) struct Document {
    #[prost(string, tag = "1")]
    pub path: String,
    #[prost(message, repeated, tag = "2")]
    pub occurrences: Vec<Occurrence>,
    #[prost(message, repeated, tag = "3")]
    pub symbols: Vec<Symbol>,
    #[prost(string, tag = "5")]
    pub text: String,
    #[prost(int32, tag = "6")]
    pub encoding: i32,
}
#[derive(Clone, PartialEq, Message)]
pub(crate) struct Occurrence {
    #[prost(int32, repeated, packed = "true", tag = "1")]
    pub range: Vec<i32>,
    #[prost(string, tag = "2")]
    pub symbol: String,
    #[prost(int32, tag = "3")]
    pub roles: i32,
    #[prost(oneof = "TypedRange", tags = "8,9")]
    pub typed: Option<TypedRange>,
}
#[derive(Clone, PartialEq, prost::Oneof)]
pub(crate) enum TypedRange {
    #[prost(message, tag = "8")]
    Single(Single),
    #[prost(message, tag = "9")]
    Multi(Multi),
}
#[derive(Clone, PartialEq, Message)]
pub(crate) struct Single {
    #[prost(int32, tag = "1")]
    pub line: i32,
    #[prost(int32, tag = "2")]
    pub start: i32,
    #[prost(int32, tag = "3")]
    pub end: i32,
}
#[derive(Clone, PartialEq, Message)]
pub(crate) struct Multi {
    #[prost(int32, tag = "1")]
    pub line: i32,
    #[prost(int32, tag = "2")]
    pub start: i32,
    #[prost(int32, tag = "3")]
    pub endline: i32,
    #[prost(int32, tag = "4")]
    pub end: i32,
}
#[derive(Clone, PartialEq, Message)]
pub(crate) struct Symbol {
    #[prost(string, tag = "1")]
    pub symbol: String,
    #[prost(message, repeated, tag = "4")]
    pub relations: Vec<Relation>,
}
#[derive(Clone, PartialEq, Message)]
pub(crate) struct Relation {
    #[prost(string, tag = "1")]
    pub symbol: String,
    #[prost(bool, tag = "3")]
    pub implementation: bool,
}
impl Occurrence {
    pub fn span(&self) -> Option<(i32, i32, i32, i32)> {
        Some(match &self.typed {
            Some(TypedRange::Single(s)) => (s.line, s.start, s.line, s.end),
            Some(TypedRange::Multi(s)) => (s.line, s.start, s.endline, s.end),
            None => match self.range.as_slice() {
                [l, c, e] => (*l, *c, *l, *e),
                [l, c, el, e] => (*l, *c, *el, *e),
                _ => return None,
            },
        })
    }
}
