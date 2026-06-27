#![deny(clippy::use_self)]

mod lexer;
mod parser;
mod syntax;
mod token_source;

pub use parser::HtmlParserOptions;

use crate::parser::{HtmlLosslessTreeSink, HtmlParser};
use crate::syntax::parse_root;
use biome_html_factory::HtmlSyntaxFactory;
use biome_html_syntax::{HtmlLanguage, HtmlRoot, HtmlSyntaxNode};
use biome_parser::diagnostic::ParseDiagnostic;
use biome_parser::prelude::*;
use biome_parser::{AnyParse, EmbeddedNodeParse, NodeParse};
use biome_rowan::{AstNode, NodeCache, SyntaxNodeWithOffset};

pub(crate) type HtmlOffsetLosslessTreeSink<'source> =
    OffsetLosslessTreeSink<'source, HtmlLanguage, HtmlSyntaxFactory>;

/// Parses the provided string as HTML program using the provided node cache.
pub fn parse_html_with_cache(
    source: &str,
    cache: &mut NodeCache,
    options: HtmlParserOptions,
) -> HtmlParse {
    let mut parser = HtmlParser::new(source, options);

    parse_root(&mut parser);

    let (events, diagnostics, trivia) = parser.finish();

    let mut tree_sink = HtmlLosslessTreeSink::with_cache(source, &trivia, cache);
    biome_parser::event::process(&mut tree_sink, events, diagnostics);
    let (green, diagnostics) = tree_sink.finish();

    HtmlParse::new(green, diagnostics)
}

/// Parses an HTML code with the provided options
pub fn parse_html(source: &str, options: HtmlParserOptions) -> HtmlParse {
    let mut cache = NodeCache::default();
    parse_html_with_cache(source, &mut cache, options)
}

/// Parses HTML code with an offset for embedded content.
///
/// This function is designed for parsing embedded HTML content (e.g., in a JavaScript `html`
/// tagged template literal) where the source positions need to be adjusted relative to the
/// parent document.
///
/// # Arguments
/// * `source` - The HTML source code to parse
/// * `options` - Parser options
/// * `base_offset` - The offset to apply to all source positions
///
/// # Examples
/// ```
/// use biome_html_parser::{HtmlParserOptions, parse_html_with_offset};
/// use biome_rowan::TextSize;
///
/// // Parsing embedded HTML starting at position 50 in a JavaScript document
/// let html_code = "<div></div>";
/// let offset = TextSize::from(50);
/// let parse = parse_html_with_offset(html_code, HtmlParserOptions::default(), offset);
///
/// // All text ranges in the resulting AST will be offset by 50
/// assert_eq!(parse.base_offset(), offset);
/// ```
pub fn parse_html_with_offset(
    source: &str,
    options: HtmlParserOptions,
    base_offset: biome_rowan::TextSize,
) -> HtmlOffsetParse {
    let mut cache = NodeCache::default();
    parse_html_with_offset_and_cache(source, options, base_offset, &mut cache)
}

/// Parses HTML code with an offset and cache for embedded content.
///
/// This is the cache-enabled version of [`parse_html_with_offset`] for improved performance
/// when parsing multiple embedded HTML blocks.
pub fn parse_html_with_offset_and_cache(
    source: &str,
    options: HtmlParserOptions,
    base_offset: biome_rowan::TextSize,
    cache: &mut NodeCache,
) -> HtmlOffsetParse {
    let mut parser = HtmlParser::new(source, options);

    parse_root(&mut parser);

    let (events, diagnostics, trivia) = parser.finish();

    let mut tree_sink = HtmlOffsetLosslessTreeSink::with_cache(source, &trivia, cache, base_offset);
    biome_parser::event::process(&mut tree_sink, events, diagnostics);
    let (offset_node, parse_diagnostics) = tree_sink.finish();

    HtmlOffsetParse::new(offset_node, parse_diagnostics)
}

/// A utility struct for managing the result of a parser job
#[derive(Debug)]
pub struct HtmlParse {
    root: HtmlSyntaxNode,
    diagnostics: Vec<ParseDiagnostic>,
}

impl HtmlParse {
    pub fn new(root: HtmlSyntaxNode, diagnostics: Vec<ParseDiagnostic>) -> Self {
        Self { root, diagnostics }
    }

