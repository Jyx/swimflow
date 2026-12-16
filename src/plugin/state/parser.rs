//! The state machine parser: source text -> [`ast::Document`].
//!
//! The tokens are the treemap's (same words, strings and comments), so the
//! scanner is shared; the grammar is its own.
//!
//! ```text
//! document  := state*
//! state     := 'state' [name] '{' statement* '}'
//! statement := 'class' name [attrs] ';'
//!            | word '=' value ';'                  # diagram attribute
//!            | 'state' name [string] [attrs] ';'   # state declaration
//!            | 'start' name ';'                    # initial state
//!            | name '->' name [ ':' string ] [attrs] ';'
//! attrs     := '[' [ attr ( ',' attr )* ] ']'
//! ```
//!
//! A keyword followed by `;`, `[` or `{` is a name, so a state may be called
//! `state` or `start`. A transition names its states by id; the optional
//! quoted string after the colon is the event label.

use super::ast::{Attr, ClassDef, Document, StartDecl, StateDecl, StateMachine, Stmt, Transition};
use crate::plugin::treemap::parser::{ParseError, Spanned, Token, error, scan};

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
            if !self.is_word("state") {
                return self.fail(format!(
                    "expected \"state\", found {}",
                    self.token().describe()
                ));
            }
            self.advance();
            document.machines.push(self.machine()?);
        }
        Ok(document)
    }

    fn machine(&mut self) -> Result<StateMachine, ParseError> {
        let id = if *self.token() == Token::LBrace {
            None
        } else {
            Some(self.name("a state machine name or '{'")?)
        };
        self.expect(&Token::LBrace)?;
        let mut machine = StateMachine {
            id,
            ..StateMachine::default()
        };
        loop {
            match self.token() {
                Token::RBrace => {
                    self.advance();
                    return Ok(machine);
                }
                Token::Eof => return self.fail("expected '}', found the end of the file"),
                _ => {}
            }
            let line = self.current().line;
            if self.is_keyword("class") {
                self.advance();
                let name = self.name("a class name")?;
                let attrs = self.attrs()?;
                self.expect(&Token::Semi)?;
                machine.classes.push(ClassDef { name, attrs, line });
            } else if matches!(self.token(), Token::Word(_)) && *self.ahead() == Token::Eq {
                let key = self.name("an attribute name")?;
                self.advance();
                let value = self.name("an attribute value")?;
                self.expect(&Token::Semi)?;
                machine.attrs.push(Attr {
                    key,
                    value: Some(value),
                });
            } else if self.is_keyword("state") {
                machine.body.push(Stmt::State(self.state_decl()?));
            } else if self.is_keyword("start") {
                self.advance();
                let name = self.name("an initial state name")?;
                self.expect(&Token::Semi)?;
                machine.body.push(Stmt::Start(StartDecl { name, line }));
            } else if matches!(self.token(), Token::Word(_) | Token::Str(_))
                && *self.ahead() == Token::Arrow
            {
                machine.body.push(Stmt::Transition(self.transition()?));
            } else {
                return self.fail(format!(
                    "expected \"class\", \"state\", \"start\", a transition \
                     (\"A -> B\") or an attribute, found {}",
                    self.token().describe()
                ));
            }
        }
    }

    /// `state NAME [string] [attrs] ;`
    fn state_decl(&mut self) -> Result<StateDecl, ParseError> {
        let line = self.current().line;
        self.advance();
        let name = self.name("a state name")?;
        let label = match self.token().clone() {
            Token::Str(text) => {
                self.advance();
                Some(text)
            }
            _ => None,
        };
        let attrs = self.attrs()?;
        self.expect(&Token::Semi)?;
        Ok(StateDecl {
            name,
            label,
            attrs,
            line,
        })
    }

    /// `NAME -> NAME [ ':' string ] [attrs] ;`
    fn transition(&mut self) -> Result<Transition, ParseError> {
        let line = self.current().line;
        let from = self.name("a state name")?;
        self.expect(&Token::Arrow)?;
        let to = self.name("a state name")?;
        let label = if *self.token() == Token::Colon {
            self.advance();
            Some(self.name("a transition label")?)
        } else {
            None
        };
        let attrs = self.attrs()?;
        self.expect(&Token::Semi)?;
        Ok(Transition {
            from,
            to,
            label,
            attrs,
            line,
        })
    }
}

/// Parse a state machine source file.
pub fn parse(source: &str) -> Result<Document, ParseError> {
    let tokens = scan(source)?;
    Parser { tokens, index: 0 }.document()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(source: &str) -> StateMachine {
        parse(source).expect("parse").machines.remove(0)
    }

    #[test]
    fn states_starts_and_transitions_parse() {
        let m = one("state \"Order\" {\n  direction = vertical;\n  \
             class done [color = \"#d9ead3\"];\n  \
             state idle \"Awaiting payment\";\n  start idle;\n  \
             idle -> paid: \"pay\";\n  paid -> idle;\n}");
        assert_eq!(m.id.as_deref(), Some("Order"));
        assert_eq!(m.attrs.len(), 1);
        assert_eq!(m.classes.len(), 1);
        assert_eq!(m.body.len(), 4);
        assert!(matches!(m.body[0], Stmt::State(_)));
        assert!(matches!(m.body[1], Stmt::Start(_)));
        match &m.body[2] {
            Stmt::Transition(t) => {
                assert_eq!((t.from.as_str(), t.to.as_str()), ("idle", "paid"));
                assert_eq!(t.label.as_deref(), Some("pay"));
            }
            other => panic!("expected a transition, found {other:?}"),
        }
        assert!(matches!(m.body[3], Stmt::Transition(_)));
    }

    #[test]
    fn a_transition_label_is_optional() {
        let m = one("state { a -> b; c -> d: \"go\"; }");
        match &m.body[0] {
            Stmt::Transition(t) => assert!(t.label.is_none()),
            other => panic!("{other:?}"),
        }
        match &m.body[1] {
            Stmt::Transition(t) => assert_eq!(t.label.as_deref(), Some("go")),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn quoted_names_parse() {
        let m = one("state { \"a b\" -> \"c d\": \"x\"; }");
        match &m.body[0] {
            Stmt::Transition(t) => {
                assert_eq!(t.from, "a b");
                assert_eq!(t.to, "c d");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn several_machines_in_one_file() {
        let document = parse("state a { x -> y; } state b { start z; }").unwrap();
        assert_eq!(document.machines.len(), 2);
        assert_eq!(document.machines[1].id.as_deref(), Some("b"));
    }

    #[test]
    fn problems_are_reported_with_a_position() {
        let err = parse("state { a b; }").unwrap_err();
        assert!(err.message.contains("transition"), "{err}");

        let err = parse("state { a -> ; }").unwrap_err();
        assert!(err.message.contains("state name"), "{err}");

        let err = parse("state { start; }").unwrap_err();
        assert!(err.message.contains("expected"), "{err}");

        let err = parse("state { task A; }").unwrap_err();
        assert!(err.message.contains("expected"), "{err}");

        assert!(parse("state").is_err());
        assert!(parse("state { a -> b;").is_err());
    }

    #[test]
    fn a_keyword_may_name_a_state() {
        // The keywords are only keywords in front of their statement; after
        // `state` or `start` any word is a name.
        let m = one("state { state state \"x\"; start start; }");
        assert!(matches!(&m.body[0], Stmt::State(s) if s.name == "state"));
        assert!(matches!(&m.body[1], Stmt::Start(s) if s.name == "start"));
    }
}
