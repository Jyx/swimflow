//! The pie chart parser: source text -> [`ast::Document`].
//!
//! The grammar is small, so the source is scanned into a token list first and
//! then read by a recursive-descent parser. Every problem is reported with a
//! line and a column.
//!
//! ```text
//! document := pie*
//! pie      := 'pie' [name] '{' statement* '}'
//! statement:= 'root' [name] [attrs] ';'
//!           | 'legend' [attrs] ';'
//!           | 'class' name [attrs] ';'
//!           | word '=' value ';'
//!           | slice
//! slice    := name [ ':' number ] [attrs] ';'
//! attrs    := '[' [ attr ( ',' attr )* ] ']'
//! attr     := word [ '=' value ]
//! ```

use super::ast::{Attr, ClassDef, Document, LegendDecl, Pie, RootDecl, Slice};
use crate::plugin::treemap::parser::{ParseError, Spanned, Token, error, scan};

/// The parser.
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

    /// A name: a bare word or a quoted string.
    fn name(&mut self, what: &str) -> Result<String, ParseError> {
        match self.token().clone() {
            Token::Word(text) | Token::Str(text) => {
                self.advance();
                Ok(text)
            }
            other => self.fail(format!("expected {what}, found {}", other.describe())),
        }
    }

    /// The value after a colon. The tokenizer treats numbers as words, so the
    /// word is parsed as a number here. Negative, non-finite and malformed
    /// values are rejected with their position.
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
            if !self.is_word("pie") {
                return self.fail(format!(
                    "expected \"pie\", found {}",
                    self.token().describe()
                ));
            }
            self.advance();
            document.pies.push(self.pie()?);
        }
        Ok(document)
    }

    fn pie(&mut self) -> Result<Pie, ParseError> {
        let id = if *self.token() == Token::LBrace {
            None
        } else {
            Some(self.name("a pie name or '{'")?)
        };
        self.expect(&Token::LBrace)?;

        let mut pie = Pie {
            id,
            root: RootDecl::default(),
            legend: LegendDecl::default(),
            attrs: Vec::new(),
            classes: Vec::new(),
            slices: Vec::new(),
        };
        let mut seen_root = false;
        let mut seen_legend = false;

        loop {
            match self.token() {
                Token::RBrace => {
                    self.advance();
                    return Ok(pie);
                }
                Token::Eof => return self.fail("expected '}', found the end of the file"),
                _ => {}
            }

            // `class NAME [attrs] ;` is a reusable class definition. A lone
            // `class;` or `class [..];` is an ordinary slice called "class".
            if self.is_word("class") && matches!(self.ahead(), Token::Word(_) | Token::Str(_)) {
                let line = self.current().line;
                self.advance();
                let name = self.name("a class name")?;
                let attrs = self.attrs()?;
                self.expect(&Token::Semi)?;
                pie.classes.push(ClassDef { name, attrs, line });
                continue;
            }

            // `root [name] [attrs] ;` — but a lone `root;`, `root [..]` or
            // `root: 42;` is an ordinary slice that happens to be called "root".
            if self.is_word("root") && matches!(self.ahead(), Token::Word(_) | Token::Str(_)) {
                if seen_root {
                    return self.fail("a pie has only one root statement");
                }
                seen_root = true;
                pie.root.line = self.current().line;
                self.advance();
                pie.root.name = Some(self.name("a root name")?);
                pie.root.attrs = self.attrs()?;
                self.expect(&Token::Semi)?;
                continue;
            }

            // `legend [position = …, title = …];` places the legend block. It
            // is a statement only when its attribute list names a `position`
            // or a `title`, so `legend;`, `legend [color = red];` and
            // `legend: 42;` keep being ordinary slices called "legend".
            if self.is_word("legend") && self.legend_ahead() {
                if seen_legend {
                    return self.fail("a pie has only one legend statement");
                }
                seen_legend = true;
                pie.legend.line = self.current().line;
                self.advance();
                pie.legend.attrs = self.attrs()?;
                self.expect(&Token::Semi)?;
                continue;
            }

            // `word = value ;` is an attribute of the diagram.
            if matches!(self.token(), Token::Word(_)) && *self.ahead() == Token::Eq {
                let key = self.name("an attribute name")?;
                self.advance();
                let value = self.name("a value")?;
                self.expect(&Token::Semi)?;
                pie.attrs.push(Attr {
                    key,
                    value: Some(value),
                });
                continue;
            }

            let slice = self.slice()?;
            pie.slices.push(slice);
        }
    }

    fn slice(&mut self) -> Result<Slice, ParseError> {
        let line = self.current().line;
        let name = self.name("a slice name")?;
        let value = if *self.token() == Token::Colon {
            self.advance();
            Some(self.number()?)
        } else {
            None
        };
        let attrs = self.attrs()?;
        // A pie has exactly one level. A block would silently drop its
        // contents, so point at the sunburst instead.
        if *self.token() == Token::LBrace {
            return self
                .fail("a pie has one level of slices; use a sunburst (.sbrst) for a hierarchy");
        }
        self.expect(&Token::Semi)?;
        Ok(Slice {
            name,
            value,
            attrs,
            line,
        })
    }

    /// The token at `index`, clamped to the end of the file, so a look-ahead
    /// further than [`ahead`] can read it without going past the end.
    fn peek(&self, index: usize) -> Token {
        self.tokens[index.min(self.tokens.len() - 1)].token.clone()
    }

    /// Whether the `[..]` right in front of the cursor names a `position` or
    /// a `title` key, which is what separates a `legend` statement from a
    /// slice called "legend". The list is flat, so its tokens are read without
    /// consuming any of them.
    fn legend_ahead(&self) -> bool {
        let open = self.index + 1;
        if self.peek(open) != Token::LBracket {
            return false;
        }
        let mut index = open + 1;
        while index < self.tokens.len() {
            if self.peek(index) == Token::RBracket || self.peek(index) == Token::Semi {
                return false;
            }
            if matches!(self.peek(index), Token::Word(key)
                    if key.eq_ignore_ascii_case("position")
                        || key.eq_ignore_ascii_case("title"))
                && self.peek(index + 1) == Token::Eq
            {
                return true;
            }
            index += 1;
        }
        false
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

/// Parse a pie chart source.
pub fn parse(source: &str) -> Result<Document, ParseError> {
    let tokens = scan(source)?;
    Parser { tokens, index: 0 }.document()
}

#[cfg(test)]
mod tests {
    use super::super::ast::attr_value;
    use super::*;

    #[test]
    fn a_pie_with_values_and_attributes() {
        let document = parse(
            "pie \"Budget\" {\n  root \"Monthly\";\n  Rent: 1200;\n  Food: 600 [color = red];\n  Other;\n}\n",
        )
        .unwrap();
        assert_eq!(document.pies.len(), 1);
        let pie = &document.pies[0];
        assert_eq!(pie.id.as_deref(), Some("Budget"));
        assert_eq!(pie.root.name.as_deref(), Some("Monthly"));
        assert_eq!(pie.slices.len(), 3);
        assert_eq!(pie.slices[0].name, "Rent");
        assert_eq!(pie.slices[0].value, Some(1200.0));
        assert_eq!(pie.slices[1].attr("color"), Some("red"));
        assert_eq!(pie.slices[2].value, None);
    }

    #[test]
    fn numeric_names_and_values_are_unambiguous() {
        let document = parse("pie { 2024; 2024: 12; \"Q4: Europe\": 3.5; }").unwrap();
        let slices = &document.pies[0].slices;
        assert_eq!((slices[0].name.as_str(), slices[0].value), ("2024", None));
        assert_eq!(
            (slices[1].name.as_str(), slices[1].value),
            ("2024", Some(12.0))
        );
        assert_eq!(
            (slices[2].name.as_str(), slices[2].value),
            ("Q4: Europe", Some(3.5))
        );
    }

    #[test]
    fn class_definitions_and_class_attributes() {
        let document = parse(
            "pie { class warm [color = \"#fff3bf\"]; class cool [color = blue]; A: 1 [class = warm]; }",
        )
        .unwrap();
        let pie = &document.pies[0];
        assert_eq!(pie.classes.len(), 2);
        assert_eq!(pie.classes[0].name, "warm");
        assert_eq!(pie.slices[0].attr("class"), Some("warm"));
    }

    #[test]
    fn class_can_be_a_slice_name() {
        let document = parse("pie { class; class [color = red]; class: 2; }").unwrap();
        assert_eq!(document.pies[0].classes.len(), 0);
        assert_eq!(document.pies[0].slices.len(), 3);
    }

    #[test]
    fn root_can_be_a_slice_name() {
        let document = parse("pie { root; root [color = red]; root: 4; \"root\"; }").unwrap();
        assert_eq!(document.pies[0].slices.len(), 4);
        assert!(document.pies[0].root.name.is_none());
    }

    #[test]
    fn attributes_are_kept_in_order() {
        let document =
            parse("pie { A: 2 [color = \"#fff\", showvalue = false, href = x]; }").unwrap();
        let slice = &document.pies[0].slices[0];
        assert_eq!(slice.attr("color"), Some("#fff"));
        assert_eq!(slice.attr("showvalue"), Some("false"));
        assert_eq!(slice.attrs[1].key, "showvalue");
    }

    #[test]
    fn diagram_attributes_and_comments() {
        let document =
            parse("# a comment\npie {\n  donut = 0.5; // trailing\n  /* block */ A: 2;\n}\n")
                .unwrap();
        let pie = &document.pies[0];
        assert_eq!(pie.attrs[0].key, "donut");
        assert_eq!(pie.attrs[0].value.as_deref(), Some("0.5"));
        assert_eq!(pie.slices.len(), 1);
    }

    #[test]
    fn several_pies_in_one_file() {
        let document = parse("pie a { X: 1; } pie b { Y: 2; }").unwrap();
        assert_eq!(document.pies.len(), 2);
        assert_eq!(document.pies[1].id.as_deref(), Some("b"));
    }

    #[test]
    fn errors_have_positions() {
        let err = parse("pie {\n  A\n}\n").unwrap_err();
        assert_eq!((err.line, err.column), (3, 1));
        assert!(err.message.contains("expected ';'"), "{err}");

        let err = parse("pie { A: -1; }").unwrap_err();
        assert!(err.message.contains("negative"), "{err}");

        let err = parse("pie { A: nope; }").unwrap_err();
        assert!(err.message.contains("number"), "{err}");

        let err = parse("graph { }").unwrap_err();
        assert!(err.message.contains("\"pie\""), "{err}");

        let err = parse("pie { \"abc; }").unwrap_err();
        assert!(err.message.contains("unterminated string"), "{err}");
    }

    #[test]
    fn a_nested_block_is_rejected_with_a_hint() {
        let err = parse("pie {\n  A: 2 {\n    A1: 1;\n  }\n}").unwrap_err();
        assert!(err.message.contains("sunburst"), "{err}");
        assert_eq!((err.line, err.column), (2, 8), "{err}");
    }

    #[test]
    fn a_second_root_statement_is_an_error() {
        let err = parse("pie { root A; root B; }").unwrap_err();
        assert!(err.message.contains("only one root"), "{err}");
    }

    #[test]
    fn the_legend_statement_keeps_its_attributes() {
        let document =
            parse("pie { legend [position = right, title = \"By month\"]; A: 1; }").unwrap();
        let pie = &document.pies[0];
        assert_eq!(pie.legend.attrs.len(), 2);
        assert_eq!(attr_value(&pie.legend.attrs, "position"), Some("right"));
        assert_eq!(attr_value(&pie.legend.attrs, "title"), Some("By month"));
        assert_eq!(pie.legend.line, 1);
        assert_eq!(pie.slices.len(), 1);
    }

    #[test]
    fn legend_can_be_a_slice_name() {
        // A `legend` whose attribute list names neither `position` nor `title`
        // is an ordinary slice, as a lone `root` or `class` is.
        let document = parse("pie { legend; legend [color = red]; legend: 3; }").unwrap();
        let pie = &document.pies[0];
        assert_eq!(pie.legend.line, 0);
        assert!(pie.legend.attrs.is_empty());
        assert_eq!(pie.slices.len(), 3);
        assert_eq!(pie.slices[1].attr("color"), Some("red"));
    }

    #[test]
    fn a_second_legend_statement_is_an_error() {
        let err = parse("pie { legend [position = left]; legend [title = x]; }").unwrap_err();
        assert!(err.message.contains("only one legend"), "{err}");
    }
}