    /// The syntax node represented by this Parse result
    ///
    /// ```
    /// # use biome_html_parser::parse_html;
    /// # use biome_html_syntax::HtmlSyntaxKind;
    /// # use biome_rowan::{AstNode, AstNodeList, SyntaxError};
    ///
    /// # fn main() -> Result<(), SyntaxError> {
    /// use biome_html_syntax::HtmlSyntaxKind;
    /// // let parse = parse_html(r#"<html></html>"#);
    ///
    /// // Get the root value
    /// // let root_value = parse.tree().html()?;
    ///
    /// // assert_eq!(root_value.syntax().kind(), HtmlSyntaxKind::HTML_ELEMENT);
    ///
    /// # Ok(())
    /// # }
    /// ```
    pub fn syntax(&self) -> HtmlSyntaxNode {
        self.root.clone()
    }

    /// Get the diagnostics which occurred when parsing
    pub fn diagnostics(&self) -> &[ParseDiagnostic] {
        &self.diagnostics
    }

    /// Get the diagnostics which occurred when parsing
    pub fn into_diagnostics(self) -> Vec<ParseDiagnostic> {
        self.diagnostics
    }

    /// Returns [true] if the parser encountered some errors during the parsing.
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|diagnostic| diagnostic.is_error())
    }

    /// Convert this parse result into a typed AST node.
    ///
    /// # Panics
    ///
    /// It panics if the node represented by this parse result mismatches.
    pub fn tree(&self) -> HtmlRoot {
        HtmlRoot::unwrap_cast(self.syntax())
    }
}

impl From<HtmlParse> for AnyParse {
    fn from(parse: HtmlParse) -> Self {
        let root = parse.syntax();
        let diagnostics = parse.into_diagnostics();
        NodeParse::new(
            // SAFETY: the parser should always return a root node
            root.as_send().unwrap(),
            diagnostics,
        )
        .into()
    }
}

/// A utility struct for managing the result of an offset-aware HTML parser job
#[derive(Clone, Debug)]
pub struct HtmlOffsetParse {
    root: SyntaxNodeWithOffset<HtmlLanguage>,
    diagnostics: Vec<ParseDiagnostic>,
}

impl HtmlOffsetParse {
    pub fn new(
        root: SyntaxNodeWithOffset<HtmlLanguage>,
        diagnostics: Vec<ParseDiagnostic>,
    ) -> Self {
        Self { root, diagnostics }
    }

    /// The offset-aware syntax node represented by this Parse result
    pub fn syntax(&self) -> SyntaxNodeWithOffset<HtmlLanguage> {
        self.root.clone()
    }

    /// Get the diagnostics which occurred when parsing
    pub fn diagnostics(&self) -> &[ParseDiagnostic] {
        &self.diagnostics
    }

    /// Get the diagnostics which occurred when parsing
    pub fn into_diagnostics(self) -> Vec<ParseDiagnostic> {
        self.diagnostics
    }

    /// Returns [true] if the parser encountered some errors during the parsing.
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|diagnostic| diagnostic.is_error())
    }

    /// Convert this parse into a typed AST node.
    ///
    /// # Panics
    /// Panics if the node represented by this parse result mismatches.
    pub fn tree(&self) -> HtmlRoot {
        HtmlRoot::unwrap_cast(self.root.inner().clone())
    }

    /// Get the base offset applied to this parse result
    pub fn base_offset(&self) -> biome_rowan::TextSize {
        self.root.base_offset()
    }

    /// Convert back to the underlying parse result, discarding offset information
    pub fn into_inner(self) -> HtmlParse {
        HtmlParse::new(self.root.into_inner(), self.diagnostics)
    }
}

impl From<HtmlOffsetParse> for AnyParse {
    fn from(parse: HtmlOffsetParse) -> Self {
        let root = parse.syntax();
        let diagnostics = parse.into_diagnostics();
        EmbeddedNodeParse::new(
            // SAFETY: the parser should always return a root node
            root.as_embedded_send(),
            diagnostics,
        )
        .into()
    }
}

#[cfg(test)]
mod tests {
    use crate::{HtmlParserOptions, parse_html_with_offset};
    use biome_rowan::TextSize;

    #[test]
    fn test_html_offset_parsing_basic() {
        let html_code = "<div></div>";
        let base_offset = TextSize::from(75);

        let parse = parse_html_with_offset(html_code, HtmlParserOptions::default(), base_offset);

        // Verify the base offset is correctly set
        assert_eq!(parse.base_offset(), base_offset);

        // Verify the syntax tree text ranges are offset
        let syntax = parse.syntax();
        let root_range = syntax.text_range_with_trivia();

        // The root should start at the base offset
        assert_eq!(root_range.start(), base_offset);

        // The end should be base_offset + length of the text
        let expected_end = base_offset + TextSize::from(html_code.len() as u32);
        assert_eq!(root_range.end(), expected_end);
    }
}
