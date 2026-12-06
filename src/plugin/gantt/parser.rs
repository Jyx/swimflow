//! The gantt diagram parser: source text -> [`ast::Document`].
//!
//! The tokens are the treemap's (same words, strings and comments), so the
//! scanner is shared; the grammar is its own.
//!
//! ```text
//! document  := gantt*
//! gantt     := 'gantt' [name] '{' statement* '}'
//! statement := 'class' name [attrs] ';'
//!            | word '=' value ';'                  # diagram attribute
//!            | member
//!            | name '->' name [attrs] ';'
//! member    := 'lane' name [attrs] '{' member* '}'
//!            | 'task' name [string] start end [attrs] ';'
//!            | 'milestone' name [string] start [attrs] ';'
//! start     := ( 'at' | 'from' ) time
//!            | 'after' name ( ',' name )* [ 'lag' time ]
//! end       := 'for' time | ( 'to' | 'until' ) time
//! attrs     := '[' [ attr ( ',' attr )* ] ']'
//! ```
//!
//! A time is a bare word: a number (`12`, `.5`, `-3`), a duration with a unit
//! letter (`3d`, `2w`) or a date (`2026-01-05`). The model reads them.
//! A keyword followed by `;`, `[`, `:` or `->` is a name.

use super::ast::{
    Attr, ClassDef, Document, End, Gantt, Item, Kind, Lane, Link, Member, Start, Time,
};
use crate::plugin::treemap::parser::{ParseError, Spanned, Token, error, scan};

/// How deeply lanes may nest.
const MAX_DEPTH: usize = 100;

struct Parser {
    tokens: Vec<Spanned>,
    index: usize,
}

impl Parser {
    fn current(&self) -> &Spanned {
        &self.tokens[self.index]
    }

    fn token(&self) -> &Token {
        &self.current().token
    }

    fn ahead(&self) -> &Token {
        let next = (self.index + 1).min(self.tokens.len() - 1);
        &self.tokens[next].token
    }

    fn advance(&mut self) -> Token {
        let token = self.tokens[self.index].token.clone();
        if self.index + 1 < self.tokens.len() {
            self.index += 1;
        }
        token
    }

    fn fail<T>(&self, message: impl Into<String>) -> Result<T, ParseError> {
        let at = self.current();
        error(message, at.line, at.column)
    }

    fn expect(&mut self, token: &Token) -> Result<(), ParseError> {
        if self.token() == token {
            self.advance();
            Ok(())
        } else {
            self.fail(format!(
                "expected {}, found {}",
                token.describe(),
                self.token().describe()
            ))
        }
    }

    fn is_word(&self, keyword: &str) -> bool {
        matches!(self.token(), Token::Word(word) if word.eq_ignore_ascii_case(keyword))
    }

    /// Whether the current word is `keyword` used as a keyword, i.e. followed
    /// by a name and not by something that makes it a name itself.
    fn is_keyword(&self, keyword: &str) -> bool {
        self.is_word(keyword) && matches!(self.ahead(), Token::Word(_) | Token::Str(_))
    }

    fn name(&mut self, what: &str) -> Result<String, ParseError> {
        match self.token().clone() {
            Token::Word(text) | Token::Str(text) => {
                self.advance();
                Ok(text)
            }
            other => self.fail(format!("expected {what}, found {}", other.describe())),
        }
    }

    fn time(&mut self, what: &str) -> Result<Time, ParseError> {
        match self.token().clone() {
            Token::Word(text) => {
                self.advance();
                Ok(Time { text })
            }
            other => self.fail(format!("expected {what}, found {}", other.describe())),
        }
    }

