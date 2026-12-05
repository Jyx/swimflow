//! The sankey diagram parser: source text -> [`ast::Document`].
//!
//! The tokens are the treemap's (same words, strings, comments and numbers),
//! plus the flow arrow. The grammar is its own.
//!
//! ```text
//! document := sankey*
//! sankey   := 'sankey' [name] '{' statement* '}'
//! statement:= 'class' name [attrs] ';'
//!           | word '=' value ';'
//!           | node
//!           | flow
//! node     := name [attrs] ';'
//! flow     := name '->' name [ ':' number ] [attrs] ';'
//! attrs    := '[' [ attr ( ',' attr )* ] ']'
//! attr     := word [ '=' value ]
//! ```

use super::ast::{Attr, ClassDef, Document, Flow, NodeDecl, Sankey};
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

    fn name(&mut self, what: &str) -> Result<String, ParseError> {
        match self.token().clone() {
            Token::Word(text) | Token::Str(text) => {
                self.advance();
                Ok(text)
            }
            other => self.fail(format!("expected {what}, found {}", other.describe())),
        }
    }

    /// The value after a colon: a non-negative finite decimal.
    fn number(&mut self) -> Result<f64, ParseError> {
        let at = self.current().clone();
        let text = match self.token().clone() {
            Token::Word(text) => {
                self.advance();
                text
            }
            other => {
                return self.fail(format!("expected a number, found {}", other.describe()));
            }
        };
        let value = text.parse::<f64>().map_err(|_| ParseError {
            message: format!("expected a number, found {text:?}"),
            line: at.line,
            column: at.column,
        })?;
        if !value.is_finite() {
            return error("a value must be finite", at.line, at.column);
        }
        if value < 0.0 {
            return error("a value must not be negative", at.line, at.column);
        }
        Ok(value)
    }

    fn document(&mut self) -> Result<Document, ParseError> {
        let mut document = Document::default();
        while *self.token() != Token::Eof {
            if !self.is_word("sankey") {
                return self.fail(format!(
                    "expected \"sankey\", found {}",
                    self.token().describe()
                ));
            }
            self.advance();
            document.sankeys.push(self.sankey()?);
        }
        Ok(document)
    }

    fn sankey(&mut self) -> Result<Sankey, ParseError> {
        let id = if *self.token() == Token::LBrace {
            None
        } else {
            Some(self.name("a sankey name or '{'")?)
        };
        self.expect(&Token::LBrace)?;

        let mut sankey = Sankey {
            id,
            attrs: Vec::new(),
            classes: Vec::new(),
            nodes: Vec::new(),
            flows: Vec::new(),
        };

        loop {
            match self.token() {
                Token::RBrace => {
                    self.advance();
                    return Ok(sankey);
                }
                Token::Eof => return self.fail("expected '}', found the end of the file"),
                _ => {}
            }

            // `class NAME [attrs] ;` is a reusable class definition. A lone
            // `class;` or `class [..];` is an ordinary node called "class".
            if self.is_word("class") && matches!(self.ahead(), Token::Word(_) | Token::Str(_)) {
                let line = self.current().line;
                self.advance();
                let name = self.name("a class name")?;
                let attrs = self.attrs()?;
                self.expect(&Token::Semi)?;
                sankey.classes.push(ClassDef { name, attrs, line });
                continue;
            }

            // `word = value ;` is an attribute of the diagram.
            if matches!(self.token(), Token::Word(_)) && *self.ahead() == Token::Eq {
                let key = self.name("an attribute name")?;
                self.advance();
                let value = self.name("a value")?;
                self.expect(&Token::Semi)?;
                sankey.attrs.push(Attr {
                    key,
                    value: Some(value),
                });
                continue;
            }

            let line = self.current().line;
            let name = self.name("a node name")?;
            if *self.token() == Token::Arrow {
                self.advance();
                let target = self.name("a target node name")?;
                let value = if *self.token() == Token::Colon {
                    self.advance();
                    Some(self.number()?)
                } else {
                    None
                };
                let attrs = self.attrs()?;
                self.expect(&Token::Semi)?;
                sankey.flows.push(Flow {
                    source: name,
                    target,
                    value,
                    attrs,
                    line,
                });
            } else {
                let attrs = self.attrs()?;
                self.expect(&Token::Semi)?;
                sankey.nodes.push(NodeDecl { name, attrs, line });
            }
        }
    }

    /// An optional `[key = value, flag, ...]` list.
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
}

