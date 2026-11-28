//! Parse a file into a rust-analyzer syntax tree without `ra_ap_syntax::Parse`.
//!
//! `Parse<T>`'s `Drop` hands the tree to a lazily spawned "ParseNodeDropper" thread
//! (ra_ap_syntax 0.0.364, lib.rs). On `wasm32-unknown-unknown` thread spawning fails and the
//! drop panics, so this module repeats `ra_ap_syntax::parsing::parse_text` (crate-private)
//! using only public APIs. Trees are then freed synchronously on drop, on every target.
//!
//! Unlike `Parse::errors`, the error count excludes rust-analyzer's post-parse validation
//! (for example `let` outside a function body); only lexer and parser errors are counted.

use ra_ap_parser::{LexedStr, StrStep, TopEntryPoint};
use ra_ap_syntax::{AstNode, Edition, RustLanguage, SyntaxNode, ast};
use rowan::{GreenNodeBuilder, Language};

pub struct Parsed {
    pub file: ast::SourceFile,
    pub error_count: usize,
}

pub fn parse(text: &str) -> Parsed {
    let edition = Edition::CURRENT;
    let lexed = LexedStr::new(edition, text);
    let output = TopEntryPoint::SourceFile.parse(&lexed.to_input(edition));

    let mut builder = GreenNodeBuilder::new();
    let mut error_count = lexed.errors().count();
    lexed.intersperse_trivia(&output, &mut |step| match step {
        StrStep::Token { kind, text } => builder.token(RustLanguage::kind_to_raw(kind), text),
        StrStep::Enter { kind } => builder.start_node(RustLanguage::kind_to_raw(kind)),
        StrStep::Exit => builder.finish_node(),
        StrStep::Error { .. } => error_count += 1,
    });

    let root = SyntaxNode::new_root(builder.finish());
    let file = ast::SourceFile::cast(root)
        .expect("the SourceFile entry point always yields a SOURCE_FILE root");
    Parsed { file, error_count }
}
