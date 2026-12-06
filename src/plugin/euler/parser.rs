//! The euler diagram parser: source text -> [`ast::Document`].
//!
//! The scanner is the treemap's (same words, strings, comments, numbers and
//! punctuation), so it is shared; the grammar is its own.
//!
//! ```text
//! document := euler*
//! euler    := 'euler' [name] '{' statement* '}'
//! statement:= 'class' name [attrs] ';'
//!           | word '=' value ';'
//!           | 'overlap' name ( ',' name )+ '{' set '}' [ ';' ]
//!           | 'disjoint' name ( ',' name )+ ';'
//!           | set
//! set      := name [ ':' number [ '%' ] ] [attrs] ( ';' | '{' scope* '}' )
//! scope    := set | 'overlap' name ( ',' name )+ '{' set '}' [ ';' ]
//!           | 'disjoint' name ( ',' name )+ ';'
//! attrs    := '[' [ attr ( ',' attr )* ] ']'
//! attr     := word [ '=' value ]
//! ```
//!
//! A set with a braced body contains the sets inside it. A set that ends in
//! `;` is a leaf. The optional percentage after a colon is a size, just as in
//! the venn DSL; the `%` only makes the intent explicit. Inside a block, an
//! `overlap A, B { ... }` statement makes sibling sets share a region and puts
//! the named set in that region. The syntax accepts more than two sets; the
//! geometry backend validates whether those relationships are representable.

use super::ast::{Attr, ClassDef, Disjoint, Document, Euler, Overlap, Set};
use crate::plugin::treemap::parser::{ParseError, Spanned, Token, error, scan};

/// How deeply sets may nest.
const MAX_DEPTH: usize = 200;