/// Parse a sankey diagram source.
pub fn parse(source: &str) -> Result<Document, ParseError> {
    let tokens = scan(source)?;
    Parser { tokens, index: 0 }.document()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nodes_flows_and_values() {
        let document = parse(
            "sankey \"Energy\" {\n  Coal;\n  Gas -> Power: 20;\n  Power -> Homes: 35 [label = \"home use\"];\n}\n",
        )
        .unwrap();
        let sankey = &document.sankeys[0];
        assert_eq!(sankey.id.as_deref(), Some("Energy"));
        assert_eq!(sankey.nodes.len(), 1);
        assert_eq!(sankey.flows.len(), 2);
        assert_eq!(sankey.flows[0].source, "Gas");
        assert_eq!(sankey.flows[0].target, "Power");
        assert_eq!(sankey.flows[0].value, Some(20.0));
        assert_eq!(sankey.flows[1].value, Some(35.0));
        assert_eq!(sankey.flows[1].attr("label"), Some("home use"));
    }

    #[test]
    fn a_flow_value_is_optional() {
        let document = parse("sankey { A -> B; }").unwrap();
        assert_eq!(document.sankeys[0].flows[0].value, None);
    }

    #[test]
    fn names_may_contain_dashes_but_the_arrow_wins() {
        let document = parse("sankey { \"data-centre\" -> \"end-user\"; }").unwrap();
        let flow = &document.sankeys[0].flows[0];
        assert_eq!(flow.source, "data-centre");
        assert_eq!(flow.target, "end-user");
    }

    #[test]
    fn classes_and_diagram_attributes() {
        let document =
            parse("sankey { class warm [color = \"#fff3bf\"]; width = 900; A [class = warm]; }")
                .unwrap();
        let sankey = &document.sankeys[0];
        assert_eq!(sankey.classes.len(), 1);
        assert_eq!(sankey.attrs[0].key, "width");
        assert_eq!(sankey.nodes[0].attrs[0].key, "class");
    }

    #[test]
    fn class_can_be_a_node_name() {
        let document = parse("sankey { class; class -> B: 1; }").unwrap();
        assert_eq!(document.sankeys[0].classes.len(), 0);
        assert_eq!(document.sankeys[0].nodes.len(), 1);
        assert_eq!(document.sankeys[0].flows.len(), 1);
        assert_eq!(document.sankeys[0].flows[0].source, "class");
    }

    #[test]
    fn several_sankeys_in_one_file() {
        let document = parse("sankey a { A -> B: 1; } sankey b { C -> D: 2; }").unwrap();
        assert_eq!(document.sankeys.len(), 2);
        assert_eq!(document.sankeys[1].id.as_deref(), Some("b"));
    }

    #[test]
    fn errors_have_positions() {
        let err = parse("sankey {\n  A -> B: nope;\n}\n").unwrap_err();
        assert_eq!((err.line, err.column), (2, 11));
        assert!(err.message.contains("number"), "{err}");

        let err = parse("sankey { A -> B: -1; }").unwrap_err();
        assert!(err.message.contains("negative"), "{err}");

        let err = parse("sankey { A -> ; }").unwrap_err();
        assert!(err.message.contains("target"), "{err}");

        let err = parse("treemap { }").unwrap_err();
        assert!(err.message.contains("\"sankey\""), "{err}");
    }
}
