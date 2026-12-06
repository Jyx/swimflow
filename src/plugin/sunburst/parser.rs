//! The sunburst diagram parser: source text -> [`ast::Document`].
//!
//! The grammar is small, so the source is scanned into a token list first and
//! then read by a recursive-descent parser. Every problem is reported with a
//! line and a column.
//!
//! ```text
//! document := sunburst*
//! sunburst  := 'sunburst' [name] '{' statement* '}'
//! statement:= 'root' [name] [attrs] ( ';' | '{' node* '}' )
//!           | word '=' value ';'
//!           | node
//! node     := name [ ':' number ] [attrs] ( ';' | '{' node* '}' )
//! attrs    := '[' [ attr ( ',' attr )* ] ']'
//! attr     := word [ '=' value ]
//! ```

use super::ast::{Attr, ClassDef, Document, Node, RootDecl, Sunburst};
use crate::plugin::treemap::parser::{ParseError, Spanned, Token, error, scan};

/// How deeply nodes may nest.
const MAX_DEPTH: usize = 200;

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
            if !self.is_word("sunburst") {
                return self.fail(format!(
                    "expected \"sunburst\", found {}",
                    self.token().describe()
                ));
            }
            self.advance();
            document.sunbursts.push(self.sunburst()?);
        }
        Ok(document)
    }

    fn sunburst(&mut self) -> Result<Sunburst, ParseError> {
        let id = if *self.token() == Token::LBrace {
            None
        } else {
            Some(self.name("a sunburst name or '{'")?)
        };
        self.expect(&Token::LBrace)?;

        let mut sunburst = Sunburst {
            id,
            root: RootDecl::default(),
            attrs: Vec::new(),
            classes: Vec::new(),
            children: Vec::new(),
        };
        let mut seen_root = false;

        loop {
            match self.token() {
                Token::RBrace => {
                    self.advance();
                    return Ok(sunburst);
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
                sunburst.classes.push(ClassDef { name, attrs, line });
                continue;
            }

            // `root [name] [attrs] ;` — but a lone `root;`, `root [..]` or
            // `root: 42;` is an ordinary node that happens to be called "root".
            if self.is_word("root")
                && matches!(self.ahead(), Token::Word(_) | Token::Str(_) | Token::LBrace)
            {
                if seen_root {
                    return self.fail("a sunburst has only one root statement");
                }
                seen_root = true;
                sunburst.root.line = self.current().line;
                self.advance();
                if matches!(self.token(), Token::Word(_) | Token::Str(_)) {
                    sunburst.root.name = Some(self.name("a root name")?);
                }
                sunburst.root.attrs = self.attrs()?;
                match self.token() {
                    Token::Semi => {
                        self.advance();
                    }
                    Token::LBrace => {
                        self.advance();
                        let children = self.children(1)?;
                        sunburst.children.extend(children);
                    }
                    other => {
                        let found = other.describe();
                        return self.fail(format!("expected ';' or '{{', found {found}"));
                    }
                }
                continue;
            }

            // `word = value ;` is an attribute of the diagram.
            if matches!(self.token(), Token::Word(_)) && *self.ahead() == Token::Eq {
                let key = self.name("an attribute name")?;
                self.advance();
                let value = self.name("a value")?;
                self.expect(&Token::Semi)?;
                sunburst.attrs.push(Attr {
                    key,
                    value: Some(value),
                });
                continue;
            }

            let node = self.node(1)?;
            sunburst.children.push(node);
        }
    }

    /// The nodes up to the closing brace (which is consumed).
    fn children(&mut self, depth: usize) -> Result<Vec<Node>, ParseError> {
        let mut nodes = Vec::new();
        loop {
            match self.token() {
                Token::RBrace => {
                    self.advance();
                    return Ok(nodes);
                }
                Token::Eof => return self.fail("expected '}', found the end of the file"),
                _ => nodes.push(self.node(depth)?),
            }
        }
    }

    fn node(&mut self, depth: usize) -> Result<Node, ParseError> {
        if depth > MAX_DEPTH {
            return self.fail(format!(
                "nodes are nested more than {MAX_DEPTH} levels deep"
            ));
        }
        let line = self.current().line;
        let name = self.name("a node name")?;
        let value = if *self.token() == Token::Colon {
            self.advance();
            Some(self.number()?)
        } else {
            None
        };
        let attrs = self.attrs()?;
        let children = match self.token() {
            Token::Semi => {
                self.advance();
                Vec::new()
            }
            Token::LBrace => {
                self.advance();
                self.children(depth + 1)?
            }
            other => {
                let found = other.describe();
                return self.fail(format!("expected ';' or '{{', found {found}"));
            }
        };
        Ok(Node {
            name,
            value,
            attrs,
            children,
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

/// Parse a sunburst diagram source.
pub fn parse(source: &str) -> Result<Document, ParseError> {
    let tokens = scan(source)?;
    Parser { tokens, index: 0 }.document()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sunburst_with_values_and_nested_children() {
        let document = parse(
            "sunburst \"Budget\" {\n  root \"Monthly budget\";\n  Housing: 1500 {\n    Rent: 1000;\n    Utilities: 500;\n  }\n  Food: 600;\n  Savings;\n}\n",
        )
        .unwrap();
        assert_eq!(document.sunbursts.len(), 1);
        let sunburst = &document.sunbursts[0];
        assert_eq!(sunburst.id.as_deref(), Some("Budget"));
        assert_eq!(sunburst.root.name.as_deref(), Some("Monthly budget"));
        assert_eq!(sunburst.children.len(), 3);
        let housing = &sunburst.children[0];
        assert_eq!(housing.name, "Housing");
        assert_eq!(housing.value, Some(1500.0));
        assert_eq!(housing.children[0].value, Some(1000.0));
        assert_eq!(sunburst.children[2].value, None);
    }

    #[test]
    fn numeric_names_and_values_are_unambiguous() {
        let document = parse("sunburst { 2024; 2024: 12; \"Q4: Europe\": 3.5; }").unwrap();
        let children = &document.sunbursts[0].children;
        assert_eq!(
            (children[0].name.as_str(), children[0].value),
            ("2024", None)
        );
        assert_eq!(
            (children[1].name.as_str(), children[1].value),
            ("2024", Some(12.0))
        );
        assert_eq!(
            (children[2].name.as_str(), children[2].value),
            ("Q4: Europe", Some(3.5))
        );
    }

    #[test]
    fn class_definitions_and_class_attributes() {
        let document = parse(
            "sunburst { class warm [color = \"#fff3bf\"]; class cool [color = blue]; A: 1 [class = warm]; }",
        )
        .unwrap();
        let sunburst = &document.sunbursts[0];
        assert_eq!(sunburst.classes.len(), 2);
        assert_eq!(sunburst.classes[0].name, "warm");
        assert_eq!(sunburst.classes[0].attrs[0].key, "color");
        assert_eq!(sunburst.children[0].attr("class"), Some("warm"));
    }

    #[test]
    fn class_can_be_a_node_name() {
        let document = parse("sunburst { class; class [color = red]; class: 2; }").unwrap();
        assert_eq!(document.sunbursts[0].classes.len(), 0);
        assert_eq!(document.sunbursts[0].children.len(), 3);
    }

    #[test]
    fn attributes_are_kept_in_order() {
        let document =
            parse("sunburst { A: 2 [color = \"#fff\", showvalue = false, href = x]; }").unwrap();
        let node = &document.sunbursts[0].children[0];
        assert_eq!(node.attr("color"), Some("#fff"));
        assert_eq!(node.attr("showvalue"), Some("false"));
        assert_eq!(node.attr("href"), Some("x"));
        assert_eq!(node.attrs[1].key, "showvalue");
    }

    #[test]
    fn diagram_attributes_and_comments() {
        let document =
            parse("# a comment\nsunburst {\n  width = 400; // trailing\n  /* block */ A: 2;\n}\n")
                .unwrap();
        let sunburst = &document.sunbursts[0];
        assert_eq!(sunburst.attrs[0].key, "width");
        assert_eq!(sunburst.attrs[0].value.as_deref(), Some("400"));
        assert_eq!(sunburst.children.len(), 1);
    }

    #[test]
    fn root_can_be_a_node_name() {
        let document = parse("sunburst { root; root [color = red]; root: 4; \"root\"; }").unwrap();
        assert_eq!(document.sunbursts[0].children.len(), 4);
        assert!(document.sunbursts[0].root.name.is_none());
    }

    #[test]
    fn root_with_braces_adds_children() {
        let document = parse("sunburst { root R { A: 1; B: 2; } }").unwrap();
        assert_eq!(document.sunbursts[0].root.name.as_deref(), Some("R"));
        assert_eq!(document.sunbursts[0].children.len(), 2);
    }

    #[test]
    fn several_sunbursts_in_one_file() {
        let document = parse("sunburst a { X: 1; } sunburst b { Y: 2; }").unwrap();
        assert_eq!(document.sunbursts.len(), 2);
        assert_eq!(document.sunbursts[1].id.as_deref(), Some("b"));
    }

    #[test]
    fn errors_have_positions() {
        let err = parse("sunburst {\n  A\n}\n").unwrap_err();
        assert_eq!((err.line, err.column), (3, 1));
        assert!(err.message.contains("expected ';'"), "{err}");

        let err = parse("sunburst { A: -1; }").unwrap_err();
        assert!(err.message.contains("negative"), "{err}");

        let err = parse("sunburst { A: nope; }").unwrap_err();
        assert!(err.message.contains("number"), "{err}");

        let err = parse("graph { }").unwrap_err();
        assert!(err.message.contains("\"sunburst\""), "{err}");

        let err = parse("sunburst { \"abc; }").unwrap_err();
        assert!(err.message.contains("unterminated string"), "{err}");
    }

    #[test]
    fn a_second_root_statement_is_an_error() {
        let err = parse("sunburst { root A; root B; }").unwrap_err();
        assert!(err.message.contains("only one root"), "{err}");
    }

    #[test]
    fn excessive_nesting_is_an_error_not_a_crash() {
        let mut source = String::from("sunburst { ");
        for _ in 0..300 {
            source.push_str("A { ");
        }
        let err = parse(&source).unwrap_err();
        assert!(err.message.contains("nested"), "{err}");
    }
}