/// The sets and relationship statements found in one braced scope.
type Scope = (Vec<Set>, Vec<Overlap>, Vec<Disjoint>);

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

    /// The value after a colon: a non-negative decimal with an optional `%`.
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
        Ok(value)
    }

    fn document(&mut self) -> Result<Document, ParseError> {
        let mut document = Document::default();
        while *self.token() != Token::Eof {
            if !self.is_word("euler") {
                return self.fail(format!(
                    "expected \"euler\", found {}",
                    self.token().describe()
                ));
            }
            self.advance();
            document.eulers.push(self.euler()?);
        }
        Ok(document)
    }

    fn euler(&mut self) -> Result<Euler, ParseError> {
        let id = if *self.token() == Token::LBrace {
            None
        } else {
            Some(self.name("an euler name or '{'")?)
        };
        self.expect(&Token::LBrace)?;

        let mut euler = Euler {
            id,
            attrs: Vec::new(),
            classes: Vec::new(),
            sets: Vec::new(),
            overlaps: Vec::new(),
            disjoints: Vec::new(),
        };

        loop {
            match self.token() {
                Token::RBrace => {
                    self.advance();
                    return Ok(euler);
                }
                Token::Eof => return self.fail("expected '}', found the end of the file"),
                _ => {}
            }

            // `class NAME [attrs] ;` is a reusable class definition. A lone
            // `class;`, `class [..];` or `class: 2%;` is an ordinary set.
            if self.is_word("class") && matches!(self.ahead(), Token::Word(_) | Token::Str(_)) {
                let line = self.current().line;
                self.advance();
                let name = self.name("a class name")?;
                let attrs = self.attrs()?;
                self.expect(&Token::Semi)?;
                euler.classes.push(ClassDef { name, attrs, line });
                continue;
            }

            // `word = value ;` is an attribute of the diagram.
            if matches!(self.token(), Token::Word(_)) && *self.ahead() == Token::Eq {
                let key = self.name("an attribute name")?;
                self.advance();
                let value = self.name("a value")?;
                self.expect(&Token::Semi)?;
                euler.attrs.push(Attr {
                    key,
                    value: Some(value),
                });
                continue;
            }

            // `overlap A, B, ... { ... }` makes sibling sets share a region.
            // A set called "overlap" is written with a size or attributes.
            if self.is_overlap_statement() {
                euler.overlaps.push(self.overlap(1)?);
                continue;
            }
            if self.is_disjoint_statement() {
                euler.disjoints.push(self.disjoint()?);
                continue;
            }

            euler.sets.push(self.set(1)?);
        }
    }

    fn is_overlap_statement(&self) -> bool {
        (self.is_word("overlap") || self.is_word("overlaps"))
            && matches!(self.ahead(), Token::Word(_) | Token::Str(_))
    }

    fn is_disjoint_statement(&self) -> bool {
        self.is_word("disjoint") && matches!(self.ahead(), Token::Word(_) | Token::Str(_))
    }

    /// The overlap statements and sets up to the closing brace (which is
    /// consumed).
    fn scope(&mut self, depth: usize) -> Result<Scope, ParseError> {
        let mut sets = Vec::new();
        let mut overlaps = Vec::new();
        let mut disjoints = Vec::new();
        loop {
            match self.token() {
                Token::RBrace => {
                    self.advance();
                    return Ok((sets, overlaps, disjoints));
                }
                Token::Eof => return self.fail("expected '}', found the end of the file"),
                _ if self.is_overlap_statement() => overlaps.push(self.overlap(depth)?),
                _ if self.is_disjoint_statement() => disjoints.push(self.disjoint()?),
                _ => sets.push(self.set(depth)?),
            }
        }
    }

    /// `overlap A, B, ... { Region } ;` (the keyword is consumed).
    fn overlap(&mut self, depth: usize) -> Result<Overlap, ParseError> {
        let line = self.current().line;
        self.advance();
        let first = self.name("a set name")?;
        self.expect(&Token::Comma)?;
        let second = self.name("a set name")?;
        let mut members = vec![first, second];
        while *self.token() == Token::Comma {
            self.advance();
            members.push(self.name("a set name")?);
        }
        self.expect(&Token::LBrace)?;
        let region = self.set(depth)?;
        self.expect(&Token::RBrace)?;
        if *self.token() == Token::Semi {
            self.advance();
        }
        Ok(Overlap {
            members,
            region,
            line,
        })
    }

    /// `disjoint A, B, ... ;` (the keyword is consumed).
    fn disjoint(&mut self) -> Result<Disjoint, ParseError> {
        let line = self.current().line;
        self.advance();
        let first = self.name("a set name")?;
        self.expect(&Token::Comma)?;
        let second = self.name("a set name")?;
        let mut members = vec![first, second];
        while *self.token() == Token::Comma {
            self.advance();
            members.push(self.name("a set name")?);
        }
        self.expect(&Token::Semi)?;
        Ok(Disjoint { members, line })
    }

    fn set(&mut self, depth: usize) -> Result<Set, ParseError> {
        if depth > MAX_DEPTH {
            return self.fail(format!("sets are nested more than {MAX_DEPTH} levels deep"));
        }
        let line = self.current().line;
        let name = self.name("a set name")?;
        let size = if *self.token() == Token::Colon {
            self.advance();
            Some(self.percent()?)
        } else {
            None
        };
        let attrs = self.attrs()?;
        let (children, overlaps, disjoints) = match self.token() {
            Token::Semi => {
                self.advance();
                (Vec::new(), Vec::new(), Vec::new())
            }
            Token::LBrace => {
                self.advance();
                self.scope(depth + 1)?
            }
            other => {
                let found = other.describe();
                return self.fail(format!("expected ';' or '{{', found {found}"));
            }
        };
        Ok(Set {
            name,
            size,
            attrs,
            children,
            overlaps,
            disjoints,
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

/// Parse an euler diagram source.
pub fn parse(source: &str) -> Result<Document, ParseError> {
    let tokens = scan(source)?;
    Parser { tokens, index: 0 }.document()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_sets_sizes_and_classes() {
        let document = parse(
            "euler \"Animals\" {\n  class warm [color = \"#fff3bf\"];\n  Animals {\n    Mammals: 80% [class = warm] {\n      Dogs: 40%;\n      Cats;\n    }\n    Birds;\n  }\n}\n",
        )
        .unwrap();
        assert_eq!(document.eulers.len(), 1);
        let euler = &document.eulers[0];
        assert_eq!(euler.id.as_deref(), Some("Animals"));
        assert_eq!(euler.classes.len(), 1);
        assert_eq!(euler.sets.len(), 1);
        let animals = &euler.sets[0];
        assert_eq!(animals.name, "Animals");
        assert_eq!(animals.children.len(), 2);
        let mammals = &animals.children[0];
        assert_eq!(mammals.size, Some(80.0));
        assert_eq!(mammals.attr("class"), Some("warm"));
        assert_eq!(mammals.children[0].size, Some(40.0));
        assert_eq!(mammals.children[1].size, None);
    }

    #[test]
    fn diagram_attributes_and_class_names() {
        let document = parse("euler { size = 60; width = 900; A: 80%; }").unwrap();
        let euler = &document.eulers[0];
        assert_eq!(euler.attrs[0].key, "size");
        assert_eq!(euler.attrs[1].key, "width");
        assert_eq!(euler.sets[0].size, Some(80.0));
    }

    #[test]
    fn class_can_be_a_set_name() {
        let document = parse("euler { class; class [color = red]; class: 2%; }").unwrap();
        assert_eq!(document.eulers[0].classes.len(), 0);
        assert_eq!(document.eulers[0].sets.len(), 3);
    }

    #[test]
    fn overlap_statements_belong_to_their_scope() {
        let document = parse(
            "euler { Root { A: 70%; B: 70%; overlap A, B { Both; } C; } overlap Root, Other { Shared: 20%; } Other; }",
        )
        .unwrap();
        let euler = &document.eulers[0];
        assert_eq!(euler.overlaps.len(), 1);
        assert_eq!(euler.overlaps[0].members, ["Root", "Other"]);
        assert_eq!(euler.sets[0].overlaps.len(), 1);
        assert_eq!(euler.sets[0].overlaps[0].members, ["A", "B"]);
    }

    #[test]
    fn an_overlap_can_have_more_than_two_members() {
        let document = parse("euler { A; B; C; overlap A, B, C { All; } }").unwrap();
        let euler = &document.eulers[0];
        assert_eq!(euler.overlaps[0].members, ["A", "B", "C"]);
    }

    #[test]
    fn an_overlap_needs_at_least_two_members() {
        let err = parse("euler { A; overlap A { Both; } }").unwrap_err();
        assert!(err.message.contains("expected ','"), "{err}");
    }

    #[test]
    fn disjoint_statements_belong_to_their_scope() {
        let document =
            parse("euler { Root { A; B; disjoint A, B; } disjoint Root, Other; Other; }").unwrap();
        let euler = &document.eulers[0];
        assert_eq!(euler.disjoints[0].members, ["Root", "Other"]);
        assert_eq!(euler.sets[0].disjoints[0].members, ["A", "B"]);
    }

    #[test]
    fn overlaps_is_an_alias_and_overlap_can_be_a_set_name() {
        let document =
            parse("euler { A; B; overlaps A, B { Both; } overlap; overlap [color = red]; }")
                .unwrap();
        let euler = &document.eulers[0];
        assert_eq!(euler.overlaps.len(), 1);
        assert_eq!(euler.sets.len(), 4);
    }

    #[test]
    fn several_eulers_in_one_file() {
        let document = parse("euler a { X; } euler b { Y; }").unwrap();
        assert_eq!(document.eulers.len(), 2);
        assert_eq!(document.eulers[1].id.as_deref(), Some("b"));
    }

    #[test]
    fn errors_have_positions() {
        let err = parse("euler {\n  A: 10% \n}\n").unwrap_err();
        assert_eq!((err.line, err.column), (3, 1));
        assert!(err.message.contains("expected ';' or '{'"), "{err}");

        let err = parse("euler { A: -1%; }").unwrap_err();
        assert!(err.message.contains("greater than zero"), "{err}");

        let err = parse("euler { A: 0%; }").unwrap_err();
        assert!(err.message.contains("greater than zero"), "{err}");

        let err = parse("euler { A: nope; }").unwrap_err();
        assert!(err.message.contains("size"), "{err}");

        let err = parse("venn { }").unwrap_err();
        assert!(err.message.contains("\"euler\""), "{err}");

        let err = parse("euler { \"abc; }").unwrap_err();
        assert!(err.message.contains("unterminated string"), "{err}");
    }

    #[test]
    fn sets_need_a_terminator() {
        let err = parse("euler { A }").unwrap_err();
        assert!(err.message.contains("expected ';' or '{'"), "{err}");
    }
}