    fn attrs(&mut self) -> Result<Vec<Attr>, ParseError> {
        let mut attrs = Vec::new();
        if *self.token() != Token::LBracket {
            return Ok(attrs);
        }
        self.advance();
        loop {
            if *self.token() == Token::RBracket {
                self.advance();
                return Ok(attrs);
            }
            let key = match self.token().clone() {
                Token::Word(word) => {
                    self.advance();
                    word
                }
                other => {
                    return self.fail(format!(
                        "expected an attribute name, found {}",
                        other.describe()
                    ));
                }
            };
            let value = if *self.token() == Token::Eq {
                self.advance();
                Some(self.name("an attribute value")?)
            } else {
                None
            };
            attrs.push(Attr { key, value });
            match self.token() {
                Token::Comma => {
                    self.advance();
                }
                Token::RBracket => {}
                other => {
                    let found = other.describe();
                    return self.fail(format!("expected ',' or ']', found {found}"));
                }
            }
        }
    }

    fn document(&mut self) -> Result<Document, ParseError> {
        let mut document = Document::default();
        while *self.token() != Token::Eof {
            if !self.is_word("gantt") {
                return self.fail(format!(
                    "expected \"gantt\", found {}",
                    self.token().describe()
                ));
            }
            self.advance();
            document.gantts.push(self.gantt()?);
        }
        Ok(document)
    }

    fn gantt(&mut self) -> Result<Gantt, ParseError> {
        let id = if *self.token() == Token::LBrace {
            None
        } else {
            Some(self.name("a gantt name or '{'")?)
        };
        self.expect(&Token::LBrace)?;
        let mut gantt = Gantt {
            id,
            ..Gantt::default()
        };
        loop {
            match self.token() {
                Token::RBrace => {
                    self.advance();
                    return Ok(gantt);
                }
                Token::Eof => return self.fail("expected '}', found the end of the file"),
                _ => {}
            }
            let line = self.current().line;
            if matches!(self.token(), Token::Word(_)) && *self.ahead() == Token::Eq {
                let key = self.name("an attribute name")?;
                self.advance();
                let value = self.name("an attribute value")?;
                self.expect(&Token::Semi)?;
                gantt.attrs.push(Attr {
                    key,
                    value: Some(value),
                });
            } else if self.is_keyword("class") {
                self.advance();
                let name = self.name("a class name")?;
                let attrs = self.attrs()?;
                self.expect(&Token::Semi)?;
                gantt.classes.push(ClassDef { name, attrs, line });
            } else if matches!(self.token(), Token::Word(_) | Token::Str(_))
                && *self.ahead() == Token::Arrow
            {
                let from = self.name("an item name")?;
                self.advance();
                let to = self.name("an item name")?;
                let attrs = self.attrs()?;
                self.expect(&Token::Semi)?;
                gantt.links.push(Link {
                    from,
                    to,
                    attrs,
                    line,
                });
            } else {
                let member = self.member(0)?;
                gantt.body.push(member);
            }
        }
    }

    fn member(&mut self, depth: usize) -> Result<Member, ParseError> {
        let line = self.current().line;
        if self.is_keyword("lane") {
            if depth >= MAX_DEPTH {
                return self.fail("lanes are nested too deeply");
            }
            self.advance();
            let name = self.name("a lane name")?;
            let attrs = self.attrs()?;
            self.expect(&Token::LBrace)?;
            let mut body = Vec::new();
            loop {
                match self.token() {
                    Token::RBrace => {
                        self.advance();
                        break;
                    }
                    Token::Eof => return self.fail("expected '}', found the end of the file"),
                    _ => body.push(self.member(depth + 1)?),
                }
            }
            return Ok(Member::Lane(Lane {
                name,
                attrs,
                body,
                line,
            }));
        }
        let kind = if self.is_keyword("task") {
            Kind::Task
        } else if self.is_keyword("milestone") {
            Kind::Milestone
        } else {
            return self.fail(format!(
                "expected \"lane\", \"task\", \"milestone\" or an attribute, found {}",
                self.token().describe()
            ));
        };
        self.advance();
        let name = self.name("an item name")?;
        let label = match self.token().clone() {
            Token::Str(text) => {
                self.advance();
                Some(text)
            }
            _ => None,
        };
        let start = self.start()?;
        let end = if kind == Kind::Task {
            Some(self.end()?)
        } else {
            None
        };
        let attrs = self.attrs()?;
        self.expect(&Token::Semi)?;
        Ok(Member::Item(Item {
            kind,
            name,
            label,
            start,
            end,
            attrs,
            line,
        }))
    }

