//! The venn diagram parser: source text -> [`ast::Document`].
//!
//! The tokens are the treemap's (same words, strings, comments and numbers),
//! so the scanner is shared; the grammar is its own.
//!
//! ```text
//! document := venn*
//! venn     := 'venn' [name] '{' statement* '}'
//! statement:= 'center' [name] [attrs] ';'
//!           | 'class' name [attrs] ';'
//!           | word '=' value ';'
//!           | circle
//! circle   := name [ ':' number [ '%' ] ] [attrs] ';'
//! attrs    := '[' [ attr ( ',' attr )* ] ']'
//! attr     := word [ '=' value ]
//! ```
//!
//! The percentage is optional: `Rust: 80%;`, `Rust: 80;` and `Rust;` are all
//! legal. A bare size is still a percentage; the `%` only makes the intent
//! explicit.

use super::ast::{Attr, CenterDecl, Circle, ClassDef, Document, Venn};
use super::model::check_max_size;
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

    /// An attribute value: a name, optionally followed by `%` so that
    /// `size = 80%` reads like the colon form. The sign is kept in the text.
    fn value(&mut self, what: &str) -> Result<String, ParseError> {
        let mut value = self.name(what)?;
        if *self.token() == Token::Percent {
            self.advance();
            value.push('%');
        }
        Ok(value)
    }

    /// The value after a colon: a non-negative decimal with an optional `%`.
    /// The number is still a percentage when the sign is omitted.
    fn percent(&mut self) -> Result<f64, ParseError> {
        let at = self.current().clone();
        let text = match self.token().clone() {
            Token::Word(text) => {
                self.advance();
                text
            }
            other => {
                return self.fail(format!("expected a size, found {}", other.describe()));
            }
        };
        let value = text.parse::<f64>().map_err(|_| ParseError {
            message: format!("expected a size, found {text:?}"),
            line: at.line,
            column: at.column,
        })?;
        if *self.token() == Token::Percent {
            self.advance();
        }
        if !value.is_finite() {
            return error("a size must be finite", at.line, at.column);
        }
        if value <= 0.0 {
            return error("a size must be greater than zero", at.line, at.column);
        }
        if let Err(message) = check_max_size(value) {
            return error(message, at.line, at.column);
        }
        Ok(value)
    }

    fn document(&mut self) -> Result<Document, ParseError> {
        let mut document = Document::default();
        while *self.token() != Token::Eof {
            if !self.is_word("venn") {
                return self.fail(format!(
                    "expected \"venn\", found {}",
                    self.token().describe()
                ));
            }
            self.advance();
            document.venns.push(self.venn()?);
        }
        Ok(document)
    }

    fn venn(&mut self) -> Result<Venn, ParseError> {
        let id = if *self.token() == Token::LBrace {
            None
        } else {
            Some(self.name("a venn name or '{'")?)
        };
        self.expect(&Token::LBrace)?;

        let mut venn = Venn {
            id,
            center: CenterDecl::default(),
            attrs: Vec::new(),
            classes: Vec::new(),
            circles: Vec::new(),
        };
        let mut seen_center = false;

        loop {
            match self.token() {
                Token::RBrace => {
                    self.advance();
                    return Ok(venn);
                }
                Token::Eof => return self.fail("expected '}', found the end of the file"),
                _ => {}
            }

            // `class NAME [attrs] ;` is a reusable class definition. A lone
            // `class;` or `class [..];` is an ordinary circle called "class".
            if self.is_word("class") && matches!(self.ahead(), Token::Word(_) | Token::Str(_)) {
                let line = self.current().line;
                self.advance();
                let name = self.name("a class name")?;
                let attrs = self.attrs()?;
                self.expect(&Token::Semi)?;
                venn.classes.push(ClassDef { name, attrs, line });
                continue;
            }

            // `word = value ;` is an attribute of the diagram.
            if matches!(self.token(), Token::Word(_)) && *self.ahead() == Token::Eq {
                let line = self.current().line;
                let key = self.name("an attribute name")?;
                self.advance();
                let at = self.current().clone();
                let value = self.value("a value")?;
                check_size_attr(&key, &value, &at)?;
                self.expect(&Token::Semi)?;
                venn.attrs.push(Attr {
                    key,
                    value: Some(value),
                    line,
                });
                continue;
            }

            // `center [name] [attrs] ;` is the inner circle. `center: 80%;`
            // (or a quoted `"center": 80%;`) is an ordinary circle called
            // "center".
            if self.is_word("center") && *self.ahead() != Token::Colon {
                if seen_center {
                    return self.fail("a venn diagram has only one center statement");
                }
                seen_center = true;
                venn.center.line = self.current().line;
                self.advance();
                if matches!(self.token(), Token::Word(_) | Token::Str(_)) {
                    venn.center.name = Some(self.name("a center name")?);
                }
                venn.center.attrs = self.attrs()?;
                self.expect(&Token::Semi)?;
                continue;
            }

            venn.circles.push(self.circle()?);
        }
    }

    fn circle(&mut self) -> Result<Circle, ParseError> {
        let line = self.current().line;
        let name = self.name("a circle name")?;
        let size = if *self.token() == Token::Colon {
            self.advance();
            Some(self.percent()?)
        } else {
            None
        };
        let attrs = self.attrs()?;
        self.expect(&Token::Semi)?;
        Ok(Circle {
            name,
            size,
            attrs,
            line,
        })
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
            let line = self.current().line;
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
                let at = self.current().clone();
                let value = self.value("an attribute value")?;
                check_size_attr(&key, &value, &at)?;
                Some(value)
            } else {
                None
            };
            attrs.push(Attr { key, value, line });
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

