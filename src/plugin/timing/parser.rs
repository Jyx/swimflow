//! The timing diagram parser: source text -> [`ast::Document`].
//!
//! The tokens are the treemap's (same words, strings and comments), so the
//! scanner is shared; the grammar is its own.
//!
//! ```text
//! document  := timing*
//! timing    := 'timing' [name] '{' statement* '}'
//! statement := 'class' name [attrs] ';'
//!            | word '=' value ';'                  # diagram attribute
//!            | 'clock' name [string] [ 'for' time ] [attrs] ';'
//!            | 'signal' name [string] [attrs] '{' segment* '}'
//!            | 'marker' name 'at' time [attrs] ';'
//!            | 'region' name 'from' time 'to' time [attrs] ';'
//! segment   := level [ 'for' time ] [attrs] ';'
//! level     := '0' | '1' | 'X' | 'Z' | string
//! attrs     := '[' [ attr ( ',' attr )* ] ']'
//! ```
//!
//! A time is a bare word that reads as a number (`12`, `.5`). A keyword
//! followed by `;`, `[` or `{` is a name. A level is `0`, `1`, `X` or `Z`
//! (the letters are case-insensitive) or a quoted string, which is a bus
//! value.

use super::ast::{Attr, ClassDef, Document, Kind, Level, Marker, Region, Segment, Signal, Timing};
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

    /// A time: a word that reads as a number. The range is checked by the
    /// model, which knows the line.
    fn time(&mut self, what: &str) -> Result<f64, ParseError> {
        let at = self.current().clone();
        let text = match self.token().clone() {
            Token::Word(text) => {
                self.advance();
                text
            }
            other => {
                return self.fail(format!("expected {what}, found {}", other.describe()));
            }
        };
        text.parse::<f64>().map_err(|_| ParseError {
            message: format!("expected {what}, found {text:?}"),
            line: at.line,
            column: at.column,
        })
    }

    /// One waveform level: `0`, `1`, `X`, `Z` or a quoted bus value.
    fn level(&mut self) -> Result<Level, ParseError> {
        if let Token::Word(word) = self.token() {
            let level = match word.as_str() {
                "0" => Some(Level::Low),
                "1" => Some(Level::High),
                _ if word.eq_ignore_ascii_case("X") => Some(Level::Unknown),
                _ if word.eq_ignore_ascii_case("Z") => Some(Level::HiZ),
                _ => None,
            };
            if let Some(level) = level {
                self.advance();
                return Ok(level);
            }
        } else if let Token::Str(text) = self.token() {
            let text = text.clone();
            self.advance();
            return Ok(Level::Bus(text));
        }
        self.fail(format!(
            "expected a level (0, 1, X, Z or a quoted value), found {}",
            self.token().describe()
        ))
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
            if !self.is_word("timing") {
                return self.fail(format!(
                    "expected \"timing\", found {}",
                    self.token().describe()
                ));
            }
            self.advance();
            document.timings.push(self.timing()?);
        }
        Ok(document)
    }

    fn timing(&mut self) -> Result<Timing, ParseError> {
        let id = if *self.token() == Token::LBrace {
            None
        } else {
            Some(self.name("a timing name or '{'")?)
        };
        self.expect(&Token::LBrace)?;
        let mut timing = Timing {
            id,
            ..Timing::default()
        };
        loop {
            match self.token() {
                Token::RBrace => {
                    self.advance();
                    return Ok(timing);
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
                timing.classes.push(ClassDef { name, attrs, line });
            } else if matches!(self.token(), Token::Word(_)) && *self.ahead() == Token::Eq {
                let key = self.name("an attribute name")?;
                self.advance();
                let value = self.name("an attribute value")?;
                self.expect(&Token::Semi)?;
                timing.attrs.push(Attr {
                    key,
                    value: Some(value),
                });
            } else if self.is_keyword("clock") {
                timing.body.push(self.clock()?);
            } else if self.is_keyword("signal") {
                timing.body.push(self.signal()?);
            } else if self.is_keyword("marker") {
                timing.markers.push(self.marker()?);
            } else if self.is_keyword("region") {
                timing.regions.push(self.region()?);
            } else {
                return self.fail(format!(
                    "expected \"class\", \"clock\", \"signal\", \"marker\", \"region\" \
                     or an attribute, found {}",
                    self.token().describe()
                ));
            }
        }
    }

    /// `clock NAME [string] [for time] [attrs] ;`
    fn clock(&mut self) -> Result<Signal, ParseError> {
        let line = self.current().line;
        self.advance();
        let name = self.name("a clock name")?;
        let label = match self.token().clone() {
            Token::Str(text) => {
                self.advance();
                Some(text)
            }
            _ => None,
        };
        let span = if self.is_word("for") {
            self.advance();
            Some(self.time("a span")?)
        } else {
            None
        };
        let attrs = self.attrs()?;
        self.expect(&Token::Semi)?;
        Ok(Signal {
            kind: Kind::Clock,
            name,
            label,
            span,
            attrs,
            segments: Vec::new(),
            line,
        })
    }

    /// `signal NAME [string] [attrs] { segment* }`
    fn signal(&mut self) -> Result<Signal, ParseError> {
        let line = self.current().line;
        self.advance();
        let name = self.name("a signal name")?;
        let label = match self.token().clone() {
            Token::Str(text) => {
                self.advance();
                Some(text)
            }
            _ => None,
        };
        let attrs = self.attrs()?;
        if *self.token() != Token::LBrace {
            return self.fail(format!(
                "expected '{{' with the waveform of {name:?}, found {}",
                self.token().describe()
            ));
        }
        self.advance();
        let mut segments = Vec::new();
        loop {
            match self.token() {
                Token::RBrace => {
                    self.advance();
                    break;
                }
                Token::Eof => return self.fail("expected '}', found the end of the file"),
                _ => segments.push(self.segment()?),
            }
        }
        Ok(Signal {
            kind: Kind::Wave,
            name,
            label,
            span: None,
            attrs,
            segments,
            line,
        })
    }

    /// `level [for time] ;`
    fn segment(&mut self) -> Result<Segment, ParseError> {
        let line = self.current().line;
        let level = self.level()?;
        let duration = if self.is_word("for") {
            self.advance();
            Some(self.time("a duration")?)
        } else {
            None
        };
        let attrs = self.attrs()?;
        self.expect(&Token::Semi)?;
        Ok(Segment {
            level,
            duration,
            attrs,
            line,
        })
    }

    /// `marker NAME at TIME [attrs] ;`
    fn marker(&mut self) -> Result<Marker, ParseError> {
        let line = self.current().line;
        self.advance();
        let name = self.name("a marker name")?;
        if !self.is_word("at") {
            return self.fail(format!(
                "expected \"at\", found {}",
                self.token().describe()
            ));
        }
        self.advance();
        let at = self.time("a time")?;
        let attrs = self.attrs()?;
        self.expect(&Token::Semi)?;
        Ok(Marker {
            name,
            at,
            attrs,
            line,
        })
    }
}

