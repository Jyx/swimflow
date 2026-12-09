//! The sequence diagram model: the AST with participants resolved.
//!
//! Messages refer to participants by name or by alias; the model replaces
//! those names with indices into a flat participant list, which is what the
//! layout needs.

use std::collections::BTreeMap;

use super::ast::{self, BlockKind, MessageKind};

/// A resolved sequence diagram.
#[derive(Debug, Clone)]
pub struct Diagram {
    /// The diagram id (the block name, or `default`).
    pub id: String,
    /// The participants, in order of first appearance.
    pub participants: Vec<Participant>,
    /// The statements of the diagram.
    pub items: Vec<Item>,
}

/// A participant (a lifeline).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Participant {
    /// The display name.
    pub name: String,
    /// The optional alias.
    pub alias: Option<String>,
    /// The attributes the renderer reads (`color`, `linecolor`, `textcolor`).
    pub attrs: ast::Attrs,
}

/// A statement of a resolved diagram.
#[derive(Debug, Clone)]
pub enum Item {
    Message(Message),
    Note(Note),
    Block(Block),
}

/// A message between two participants.
#[derive(Debug, Clone)]
pub struct Message {
    /// Index of the sender.
    pub from: usize,
    /// Index of the receiver.
    pub to: usize,
    pub kind: MessageKind,
    pub text: String,
    /// The attributes the renderer reads (`color`, `linecolor`, `textcolor`).
    pub attrs: ast::Attrs,
}

/// A note over one or more participants.
#[derive(Debug, Clone)]
pub struct Note {
    /// The participants the note covers.
    pub over: Vec<usize>,
    pub text: String,
    /// The attributes of the note; kept, not drawn yet.
    pub attrs: ast::Attrs,
}

/// A frame grouping statements.
#[derive(Debug, Clone)]
pub struct Block {
    pub kind: BlockKind,
    pub label: Option<String>,
    pub items: Vec<Item>,
    /// The `else`/`and` branches of an `alt`/`par` frame.
    pub branches: Vec<Block>,
}

/// A resolved document.
#[derive(Debug, Clone)]
pub struct Document {
    pub diagrams: Vec<Diagram>,
    /// Non-fatal problems found while resolving.
    pub warnings: Vec<String>,
}

/// Resolve an AST document into a model.
pub fn build(ast: &ast::Document) -> Document {
    let mut document = Document {
        diagrams: Vec::new(),
        warnings: Vec::new(),
    };

    for (index, diagram) in ast.diagrams.iter().enumerate() {
        let id = diagram.id.clone().unwrap_or_else(|| {
            if index == 0 {
                "default".to_string()
            } else {
                format!("diagram{index}")
            }
        });
        let mut builder = Builder {
            participants: Vec::new(),
            by_name: BTreeMap::new(),
            warnings: Vec::new(),
        };

        // Declared participants come first, in declaration order.
        for item in &diagram.items {
            if let ast::Item::Participant(declaration) = item {
                builder.declare(
                    &declaration.name,
                    declaration.alias.clone(),
                    declaration.attrs.clone(),
                );
            }
        }
        let items = builder.items(&diagram.items);

        document.warnings.append(&mut builder.warnings);
        document.diagrams.push(Diagram {
            id,
            participants: builder.participants,
            items,
        });
    }

    document
}

/// Resolves participant names while walking the statements.
struct Builder {
    participants: Vec<Participant>,
    by_name: BTreeMap<String, usize>,
    warnings: Vec<String>,
}

impl Builder {
    /// Declare a participant. A repeated declaration keeps the first
    /// position but may add the look of the participant.
    fn declare(&mut self, name: &str, alias: Option<String>, attrs: ast::Attrs) -> usize {
        let key = name.to_ascii_lowercase();
        if let Some(&index) = self.by_name.get(&key) {
            if !attrs.is_empty() {
                self.participants[index].attrs = attrs;
            }
            return index;
        }
        let index = self.participants.len();
        self.participants.push(Participant {
            name: name.to_string(),
            alias: alias.clone(),
            attrs,
        });
        self.by_name.insert(key, index);
        if let Some(alias) = alias {
            self.by_name.insert(alias.to_ascii_lowercase(), index);
        }
        index
    }