/// A numeric `size` attribute above [`MAX_SIZE`](super::model::MAX_SIZE) is reported where it is
/// written. Other problems with the value are left to the model.
fn check_size_attr(key: &str, value: &str, at: &Spanned) -> Result<(), ParseError> {
    if key != "size" {
        return Ok(());
    }
    let text = value.trim();
    let text = text.strip_suffix('%').unwrap_or(text).trim();
    match text.parse::<f64>() {
        Ok(number) => check_max_size(number).or_else(|message| error(message, at.line, at.column)),
        Err(_) => Ok(()),
    }
}

/// Parse a venn diagram source.
pub fn parse(source: &str) -> Result<Document, ParseError> {
    let tokens = scan(source)?;
    Parser { tokens, index: 0 }.document()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn circles_sizes_and_a_center() {
        let document = parse(
            "venn \"Skills\" {\n  center \"Product team\" [color = \"#ffff99\"];\n  Frontend: 100%;\n  Backend: 80 [color = \"#d9f2d9\"];\n  Data;\n}\n",
        )
        .unwrap();
        assert_eq!(document.venns.len(), 1);
        let venn = &document.venns[0];
        assert_eq!(venn.id.as_deref(), Some("Skills"));
        assert_eq!(venn.center.name.as_deref(), Some("Product team"));
        assert_eq!(venn.circles.len(), 3);
        assert_eq!(venn.circles[0].size, Some(100.0));
        assert_eq!(venn.circles[1].size, Some(80.0));
        assert_eq!(venn.circles[2].size, None);
        assert_eq!(venn.circles[1].attr("color"), Some("#d9f2d9"));
    }

    #[test]
    fn classes_and_diagram_attributes() {
        let document = parse(
            "venn { class warm [color = \"#fff3bf\"]; size = 60; width = 900; A: 80% [class = warm]; }",
        )
        .unwrap();
        let venn = &document.venns[0];
        assert_eq!(venn.classes.len(), 1);
        assert_eq!(venn.classes[0].name, "warm");
        assert_eq!(venn.attrs[0].key, "size");
        assert_eq!(venn.attrs[1].key, "width");
        assert_eq!(venn.circles[0].attr("class"), Some("warm"));
    }

    #[test]
    fn center_can_be_a_circle_name() {
        let document = parse("venn { center; \"center\": 80%; center: 40%; }").unwrap();
        let venn = &document.venns[0];
        assert!(venn.center.name.is_none());
        assert_eq!(venn.circles.len(), 2);
        assert_eq!(venn.circles[0].name, "center");
        assert_eq!(venn.circles[0].size, Some(80.0));
    }

    #[test]
    fn class_can_be_a_circle_name() {
        let document = parse("venn { class; class [color = red]; class: 2%; }").unwrap();
        assert_eq!(document.venns[0].classes.len(), 0);
        assert_eq!(document.venns[0].circles.len(), 3);
    }

    #[test]
    fn several_venns_in_one_file() {
        let document = parse("venn a { X: 1%; } venn b { Y: 2%; }").unwrap();
        assert_eq!(document.venns.len(), 2);
        assert_eq!(document.venns[1].id.as_deref(), Some("b"));
    }

    #[test]
    fn errors_have_positions() {
        let err = parse("venn {\n  A: 10% \n}\n").unwrap_err();
        assert_eq!((err.line, err.column), (3, 1));
        assert!(err.message.contains("expected ';'"), "{err}");

        let err = parse("venn { A: -1%; }").unwrap_err();
        assert!(err.message.contains("greater than zero"), "{err}");

        let err = parse("venn { A: 0%; }").unwrap_err();
        assert!(err.message.contains("greater than zero"), "{err}");

        let err = parse("venn { A: nope; }").unwrap_err();
        assert!(err.message.contains("size"), "{err}");

        let err = parse("tree { }").unwrap_err();
        assert!(err.message.contains("\"venn\""), "{err}");

        let err = parse("venn { \"abc; }").unwrap_err();
        assert!(err.message.contains("unterminated string"), "{err}");
    }

    #[test]
    fn sizes_above_the_cap_are_errors_with_a_position() {
        assert!(parse("venn { A: 1000%; B [size = 1000]; }").is_ok());

        let err = parse("venn {\n  A: 1001%;\n}").unwrap_err();
        assert_eq!((err.line, err.column), (2, 6));
        assert!(err.message.contains("at most 1000%"), "{err}");

        let err = parse("venn {\n  A;\n  B [size = 5000%];\n}").unwrap_err();
        assert_eq!(err.line, 3);
        assert!(err.message.contains("at most 1000%"), "{err}");

        let err = parse("venn {\n  size = 2000;\n}").unwrap_err();
        assert_eq!(err.line, 2);

        let err = parse("venn {\n  class huge [size = 1e6];\n}").unwrap_err();
        assert_eq!(err.line, 2);

        let err = parse("venn {\n  center \"All\" [size = 1500];\n}").unwrap_err();
        assert_eq!(err.line, 2);
    }

    #[test]
    fn a_second_center_statement_is_an_error() {
        let err = parse("venn { center A; center B; }").unwrap_err();
        assert!(err.message.contains("only one center"), "{err}");
    }

    #[test]
    fn circles_do_not_nest() {
        let err = parse("venn { A { B; } }").unwrap_err();
        assert!(err.message.contains("expected ';'"), "{err}");
    }
}