impl Parser {
    fn word(&mut self, word: &str) -> Result<(), ParseError> {
        if self.is_word(word) {
            self.advance();
            Ok(())
        } else {
            self.fail(format!(
                "expected \"{word}\", found {}",
                self.token().describe()
            ))
        }
    }

    /// `region NAME from TIME to TIME [attrs] ;`
    fn region(&mut self) -> Result<Region, ParseError> {
        let line = self.current().line;
        self.advance();
        let name = self.name("a region name")?;
        self.word("from")?;
        let from = self.time("a time")?;
        self.word("to")?;
        let to = self.time("a time")?;
        let attrs = self.attrs()?;
        self.expect(&Token::Semi)?;
        Ok(Region {
            name,
            from,
            to,
            attrs,
            line,
        })
    }
}

/// Parse a timing diagram source file.
pub fn parse(source: &str) -> Result<Document, ParseError> {
    let tokens = scan(source)?;
    Parser { tokens, index: 0 }.document()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(source: &str) -> Timing {
        parse(source).expect("parse").timings.remove(0)
    }

    #[test]
    fn clocks_signals_and_markers_parse() {
        let t = one(
            "timing \"SPI\" {\n  unit = ns;\n  class idle [color = \"#888888\"];\n  \
             clock SCLK [period = 2];\n  signal CS \"Chip select\" { 1 for 1; 0 for 8; }\n  \
             marker \"START\" at 2;\n}",
        );
        assert_eq!(t.id.as_deref(), Some("SPI"));
        assert_eq!(t.attrs.len(), 1);
        assert_eq!(t.classes.len(), 1);
        assert_eq!(t.body.len(), 2);
        assert_eq!(t.markers.len(), 1);
        assert!(matches!(t.body[0].kind, Kind::Clock));
        assert!(matches!(t.body[1].kind, Kind::Wave));
        assert_eq!(t.body[1].segments.len(), 2);
        assert_eq!(t.markers[0].name, "START");
    }

    #[test]
    fn a_segment_duration_defaults_to_one_tick() {
        let t = one("timing { signal A { 0; 1 for 2; \"0xA5\"; X; Z; } }");
        let segments = &t.body[0].segments;
        assert_eq!(segments[0].duration, None);
        assert_eq!(segments[1].duration, Some(2.0));
        assert!(matches!(segments[2].level, Level::Bus(_)));
        assert!(matches!(segments[3].level, Level::Unknown));
        assert!(matches!(segments[4].level, Level::HiZ));
    }

    #[test]
    fn the_letters_are_case_insensitive() {
        let t = one("timing { signal A { x for 1; z; } }");
        assert!(matches!(t.body[0].segments[0].level, Level::Unknown));
        assert!(matches!(t.body[0].segments[1].level, Level::HiZ));
    }

    #[test]
    fn several_timings_in_one_file() {
        let document = parse("timing a { signal A { 0; } } timing b { clock C; }").unwrap();
        assert_eq!(document.timings.len(), 2);
        assert_eq!(document.timings[1].id.as_deref(), Some("b"));
    }

    #[test]
    fn problems_are_reported_with_a_position() {
        let err = parse("timing { signal A { 2; } }").unwrap_err();
        assert!(err.message.contains("level"), "{err}");
        assert_eq!((err.line, err.column), (1, 21));

        let err = parse("timing { signal A; }").unwrap_err();
        assert!(err.message.contains("waveform"), "{err}");

        let err = parse("timing { signal A { 0 for; } }").unwrap_err();
        assert!(err.message.contains("duration"), "{err}");

        let err = parse("timing { marker A 2; }").unwrap_err();
        assert!(err.message.contains("\"at\""), "{err}");

        let err = parse("timing { task A; }").unwrap_err();
        assert!(err.message.contains("expected"), "{err}");

        assert!(parse("timing").is_err());
        assert!(parse("timing { signal A { 0; }").is_err());
    }

    #[test]
    fn regions_and_segment_attributes_parse() {
        let t = one(
            "timing { region \"Address\" from 6 to 12 [color = red, signals = \"A, B\"]; \
             signal A { \"0x48\" for 4 [buscolor = \"#ccffcc\"]; 0; } }",
        );
        assert_eq!(t.regions.len(), 1);
        assert_eq!(t.regions[0].name, "Address");
        assert_eq!((t.regions[0].from, t.regions[0].to), (6.0, 12.0));
        assert_eq!(t.regions[0].attrs.len(), 2);
        assert_eq!(t.body[0].segments[0].attrs[0].key, "buscolor");
        assert!(t.body[0].segments[1].attrs.is_empty());
        let err = parse("timing { region R from 1 until 2; }").unwrap_err();
        assert!(err.message.contains("\"to\""), "{err:?}");
    }

    #[test]
    fn a_keyword_may_name_a_signal() {
        // The keywords are only keywords in front of their statement; after
        // `signal` or `marker` any word is a name.
        let t = one("timing { signal signal { 0; } marker marker at 1; }");
        assert_eq!(t.body[0].name, "signal");
        assert!(matches!(t.body[0].kind, Kind::Wave));
        assert_eq!(t.markers[0].name, "marker");
    }
}