    fn start(&mut self) -> Result<Start, ParseError> {
        if self.is_word("at") || self.is_word("from") {
            self.advance();
            return Ok(Start::At(self.time("a time")?));
        }
        if self.is_word("after") {
            self.advance();
            let mut names = vec![self.name("an item name")?];
            while *self.token() == Token::Comma {
                self.advance();
                names.push(self.name("an item name")?);
            }
            let lag = if self.is_word("lag") {
                self.advance();
                Some(self.time("a lag")?)
            } else {
                None
            };
            return Ok(Start::After { names, lag });
        }
        self.fail(format!(
            "expected \"at\", \"from\" or \"after\", found {}",
            self.token().describe()
        ))
    }

    fn end(&mut self) -> Result<End, ParseError> {
        if self.is_word("for") {
            self.advance();
            return Ok(End::For(self.time("a duration")?));
        }
        if self.is_word("to") || self.is_word("until") {
            self.advance();
            return Ok(End::To(self.time("a time")?));
        }
        self.fail(format!(
            "expected \"for\", \"to\" or \"until\", found {}",
            self.token().describe()
        ))
    }
}

/// Parse a gantt source file.
pub fn parse(source: &str) -> Result<Document, ParseError> {
    let tokens = scan(source)?;
    Parser { tokens, index: 0 }.document()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(source: &str) -> Gantt {
        parse(source).expect("parse").gantts.remove(0)
    }

    #[test]
    fn tasks_milestones_lanes_and_links_parse() {
        let g = one(
            "gantt \"Boot\" {\n  unit = ms;\n  class rom [color = red];\n  \
             lane \"ROM\" [collapsed] {\n    task bl1 \"BL1\" at 0 for 12 [class = rom];\n    \
             task bl2 after bl1 lag 2 to 40;\n  }\n  milestone m at 40;\n  bl1 -> m [label = x];\n}",
        );
        assert_eq!(g.id.as_deref(), Some("Boot"));
        assert_eq!(g.attrs.len(), 1);
        assert_eq!(g.classes.len(), 1);
        assert_eq!(g.body.len(), 2);
        assert_eq!(g.links.len(), 1);
        let Member::Lane(lane) = &g.body[0] else {
            panic!("a lane")
        };
        assert_eq!(lane.body.len(), 2);
        let Member::Item(task) = &lane.body[1] else {
            panic!("a task")
        };
        assert!(matches!(&task.start, Start::After { names, lag: Some(_) } if names == &["bl1"]));
        assert!(matches!(task.end, Some(End::To(_))));
    }

    #[test]
    fn several_dependencies_are_a_list() {
        let g = one("gantt { task c after a, b for 3; }");
        let Member::Item(item) = &g.body[0] else {
            panic!()
        };
        assert!(matches!(&item.start, Start::After { names, .. } if names.len() == 2));
    }

    #[test]
    fn problems_are_reported_with_a_position() {
        let err = parse("gantt { task a for 3; }").unwrap_err();
        assert!(
            err.message.contains("\"at\", \"from\" or \"after\""),
            "{err}"
        );
        let err = parse("gantt { task a at 0; }").unwrap_err();
        assert!(err.message.contains("\"for\""), "{err}");
        let err = parse("gantt { milestone m at 0 for 3; }").unwrap_err();
        assert!(err.message.contains("';'"), "{err}");
        assert_eq!(err.line, 1);
        assert!(parse("gantt { lane a {").is_err());
        assert!(parse("gantt").is_err());
    }

    #[test]
    fn a_keyword_followed_by_a_bracket_is_not_one() {
        let err = parse("gantt { task; }").unwrap_err();
        assert!(err.message.contains("expected"), "{err}");
    }
}