    /// Resolve a name, adding the participant when it is unknown.
    fn resolve(&mut self, name: &str) -> usize {
        let key = name.to_ascii_lowercase();
        if let Some(&index) = self.by_name.get(&key) {
            return index;
        }
        self.warnings.push(format!(
            "unknown participant {name:?}; it was added automatically"
        ));
        self.declare(name, None, ast::Attrs::default())
    }

    /// Resolve a list of statements.
    fn items(&mut self, items: &[ast::Item]) -> Vec<Item> {
        let mut out = Vec::new();
        for item in items {
            match item {
                ast::Item::Participant(declaration) => {
                    self.declare(
                        &declaration.name,
                        declaration.alias.clone(),
                        declaration.attrs.clone(),
                    );
                }
                ast::Item::Message(message) => {
                    let from = self.resolve(&message.from);
                    let to = self.resolve(&message.to);
                    out.push(Item::Message(Message {
                        from,
                        to,
                        kind: message.kind,
                        text: message.text.clone(),
                        attrs: message.attrs.clone(),
                    }));
                }
                ast::Item::Note(note) => {
                    let over = note.over.iter().map(|name| self.resolve(name)).collect();
                    out.push(Item::Note(Note {
                        over,
                        text: note.text.clone(),
                        attrs: note.attrs.clone(),
                    }));
                }
                ast::Item::Block(block) => out.push(Item::Block(Block {
                    kind: block.kind,
                    label: block.label.clone(),
                    items: self.items(&block.items),
                    branches: self.blocks(&block.branches),
                })),
            }
        }
        out
    }

    /// Resolve the branches of an `alt`/`par` frame.
    fn blocks(&mut self, blocks: &[ast::Block]) -> Vec<Block> {
        blocks
            .iter()
            .map(|block| Block {
                kind: block.kind,
                label: block.label.clone(),
                items: self.items(&block.items),
                branches: self.blocks(&block.branches),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::sequence::parser;

    fn model(source: &str) -> Document {
        let ast = parser::parse(source).expect("parse");
        build(&ast)
    }

    #[test]
    fn participants_are_resolved_by_name_and_alias() {
        let document =
            model("sequence { participant \"Client\" as c; participant Server; c -> Server: hi; }");
        let diagram = &document.diagrams[0];
        assert_eq!(diagram.participants.len(), 2);
        assert_eq!(diagram.participants[0].name, "Client");
        match &diagram.items[0] {
            Item::Message(message) => {
                assert_eq!(message.from, 0);
                assert_eq!(message.to, 1);
            }
            other => panic!("expected a message, got {other:?}"),
        }
    }

    #[test]
    fn unknown_participants_are_added_with_a_warning() {
        let document = model("sequence { A -> B: hi; }");
        assert_eq!(document.diagrams[0].participants.len(), 2);
        assert_eq!(document.warnings.len(), 2);
        assert!(document.warnings[0].contains("unknown participant"));
    }

    #[test]
    fn participant_attributes_reach_the_model() {
        let document =
            model("sequence { participant \"Customer\" as c [color = \"#f5b7a1\"]; c -> A: hi; }");
        let diagram = &document.diagrams[0];
        assert_eq!(diagram.participants[0].attrs.get("color"), Some("#f5b7a1"));
        // A participant that is added implicitly has no attributes.
        assert!(diagram.participants[1].attrs.is_empty());
    }

    #[test]
    fn a_repeated_declaration_can_add_the_look() {
        let document = model("sequence { loop { c -> A: hi; } participant c [color = red]; }");
        let diagram = &document.diagrams[0];
        assert_eq!(diagram.participants[0].attrs.get("color"), Some("red"));
    }

    #[test]
    fn message_attributes_reach_the_model() {
        let document = model("sequence { A -> B: \"err\" [color = red]; }");
        match &document.diagrams[0].items[0] {
            Item::Message(m) => assert_eq!(m.attrs.get("color"), Some("red")),
            other => panic!("expected a message, got {other:?}"),
        }
    }

    #[test]
    fn nested_blocks_keep_their_items() {
        let document = model("sequence { loop { A -> A: x; } }");
        match &document.diagrams[0].items[0] {
            Item::Block(block) => assert_eq!(block.items.len(), 1),
            other => panic!("expected a block, got {other:?}"),
        }
    }
}
