//! This module owns what one Rust source file declares and names.
//!
//! A scan records, per module in the file, its `use` leaves, the multi-segment
//! paths it writes elsewhere, every identifier it mentions, and its child
//! modules. It evaluates no `cfg`: an item compiled only for tests is recorded
//! like any other.

use std::collections::BTreeSet;

use super::rust_token::RustToken;
use super::use_tree::{Import, ImportBinding, UseTreeError, imports};
use super::written_path::{PathAnchor, WrittenPath};

/// Inline modules nested deeper than this are refused instead of recursed into.
pub(super) const INLINE_MODULE_DEPTH_LIMIT: u8 = 16;

/// The declarations and names of one module body.
#[derive(Debug, Default, Eq, PartialEq)]
pub(super) struct ModuleSource {
    pub(super) imports: Vec<Import>,
    /// Paths of two or more segments written outside `use` items.
    pub(super) references: Vec<WrittenPath>,
    /// Every identifier written outside `use` items and child modules.
    pub(super) identifiers: BTreeSet<String>,
    pub(super) children: Vec<ChildModule>,
    /// Names bound by `extern crate self as name;`, which the crate root also
    /// places in the extern prelude.
    pub(super) crate_aliases: Vec<String>,
    /// Whether the body splices another file in with `include!`.
    pub(super) includes_source: bool,
}

/// A `mod` declaration and where its body lives.
#[derive(Debug, Eq, PartialEq)]
pub(super) struct ChildModule {
    pub(super) name: String,
    pub(super) body: ChildBody,
}

#[derive(Debug, Eq, PartialEq)]
pub(super) enum ChildBody {
    /// `mod name { .. }`.
    Inline(ModuleSource),
    /// `mod name;`, with the value of a directly preceding `#[path = ".."]`.
    File { path_attribute: Option<String> },
}

/// A source whose module structure the scan refuses to guess.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ModuleSourceError {
    /// A `}` closes nothing, or a module body never closes.
    UnbalancedBraces,
    /// A `use` item has no `;` or is not a use tree.
    MalformedUse,
    /// A `use` item nests groups past the admitted depth.
    UseTooDeep,
    /// A `use` item expands to more path segments than the law admits.
    UseTooLarge,
    /// Inline modules nest past the admitted depth.
    InlineModulesTooDeep,
    /// `#[path]` on an inline module changes where its children live.
    PathAttributeOnInlineModule,
}

impl ModuleSourceError {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::UnbalancedBraces => "unbalanced braces",
            Self::MalformedUse => "a malformed `use` item",
            Self::UseTooDeep => "a `use` item nested past 16 groups",
            Self::UseTooLarge => "a `use` item that expands past 4096 path segments",
            Self::InlineModulesTooDeep => "inline modules nested past 16 levels",
            Self::PathAttributeOnInlineModule => "a `#[path]` attribute on an inline module",
        }
    }
}

/// Scans a whole file's tokens as the body of its module.
pub(super) fn scan(tokens: &[RustToken]) -> Result<ModuleSource, ModuleSourceError> {
    let mut scanner = Scanner {
        tokens,
        position: 0,
        pending_path: None,
        after_generic_close: false,
        at_module_level: true,
    };
    scanner.body(Nesting::File, INLINE_MODULE_DEPTH_LIMIT)
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Nesting {
    File,
    Inline,
}

struct Scanner<'tokens> {
    tokens: &'tokens [RustToken],
    position: usize,
    /// A `#[path = ".."]` value waiting for the `mod` it annotates.
    pending_path: Option<String>,
    /// Whether the previous token was `>`, so a following `::` continues a
    /// generic path instead of opening an extern-prelude path.
    after_generic_close: bool,
    /// Whether the token being read sits directly in the module body, not
    /// inside a block, an `impl` or any other braces.
    at_module_level: bool,
}

impl Scanner<'_> {
    fn peek(&self, ahead: usize) -> Option<&RustToken> {
        self.tokens.get(self.position.saturating_add(ahead))
    }

    const fn advance(&mut self, count: usize) {
        self.position = self.position.saturating_add(count);
    }

    fn peek_is(&self, ahead: usize, punctuation: char) -> bool {
        self.peek(ahead) == Some(&RustToken::Punctuation(punctuation))
    }

    /// The name of the token `ahead`, raw-spelled or not.
    fn peek_name(&self, ahead: usize) -> Option<&str> {
        self.peek(ahead).and_then(RustToken::name)
    }

    /// Whether the token `ahead` is the keyword `word`, never a raw identifier.
    fn peek_keyword(&self, ahead: usize, word: &str) -> bool {
        self.peek(ahead).and_then(RustToken::keyword) == Some(word)
    }

    fn body(&mut self, nesting: Nesting, depth: u8) -> Result<ModuleSource, ModuleSourceError> {
        let mut module = ModuleSource::default();
        let mut open_braces = 0_usize;
        while let Some(token) = self.peek(0).cloned() {
            self.advance(1);
            let after_generic_close = token == RustToken::Punctuation('>');
            match token {
                RustToken::Punctuation('{') => open_braces = open_braces.saturating_add(1),
                RustToken::Punctuation('}') if open_braces == 0 => {
                    return match nesting {
                        Nesting::Inline => Ok(module),
                        Nesting::File => Err(ModuleSourceError::UnbalancedBraces),
                    };
                }
                RustToken::Punctuation('}') => open_braces = open_braces.saturating_sub(1),
                _ => {}
            }
            self.at_module_level = open_braces == 0;
            self.item(&token, &mut module, depth)?;
            self.after_generic_close = after_generic_close;
        }
        if nesting == Nesting::Inline || open_braces != 0 {
            return Err(ModuleSourceError::UnbalancedBraces);
        }
        Ok(module)
    }

    fn item(
        &mut self,
        token: &RustToken,
        module: &mut ModuleSource,
        depth: u8,
    ) -> Result<(), ModuleSourceError> {
        match token {
            RustToken::Punctuation('#') => self.path_attribute(),
            RustToken::Punctuation(';' | '{' | '}') => self.pending_path = None,
            RustToken::Punctuation(':') if !self.after_generic_close => {
                self.extern_prelude_path(module);
            }
            _ => match (token.keyword(), token.name()) {
                (Some("mod"), _) => self.module_declaration(module, depth)?,
                (Some("use"), _) => self.use_item(module)?,
                (Some("extern"), _) => self.crate_alias(module),
                (Some("type"), _) => self.type_alias(module),
                (_, Some(name)) => self.path(name, PathAnchor::Scope, module),
                _ => {}
            },
        }
        Ok(())
    }

    /// Admits exactly `#[path = "value"]`; any other attribute is scanned as code.
    fn path_attribute(&mut self) {
        let (Some(RustToken::Punctuation('=')), Some(RustToken::StringLiteral(value))) =
            (self.peek(2), self.peek(3))
        else {
            return;
        };
        if self.peek_is(0, '[') && self.peek_name(1) == Some("path") && self.peek_is(4, ']') {
            self.pending_path = Some(value.clone());
            self.advance(5);
        }
    }

    fn module_declaration(
        &mut self,
        module: &mut ModuleSource,
        depth: u8,
    ) -> Result<(), ModuleSourceError> {
        let Some(name) = self.peek_name(0).map(str::to_owned) else {
            return Ok(());
        };
        let path_attribute = self.pending_path.take();
        let body = if self.peek_is(1, ';') {
            self.advance(2);
            ChildBody::File { path_attribute }
        } else if self.peek_is(1, '{') {
            if path_attribute.is_some() {
                return Err(ModuleSourceError::PathAttributeOnInlineModule);
            }
            let depth = depth
                .checked_sub(1)
                .ok_or(ModuleSourceError::InlineModulesTooDeep)?;
            self.advance(2);
            ChildBody::Inline(self.body(Nesting::Inline, depth)?)
        } else {
            return Ok(());
        };
        module.children.push(ChildModule { name, body });
        Ok(())
    }

    /// `use<..>` is a precise-capture bound, not an import.
    fn use_item(&mut self, module: &mut ModuleSource) -> Result<(), ModuleSourceError> {
        if self.peek_is(0, '<') {
            return Ok(());
        }
        let rest = self.tokens.get(self.position..).unwrap_or_default();
        let length = rest
            .iter()
            .position(|token| *token == RustToken::Punctuation(';'))
            .ok_or(ModuleSourceError::MalformedUse)?;
        let tree = rest.get(..length).unwrap_or_default();
        let leaves = imports(tree).map_err(|error| match error {
            UseTreeError::Malformed => ModuleSourceError::MalformedUse,
            UseTreeError::TooDeep => ModuleSourceError::UseTooDeep,
            UseTreeError::TooLarge => ModuleSourceError::UseTooLarge,
        })?;
        // A renamed `include` import would splice source in under another name.
        let imports_include = leaves.iter().any(|leaf| {
            leaf.path
                .segments
                .last()
                .is_some_and(|last| last == "include")
        });
        module.includes_source |= imports_include;
        module.imports.extend(leaves);
        self.advance(length.saturating_add(1));
        self.pending_path = None;
        Ok(())
    }

    fn crate_alias(&mut self, module: &mut ModuleSource) {
        let is_self_alias = self.peek_keyword(0, "crate")
            && self.peek_keyword(1, "self")
            && self.peek_keyword(2, "as");
        if let (true, Some(alias)) = (is_self_alias, self.peek_name(3)) {
            module.crate_aliases.push(alias.to_owned());
            module.imports.push(Import {
                path: WrittenPath {
                    anchor: PathAnchor::Scope,
                    segments: vec!["crate".to_owned()],
                },
                binding: ImportBinding::Named(alias.to_owned()),
            });
            self.advance(4);
        }
    }

    /// Records `type Name = path;` written directly in the module body as a
    /// binding of `Name`, so a plain alias of an adapter item is followed.
    /// Generic aliases and aliases of non-path types bind nothing.
    fn type_alias(&self, module: &mut ModuleSource) {
        let Some(name) = self.peek_name(0) else {
            return;
        };
        if !self.at_module_level || !self.peek_is(1, '=') {
            return;
        }
        let (anchor, mut at) = if self.peek_is(2, ':') && self.peek_is(3, ':') {
            (PathAnchor::ExternPrelude, 4_usize)
        } else {
            (PathAnchor::Scope, 2_usize)
        };
        let mut segments = Vec::new();
        while let Some(segment) = self.peek_name(at) {
            segments.push(segment.to_owned());
            let continues =
                self.peek_is(at.saturating_add(1), ':') && self.peek_is(at.saturating_add(2), ':');
            if !continues {
                break;
            }
            at = at.saturating_add(3);
        }
        if !segments.is_empty() {
            module.imports.push(Import {
                path: WrittenPath { anchor, segments },
                binding: ImportBinding::Named(name.to_owned()),
            });
        }
    }

    fn extern_prelude_path(&mut self, module: &mut ModuleSource) {
        if !self.peek_is(0, ':') {
            return;
        }
        if let Some(first) = self.peek_name(1).map(str::to_owned) {
            self.advance(2);
            self.path(&first, PathAnchor::ExternPrelude, module);
        }
    }

    /// Consumes `first::second::..` greedily and records it.
    fn path(&mut self, first: &str, anchor: PathAnchor, module: &mut ModuleSource) {
        let mut segments = vec![first.to_owned()];
        while self.peek_is(0, ':') && self.peek_is(1, ':') {
            let Some(next) = self.peek_name(2).map(str::to_owned) else {
                break;
            };
            segments.push(next);
            self.advance(3);
        }
        // `include!` under any qualification splices in source never read.
        if self.peek_is(0, '!') && segments.last().is_some_and(|last| last == "include") {
            module.includes_source = true;
        }
        module.identifiers.extend(segments.iter().cloned());
        if segments.len() > 1 || anchor == PathAnchor::ExternPrelude {
            module.references.push(WrittenPath { anchor, segments });
        }
    }
}
