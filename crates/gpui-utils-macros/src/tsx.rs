//! `tsx!`: TSX-like markup that expands to GPUI builder calls, so a port reads like its
//! `.tsx` original.
//!
//! ```ignore
//! tsx! {
//!     <div class="flex items-center gap-4" role="group" aria-label="Sizes" data-testid="sizes">
//!         <span class="text-sm text-zinc-100">Email notifications</span>
//!         {switch}
//!         {..rows}
//!     </div>
//! }
//! ```
//!
//! - A lowercase tag is a GPUI element: `svg` (with `path`) is GPUI's `svg()`, which draws in
//!   a text color set on the svg itself, and `img` (with `src`) is GPUI's image; the HTML tags (`div`, `span`, `p`, `h1`, `button`, `section`, ...) are all `div()`.
//! - `class="..."` compiles through `tw!`'s parser, so an unknown class is a compile error.
//! - `id`, `role`, `aria-*`, `data-testid`, and `onClick` map to GPUI's methods; any other
//!   attribute is a compile error, except `data-*`, whose value is type-checked and dropped.
//! - `{expr}` is one child, `{..expr}` an iterator of children, and bare text is a text
//!   child with JSX's whitespace rules, read from the source.
//! - `<>...</>` groups children without an element.

use proc_macro2::{Delimiter, Span, TokenStream, TokenTree};
use quote::{quote, quote_spanned};
use syn::{Error, Result};

/// A name the expansion binds for itself, with mixed-site hygiene so it neither shadows nor
/// is shadowed by the caller's names: a child `{__out}` still means the caller's `__out`.
fn own(name: &str) -> proc_macro2::Ident {
    proc_macro2::Ident::new(name, Span::mixed_site())
}

/// One parsed node.
enum Node {
    Element { tag: Tag, attrs: Vec<Attr>, children: Vec<Node> },
    Fragment(Vec<Node>),
    Text(String, Span),
    Expr(TokenStream),
    Spread(TokenStream),
}

struct Tag {
    path: Vec<proc_macro2::Ident>,
    /// Explicit type arguments: `<MyComp::<Prop> />`.
    generics: Option<TokenStream>,
    span: Span,
}

impl Tag {
    fn name(&self) -> String {
        self.path.iter().map(|i| i.to_string()).collect::<Vec<_>>().join("::")
    }
}

struct Attr {
    name: String,
    span: Span,
    value: AttrValue,
}

enum AttrValue {
    /// A bare attribute: `disabled`.
    Flag,
    Str(syn::LitStr),
    Expr(TokenStream),
}

/// A cursor over a flat list of token trees.
struct Cursor {
    tokens: Vec<TokenTree>,
    pos: usize,
    end_span: Span,
}

impl Cursor {
    fn peek(&self) -> Option<&TokenTree> {
        self.tokens.get(self.pos)
    }

    fn peek_at(&self, offset: usize) -> Option<&TokenTree> {
        self.tokens.get(self.pos + offset)
    }

    fn next(&mut self) -> Option<TokenTree> {
        let token = self.tokens.get(self.pos).cloned();
        self.pos += 1;
        token
    }

    fn span(&self) -> Span {
        self.peek().map_or(self.end_span, TokenTree::span)
    }

    /// Where the last token taken ends in the source.
    fn prev_end(&self) -> proc_macro2::LineColumn {
        self.tokens[..self.pos.min(self.tokens.len())].last().map_or(proc_macro2::LineColumn { line: 0, column: 0 }, |t| t.span().end())
    }

    fn is_punct(&self, ch: char) -> bool {
        matches!(self.peek(), Some(TokenTree::Punct(p)) if p.as_char() == ch)
    }

    fn is_punct_at(&self, offset: usize, ch: char) -> bool {
        matches!(self.peek_at(offset), Some(TokenTree::Punct(p)) if p.as_char() == ch)
    }

    fn expect_punct(&mut self, ch: char, what: &str) -> Result<()> {
        if self.is_punct(ch) {
            self.next();
            Ok(())
        } else {
            Err(Error::new(self.span(), format!("tsx!: expected {what}")))
        }
    }
}

pub fn expand(input: TokenStream) -> Result<TokenStream> {
    let mut cursor = Cursor { tokens: input.into_iter().collect(), pos: 0, end_span: Span::call_site() };
    let mut roots = Vec::new();
    while cursor.peek().is_some() {
        roots.push(parse_node(&mut cursor)?);
    }
    match roots.len() {
        0 => Err(Error::new(Span::call_site(), "tsx!: expected an element")),
        // The expansion brings GPUI's element traits into scope itself, so `.id()` and the
        // rest resolve wherever `tsx!` is used.
        1 => {
            let root = emit_root(roots.pop().unwrap());
            Ok(quote!({
                #[allow(unused_imports)]
                use ::gpui_utils::gpui::prelude::*;
                #root
            }))
        }
        _ => Err(Error::new(Span::call_site(), "tsx!: wrap several elements in <>...</>")),
    }
}

fn parse_node(cursor: &mut Cursor) -> Result<Node> {
    if cursor.is_punct('<') {
        return parse_element(cursor);
    }
    match cursor.peek() {
        Some(TokenTree::Group(group)) if group.delimiter() == Delimiter::Brace => {
            let group = group.clone();
            cursor.next();
            Ok(brace_child(group.stream(), group.span()))
        }
        Some(_) => Err(Error::new(cursor.span(), "tsx!: expected `<`")),
        None => Err(Error::new(cursor.end_span, "tsx!: expected an element")),
    }
}

/// `{expr}` or `{..expr}`. An empty `{}` (or one holding only a comment) is no child.
fn brace_child(stream: TokenStream, span: Span) -> Node {
    let tokens: Vec<TokenTree> = stream.clone().into_iter().collect();
    let spread = matches!((tokens.first(), tokens.get(1)),
        (Some(TokenTree::Punct(a)), Some(TokenTree::Punct(b))) if a.as_char() == '.' && b.as_char() == '.');
    let _ = span;
    if tokens.is_empty() {
        return Node::Fragment(Vec::new());
    }
    if spread {
        return Node::Spread(tokens.into_iter().skip(2).collect());
    }
    Node::Expr(stream)
}

fn parse_element(cursor: &mut Cursor) -> Result<Node> {
    let open = cursor.span();
    cursor.expect_punct('<', "`<`")?;
    // A fragment: `<>...</>`.
    if cursor.is_punct('>') {
        cursor.next();
        let children = parse_children(cursor, None, open)?;
        return Ok(Node::Fragment(children));
    }
    if cursor.is_punct('/') {
        return Err(Error::new(cursor.span(), "tsx!: a closing tag with no opening tag"));
    }
    let tag = parse_tag(cursor)?;
    let mut attrs = Vec::new();
    loop {
        if cursor.is_punct('/') && cursor.is_punct_at(1, '>') {
            cursor.next();
            cursor.next();
            return Ok(Node::Element { tag, attrs, children: Vec::new() });
        }
        if cursor.is_punct('>') {
            cursor.next();
            break;
        }
        if cursor.peek().is_none() {
            return Err(Error::new(tag.span, format!("tsx!: unclosed <{}>", tag.name())));
        }
        attrs.push(parse_attr(cursor)?);
    }
    let children = parse_children(cursor, Some(&tag), open)?;
    Ok(Node::Element { tag, attrs, children })
}

/// A tag: `div`, `Switch`, or a path, `layout::Section`.
fn parse_tag(cursor: &mut Cursor) -> Result<Tag> {
    let span = cursor.span();
    let mut path = Vec::new();
    loop {
        match cursor.next() {
            Some(TokenTree::Ident(ident)) => path.push(ident),
            _ => return Err(Error::new(span, "tsx!: expected a tag name")),
        }
        if cursor.is_punct(':') && cursor.is_punct_at(1, ':') {
            cursor.next();
            cursor.next();
            // `::<...>`: type arguments, up to the matching `>`.
            if cursor.is_punct('<') {
                cursor.next();
                let mut depth = 1;
                let mut args = Vec::new();
                while depth > 0 {
                    match cursor.next() {
                        Some(TokenTree::Punct(p)) if p.as_char() == '<' => {
                            depth += 1;
                            args.push(TokenTree::Punct(p));
                        }
                        Some(TokenTree::Punct(p)) if p.as_char() == '>' => {
                            depth -= 1;
                            if depth > 0 {
                                args.push(TokenTree::Punct(p));
                            }
                        }
                        Some(other) => args.push(other),
                        None => return Err(Error::new(span, "tsx!: unclosed type arguments")),
                    }
                }
                return Ok(Tag { path, generics: Some(args.into_iter().collect()), span });
            }
            continue;
        }
        break;
    }
    Ok(Tag { path, generics: None, span })
}

/// `name`, `name="text"`, or `name={expr}`, with hyphenated names: `aria-label`.
fn parse_attr(cursor: &mut Cursor) -> Result<Attr> {
    let span = cursor.span();
    // `{..props}`: a spread, for components.
    if let Some(TokenTree::Group(group)) = cursor.peek()
        && group.delimiter() == Delimiter::Brace
    {
        let tokens: Vec<TokenTree> = group.stream().into_iter().collect();
        let spread = matches!((tokens.first(), tokens.get(1)),
            (Some(TokenTree::Punct(a)), Some(TokenTree::Punct(b))) if a.as_char() == '.' && b.as_char() == '.');
        if spread && tokens.len() > 2 {
            cursor.next();
            return Ok(Attr { name: "..".into(), span, value: AttrValue::Expr(tokens.into_iter().skip(2).collect()) });
        }
        return Err(Error::new(group.span(), "tsx!: expected an attribute or {..props}"));
    }
    let mut name = match cursor.next() {
        Some(TokenTree::Ident(ident)) => ident.to_string(),
        _ => return Err(Error::new(span, "tsx!: expected an attribute name")),
    };
    // `gpui:method`: calls a GPUI builder method by name, for what HTML has no attribute for.
    if name == "gpui" && cursor.is_punct(':') && !cursor.is_punct_at(1, ':') {
        cursor.next();
        match cursor.next() {
            Some(TokenTree::Ident(ident)) => name = format!("gpui:{ident}"),
            _ => return Err(Error::new(span, "tsx!: expected a method name after `gpui:`")),
        }
    }
    while cursor.is_punct('-') {
        cursor.next();
        match cursor.next() {
            Some(TokenTree::Ident(ident)) => {
                name.push('-');
                name.push_str(&ident.to_string());
            }
            _ => return Err(Error::new(span, "tsx!: an attribute name can't end with `-`")),
        }
    }
    if !cursor.is_punct('=') {
        return Ok(Attr { name, span, value: AttrValue::Flag });
    }
    cursor.next();
    let value = match cursor.next() {
        Some(TokenTree::Literal(literal)) => match syn::parse2::<syn::LitStr>(TokenTree::Literal(literal).into()) {
            // JSX decodes entities in attribute strings too: `title="&amp;"` is `&`.
            Ok(string) => AttrValue::Str(syn::LitStr::new(&decode_entities(&string.value()), string.span())),
            Err(_) => return Err(Error::new(span, "tsx!: attribute values are string literals or {expr}")),
        },
        Some(TokenTree::Group(group)) if group.delimiter() == Delimiter::Brace => {
            let stream = group.stream();
            if stream.is_empty() {
                return Err(Error::new(group.span(), "tsx!: expected an expression in {}"));
            }
            if let Some(TokenTree::Punct(p)) = stream.clone().into_iter().next()
                && p.as_char() == '.'
            {
                return Err(Error::new(group.span(), "tsx!: a spread is an attribute of its own, {..props}"));
            }
            // One expression per attribute: a top-level comma would make a tuple.
            // One expression per attribute (a closure's commas are fine; `1, 2` isn't).
            if !name.starts_with("gpui:") && syn::parse2::<syn::Expr>(stream.clone()).is_err() {
                return Err(Error::new(group.span(), "tsx!: one expression per attribute; wrap a tuple in parentheses"));
            }
            AttrValue::Expr(stream)
        }
        _ => return Err(Error::new(span, "tsx!: attribute values are string literals or {expr}")),
    };
    Ok(Attr { name, span, value })
}

/// Children up to the closing tag (`</div>`, or `</>` for a fragment).
fn parse_children(cursor: &mut Cursor, tag: Option<&Tag>, open: Span) -> Result<Vec<Node>> {
    let mut children = Vec::new();
    let mut text: Vec<TokenTree> = Vec::new();
    // Text runs from the end of the last token before it, so its spacing is kept.
    let mut from = cursor.prev_end();
    loop {
        if cursor.is_punct('<') && cursor.is_punct_at(1, '/') {
            flush_text(&mut text, from, cursor.span().start(), &mut children);
            cursor.next();
            cursor.next();
            match tag {
                None => cursor.expect_punct('>', "`</>` to close <>")?,
                Some(tag) => {
                    if cursor.is_punct('>') {
                        return Err(Error::new(cursor.span(), format!("tsx!: expected </{}>", tag.name())));
                    }
                    let close = parse_tag(cursor)?;
                    if close.name() != tag.name() {
                        return Err(Error::new(close.span, format!("tsx!: expected </{}>", tag.name())));
                    }
                    cursor.expect_punct('>', "`>`")?;
                }
            }
            return Ok(children);
        }
        match cursor.peek() {
            None => {
                let name = tag.map_or(String::new(), Tag::name);
                return Err(Error::new(open, format!("tsx!: unclosed <{name}>")));
            }
            Some(_) if cursor.is_punct('<') => {
                flush_text(&mut text, from, cursor.span().start(), &mut children);
                // `a < b` in text: a `<` that starts no tag.
                if !matches!(cursor.peek_at(1), Some(TokenTree::Ident(_))) && !cursor.is_punct_at(1, '>') {
                    return Err(Error::new(cursor.span(), "tsx!: a `<` in text starts a tag; write it as &lt; or in a string, \"<\""));
                }
                children.push(parse_element(cursor)?);
                from = cursor.prev_end();
            }
            Some(TokenTree::Group(group)) if group.delimiter() == Delimiter::Brace => {
                flush_text(&mut text, from, cursor.span().start(), &mut children);
                let group = group.clone();
                cursor.next();
                children.push(brace_child(group.stream(), group.span()));
                from = cursor.prev_end();
            }
            Some(_) => text.push(cursor.next().unwrap()),
        }
    }
}

/// Turns a run of tokens, with the spacing between `from` and `to` around them, into a
/// text child, rebuilt from the source with JSX's rules.
fn flush_text(text: &mut Vec<TokenTree>, from: proc_macro2::LineColumn, to: proc_macro2::LineColumn, children: &mut Vec<Node>) {
    let (raw, span) = match (text.first(), text.last()) {
        (Some(first), Some(last)) => {
            (format!("{}{}{}", gap(from, first.span().start()), source_of(text), gap(last.span().end(), to)), first.span())
        }
        _ => (gap(from, to), Span::call_site()),
    };
    text.clear();
    let value = jsx_text(&raw);
    if !value.is_empty() {
        children.push(Node::Text(value, span));
    }
}

/// The whitespace between two source positions; nothing when the positions are unknown
/// (line 0, as for tokens from another macro) or out of order.
fn gap(from: proc_macro2::LineColumn, to: proc_macro2::LineColumn) -> String {
    if from.line == 0 || to.line == 0 || (to.line, to.column) <= (from.line, from.column) {
        return String::new();
    }
    if to.line > from.line {
        format!("{}{}", "\n".repeat(to.line - from.line), " ".repeat(to.column))
    } else {
        " ".repeat(to.column - from.column)
    }
}

/// The tokens' source text with its original spacing, rebuilt from each token's line and
/// column; a string literal token contributes its value, so `"don't"` reads as don't.
fn source_of(tokens: &[TokenTree]) -> String {
    let mut out = String::new();
    let mut last: Option<proc_macro2::LineColumn> = None;
    for token in tokens {
        let span = token.span();
        let (start, end) = (span.start(), span.end());
        if let Some(last) = last {
            if start.line > last.line {
                out.push_str(&"\n".repeat(start.line - last.line));
                out.push_str(&" ".repeat(start.column));
            } else if start.column > last.column {
                out.push_str(&" ".repeat(start.column - last.column));
            }
        }
        let piece = match token {
            TokenTree::Literal(literal) => match syn::parse2::<syn::LitStr>(TokenTree::Literal(literal.clone()).into()) {
                Ok(string) => string.value(),
                Err(_) => span.source_text().unwrap_or_else(|| literal.to_string()),
            },
            other => other.span().source_text().unwrap_or_else(|| other.to_string()),
        };
        out.push_str(&piece);
        last = Some(end);
    }
    out
}

/// JSX's text rules: a single line keeps its whitespace; across lines, each line is trimmed
/// (the first only at its end, the last only at its start), whitespace-only lines drop, and
/// the rest join with one space. Entities decode afterwards.
pub fn jsx_text(raw: &str) -> String {
    let raw = raw.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = raw.split('\n').collect();
    if lines.len() == 1 {
        return decode_entities(lines[0]);
    }
    let last = lines.len() - 1;
    let kept: Vec<String> = lines
        .iter()
        .enumerate()
        .filter_map(|(i, line)| {
            let line = if i == 0 {
                line.trim_end_matches([' ', '\t'])
            } else if i == last {
                line.trim_start_matches([' ', '\t'])
            } else {
                line.trim_matches([' ', '\t'])
            };
            (!line.is_empty()).then(|| line.to_owned())
        })
        .collect();
    decode_entities(&kept.join(" "))
}

/// HTML entities as JSX decodes them: named (`&amp;`, `&nbsp;`, ...), decimal (`&#123;`),
/// and hex (`&#x7b;`). Malformed or out-of-range ones stay as written; a surrogate pair
/// written as two entities joins; a lone surrogate becomes U+FFFD.
pub fn decode_entities(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        match decode_one(rest) {
            Some((decoded, len)) => {
                // Join a high surrogate with a following low one.
                if let Some(high) = decoded.high_surrogate()
                    && let Some((low, len2)) = decode_one(&rest[len..]).and_then(|(d, l)| d.low_surrogate().map(|low| (low, l)))
                {
                    let code = 0x10000 + ((high - 0xD800) << 10) + (low - 0xDC00);
                    out.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
                    rest = &rest[len + len2..];
                    continue;
                }
                out.push(decoded.char());
                rest = &rest[len..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

enum Decoded {
    Char(char),
    Surrogate(u32),
}

impl Decoded {
    fn high_surrogate(&self) -> Option<u32> {
        matches!(self, Decoded::Surrogate(c) if (0xD800..0xDC00).contains(c)).then(|| match self {
            Decoded::Surrogate(c) => *c,
            _ => 0,
        })
    }

    fn low_surrogate(&self) -> Option<u32> {
        matches!(self, Decoded::Surrogate(c) if (0xDC00..0xE000).contains(c)).then(|| match self {
            Decoded::Surrogate(c) => *c,
            _ => 0,
        })
    }

    fn char(&self) -> char {
        match self {
            Decoded::Char(c) => *c,
            Decoded::Surrogate(_) => '\u{FFFD}',
        }
    }
}

/// One entity at the start of `text`, with its length.
fn decode_one(text: &str) -> Option<(Decoded, usize)> {
    if !text.starts_with('&') {
        return None;
    }
    let end = text.find(';')?;
    let body = &text[1..end];
    let len = end + 1;
    if let Some(number) = body.strip_prefix('#') {
        let code = match number.strip_prefix('x') {
            Some(hex) if !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit()) => u32::from_str_radix(hex, 16).ok()?,
            None if !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()) => number.parse::<u32>().ok()?,
            _ => return None,
        };
        if (0xD800..0xE000).contains(&code) {
            return Some((Decoded::Surrogate(code), len));
        }
        return char::from_u32(code).map(|c| (Decoded::Char(c), len));
    }
    let c = match body {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        "copy" => '©',
        "reg" => '®',
        "trade" => '™',
        "hellip" => '…',
        "mdash" => '—',
        "ndash" => '–',
        "lsquo" => '‘',
        "rsquo" => '’',
        "ldquo" => '“',
        "rdquo" => '”',
        "bull" => '•',
        "middot" => '·',
        "times" => '×',
        "divide" => '÷',
        "larr" => '←',
        "rarr" => '→',
        "uarr" => '↑',
        "darr" => '↓',
        _ => return None,
    };
    Some((Decoded::Char(c), len))
}

/// Fragments flattened into their parent, at any depth; an empty `{}` is an empty fragment,
/// so it drops out too.
fn flatten(children: Vec<Node>) -> Vec<Node> {
    let mut out = Vec::new();
    for child in children {
        match child {
            Node::Fragment(inner) => out.extend(flatten(inner)),
            other => out.push(other),
        }
    }
    out
}

/// Children pushed into a `Vec<AnyElement>` named `vec`.
fn push_into(vec: &proc_macro2::Ident, children: Vec<Node>) -> TokenStream {
    let items = flatten(children).into_iter().map(|child| match child {
        Node::Spread(expr) => quote!(#vec.extend((#expr).into_iter().map(::gpui_utils::gpui::IntoElement::into_any_element));),
        other => {
            let expr = emit_child_expr(other);
            quote!(#vec.push(::gpui_utils::gpui::IntoElement::into_any_element(#expr));)
        }
    });
    quote!({
        let mut #vec: ::std::vec::Vec<::gpui_utils::gpui::AnyElement> = ::std::vec::Vec::new();
        #(#items)*
        #vec
    })
}

/// The root node as an expression: an element, or a `Vec<AnyElement>` for a fragment.
fn emit_root(node: Node) -> TokenStream {
    match node {
        Node::Fragment(children) => push_into(&own("__out"), children),
        other => emit_child_expr(other),
    }
}

fn emit_child_expr(node: Node) -> TokenStream {
    match node {
        Node::Element { tag, attrs, children } => emit_element(tag, attrs, children),
        Node::Text(text, span) => quote_spanned!(span=> #text),
        Node::Expr(expr) => quote!((#expr)),
        Node::Spread(_) => quote!(compile_error!("tsx!: {..children} goes inside an element")),
        Node::Fragment(children) => emit_root(Node::Fragment(children)),
    }
}

const HTML_TAGS: &[&str] = &[
    "div",
    "span",
    "p",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "section",
    "header",
    "footer",
    "nav",
    "main",
    "aside",
    "article",
    "ul",
    "ol",
    "li",
    "label",
    "button",
    "a",
    "strong",
    "em",
    "small",
    "pre",
    "code",
    "form",
    "fieldset",
    "legend",
    "figure",
    "figcaption",
    "blockquote",
    "dl",
    "dt",
    "dd",
    "table",
    "thead",
    "tbody",
    "tr",
    "td",
    "th",
    "kbd",
    "hr",
    "mark",
    "time",
    "abbr",
];

/// ARIA's role names that AccessKit spells differently; others map kebab to camel case
/// (`tab-list` or `tablist` alike).
const ARIA_ROLES: &[(&str, &str)] = &[
    ("checkbox", "CheckBox"),
    ("combobox", "ComboBox"),
    ("listbox", "ListBox"),
    ("listitem", "ListItem"),
    ("menubar", "MenuBar"),
    ("menuitem", "MenuItem"),
    ("menuitemcheckbox", "MenuItemCheckBox"),
    ("menuitemradio", "MenuItemRadio"),
    ("option", "ListBoxOption"),
    ("radio", "RadioButton"),
    ("radiogroup", "RadioGroup"),
    ("scrollbar", "ScrollBar"),
    ("searchbox", "SearchInput"),
    ("spinbutton", "SpinButton"),
    ("tablist", "TabList"),
    ("tabpanel", "TabPanel"),
    ("textbox", "TextInput"),
    ("treegrid", "TreeGrid"),
    ("treeitem", "TreeItem"),
    ("columnheader", "ColumnHeader"),
    ("rowheader", "RowHeader"),
    ("rowgroup", "RowGroup"),
    ("gridcell", "GridCell"),
    ("contentinfo", "ContentInfo"),
    ("progressbar", "ProgressIndicator"),
    ("img", "Image"),
    ("presentation", "GenericContainer"),
    ("none", "GenericContainer"),
];

fn role_ident(value: &str) -> String {
    if let Some((_, role)) = ARIA_ROLES.iter().find(|(aria, _)| *aria == value) {
        return (*role).to_owned();
    }
    value
        .split('-')
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().chain(c).collect::<String>()).unwrap_or_default()
        })
        .collect()
}

fn emit_element(tag: Tag, attrs: Vec<Attr>, children: Vec<Node>) -> TokenStream {
    let name = tag.name();
    if tag.path.len() > 1 || name.chars().next().is_some_and(char::is_uppercase) {
        return emit_component(tag, attrs, children);
    }
    let gpui = quote!(::gpui_utils::gpui);
    let value_of = |attr: &Attr| match &attr.value {
        AttrValue::Flag => quote!(true),
        AttrValue::Str(s) => quote!(#s),
        AttrValue::Expr(e) => quote!((#e)),
    };
    // `id`, `data-testid`, and `src` once each.
    for unique in ["id", "data-testid", "src"] {
        if let Some(second) = attrs.iter().filter(|a| a.name == unique).nth(1) {
            let message = format!("tsx!: `{unique}` given twice on <{name}>");
            return quote_spanned!(second.span=> compile_error!(#message));
        }
    }
    let mut el = match name.as_str() {
        // GPUI's svg, which draws in a text color set on it; its path goes on first, before an
        // id wraps the element.
        "svg" => match attrs.iter().find(|a| a.name == "path") {
            Some(path) => {
                let value = value_of(path);
                quote_spanned!(tag.span=> ::gpui_utils::gpui::svg().path(#value))
            }
            None => quote_spanned!(tag.span=> ::gpui_utils::gpui::svg()),
        },
        // `<img src={...}/>`: GPUI's `img()` takes its source up front.
        "img" => match attrs.iter().find(|a| a.name == "src") {
            Some(src) => {
                let value = value_of(src);
                quote_spanned!(tag.span=> #gpui::img(#value))
            }
            None => return quote_spanned!(tag.span=> compile_error!("tsx!: <img> needs a `src`")),
        },
        _ if HTML_TAGS.contains(&name.as_str()) => quote_spanned!(tag.span=> #gpui::div()),
        _ => {
            let message = format!("tsx!: unknown element <{name}>");
            return quote_spanned!(tag.span=> compile_error!(#message));
        }
    };
    // `id` first: it turns the element stateful, which accessibility, clicks, and test ids
    // need. Without one, `data-testid` doubles as the id; the rest need one or the other.
    let has = |n: &str| attrs.iter().any(|a| a.name == n);
    let testid_name = own("__testid");
    // The test id is evaluated once and cloned where it's used.
    let testid = attrs.iter().find(|a| a.name == "data-testid").map(|testid| {
        let value = match &testid.value {
            AttrValue::Str(s) => quote!(#s),
            AttrValue::Expr(e) => quote!((#e)),
            AttrValue::Flag => quote!(compile_error!("tsx!: data-testid needs a value")),
        };
        quote_spanned!(testid.span=> let #testid_name = #gpui::SharedString::from(#value);)
    });
    if !has("id") {
        if testid.is_some() {
            el = quote!(#el.id(#testid_name.clone()));
        } else if let Some(attr) = attrs.iter().find(|a| a.name == "role" || a.name == "onClick" || a.name.starts_with("aria-")) {
            let message = format!("tsx!: `{}` needs an `id` or `data-testid` on <{name}>", attr.name);
            return quote_spanned!(attr.span=> compile_error!(#message));
        }
    }
    // Class strings join until a `class={...}` applier, so classes apply in source order.
    let mut classes: Vec<syn::LitStr> = Vec::new();
    let mut calls = Vec::new();
    let mut checks = Vec::new();
    let flush =
        |el: TokenStream, calls: &mut Vec<TokenStream>, classes: &mut Vec<syn::LitStr>| -> std::result::Result<TokenStream, TokenStream> {
            let mut el = quote!(#el #(#calls)*);
            calls.clear();
            if classes.is_empty() {
                return Ok(el);
            }
            let joined = classes.iter().map(syn::LitStr::value).collect::<Vec<_>>().join(" ");
            let span = classes[0].span();
            classes.clear();
            el = match tw_core::tw::parse(&joined) {
                Ok(styles) => match syn::parse2::<syn::Expr>(el) {
                    Ok(expr) => crate::tw_expand::expand(expr, styles),
                    Err(error) => error.to_compile_error(),
                },
                Err(unknown) => {
                    let message = format!("tsx!: unknown Tailwind classes: {}", unknown.join(" "));
                    return Err(Error::new(span, message).to_compile_error());
                }
            };
            Ok(el)
        };
    let bool_value = |attr: &Attr| -> std::result::Result<TokenStream, TokenStream> {
        match &attr.value {
            AttrValue::Str(s) => {
                let message = format!("tsx!: `{}` takes {{true}} or {{false}}, not a string", attr.name);
                Err(quote_spanned!(s.span()=> compile_error!(#message)))
            }
            _ => Ok(value_of(attr)),
        }
    };
    for attr in &attrs {
        let span = attr.span;
        let value = value_of(attr);
        match attr.name.as_str() {
            "id" => el = quote_spanned!(span=> #el.id(#value)),
            "src" if name == "img" => {}
            "class" => match &attr.value {
                AttrValue::Str(s) => classes.push(s.clone()),
                // `class={"flex"}` is the string form.
                AttrValue::Expr(e) if syn::parse2::<syn::LitStr>(e.clone()).is_ok() => {
                    classes.push(syn::parse2::<syn::LitStr>(e.clone()).unwrap());
                }
                _ => {
                    el = match flush(el, &mut calls, &mut classes) {
                        Ok(el) => el,
                        Err(error) => return error,
                    };
                    let element = own("__el");
                    calls.push(quote_spanned!(span=> .map(|#element| ::gpui_utils::cva::Applier::apply(#value, #element))));
                }
            },
            "role" => match &attr.value {
                AttrValue::Str(s) => {
                    let role = syn::Ident::new(&role_ident(&s.value()), s.span());
                    calls.push(quote_spanned!(span=> .role(#gpui::Role::#role)));
                }
                _ => calls.push(quote_spanned!(span=> .role(#value))),
            },
            "aria-label" => calls.push(quote_spanned!(span=> .aria_label(#value))),
            "aria-level" => calls.push(quote_spanned!(span=> .aria_level(#value))),
            "aria-checked" | "aria-pressed" => match bool_value(attr) {
                Ok(value) => calls.push(quote_spanned!(span=>
                    .aria_toggled(if #value { #gpui::Toggled::True } else { #gpui::Toggled::False }))),
                Err(error) => return error,
            },
            "aria-selected" => match bool_value(attr) {
                Ok(value) => calls.push(quote_spanned!(span=> .aria_selected(#value))),
                Err(error) => return error,
            },
            "aria-expanded" => match bool_value(attr) {
                Ok(value) => calls.push(quote_spanned!(span=> .aria_expanded(#value))),
                Err(error) => return error,
            },
            // The test selector and the platform's accessibility id, like data-testid on the web.
            "data-testid" => {
                let id = own("__id");
                calls.push(quote_spanned!(span=>
                    .accessibility_id(#testid_name.clone())
                    .debug_selector({ let #id = #testid_name.clone(); move || #id.to_string() })));
            }
            "onClick" => calls.push(quote_spanned!(span=> .on_click(#value))),
            "path" if name == "svg" => {}
            // `gpui:method={a, b}` calls `.method(a, b)`; a bare `gpui:method` calls `.method()`.
            // Like a `class={...}` applier, it applies after the classes written before it.
            other if other.starts_with("gpui:") => {
                if !classes.is_empty() {
                    el = match flush(el, &mut calls, &mut classes) {
                        Ok(el) => el,
                        Err(error) => return error,
                    };
                }
                let method = proc_macro2::Ident::new(&other["gpui:".len()..], span);
                let args = match &attr.value {
                    AttrValue::Flag => quote!(),
                    AttrValue::Str(s) => quote!(#s),
                    AttrValue::Expr(e) => quote!(#e),
                };
                calls.push(quote_spanned!(span=> .#method(#args)));
            }
            // Other `data-*` attributes have no GPUI counterpart, but their values must still
            // compile; they're type-checked, never run.
            other if other.starts_with("data-") => {
                if let AttrValue::Expr(e) = &attr.value {
                    checks.push(quote_spanned!(span=> #[allow(unreachable_code, unused_must_use)] if false { let _ = &(#e); }));
                }
            }
            other => {
                let message = format!("tsx!: unknown attribute `{other}` on <{name}>");
                return quote_spanned!(span=> compile_error!(#message));
            }
        }
    }
    let el = match flush(el, &mut calls, &mut classes) {
        Ok(el) => el,
        Err(error) => return error,
    };
    let mut calls = Vec::new();
    push_children(children, &mut calls);
    if testid.is_none() && checks.is_empty() {
        return quote!(#el #(#calls)*);
    }
    quote!({ #testid #(#checks)* #el #(#calls)* })
}

/// A component: `<Switch active={on} size={...}/>` calls `Switch(SwitchProps::builder()
/// .active(on).size(...).build())`. Attribute names become snake case (`aria-label` and
/// `ariaLabel` are `aria_label`), a bare attribute is `true`, and children pass as a
/// `children` prop holding a `Vec<AnyElement>`.
fn emit_component(tag: Tag, attrs: Vec<Attr>, children: Vec<Node>) -> TokenStream {
    let path = &tag.path;
    let turbofish = tag.generics.as_ref().map(|g| quote!(::<#g>));
    let function = quote!(#(#path)::* #turbofish);
    let mut props_path: Vec<proc_macro2::Ident> = tag.path.clone();
    let last = props_path.pop().unwrap();
    props_path.push(proc_macro2::Ident::new(&format!("{last}Props"), last.span()));
    // A spread must come first, and only once: struct update takes one value, applied first,
    // and attributes after it override its fields.
    let spreads: Vec<&Attr> = attrs.iter().filter(|a| a.name == "..").collect();
    if spreads.len() > 1 {
        return quote_spanned!(spreads[1].span=> compile_error!("tsx!: one {..props} spread per component"));
    }
    if let Some(position) = attrs.iter().position(|a| a.name == "..")
        && position > 0
    {
        return quote_spanned!(attrs[position].span=> compile_error!("tsx!: write attributes after the {..props} spread, which would otherwise override them"));
    }
    let children = flatten(children);
    // Children are given once, as an attribute or as nodes, as TypeScript requires.
    if let Some(attr) = attrs.iter().find(|a| a.name == "children")
        && !children.is_empty()
    {
        return quote_spanned!(attr.span=> compile_error!("tsx!: `children` is given twice, as an attribute and as child nodes"));
    }
    let spread = spreads.first().map(|attr| match &attr.value {
        AttrValue::Expr(e) => quote!(#e),
        _ => quote!(),
    });
    // Children as a tuple the `children` prop's type converts with `FromChildren`, so the type
    // decides what fits (one child, N children, a render closure, text). Fragments flatten
    // into their parent; a `{..spread}` has no fixed count, and more children than a tuple
    // conversion covers only fit a list, so those arrive as a `Vec<AnyElement>`.
    let children_call = if children.is_empty() {
        quote!()
    } else if children.len() > 16 || children.iter().any(|c| matches!(c, Node::Spread(_))) {
        let list = push_into(&own("__children"), children);
        quote!(.children(::gpui_utils::props::FromChildren::from_children(#list)))
    } else {
        let items = children.into_iter().map(emit_child_expr);
        quote!(.children(::gpui_utils::props::FromChildren::from_children((#(#items,)*))))
    };
    let setters = attrs.iter().filter(|a| a.name != "..").map(|attr| {
        let snake = to_snake(&attr.name);
        let snake = if spread.is_some() { format!("with_{snake}") } else { snake };
        // A Rust keyword (`type`, `for`) is a raw identifier: `r#type`.
        let setter = match syn::parse_str::<syn::Ident>(&snake) {
            Ok(_) => proc_macro2::Ident::new(&snake, attr.span),
            Err(_) => proc_macro2::Ident::new_raw(&snake, attr.span),
        };
        let value = match &attr.value {
            AttrValue::Flag => quote!(true),
            AttrValue::Str(s) => quote!(#s),
            AttrValue::Expr(e) => quote!(#e),
        };
        quote_spanned!(attr.span=> .#setter(#value))
    });
    // Over a spread, the builder starts from the props value and children override with
    // `with_children`.
    let start = match &spread {
        Some(props) => quote!(#(#props_path)::* #turbofish ::into_builder(#props)),
        None => quote!(#(#props_path)::* #turbofish ::builder()),
    };
    let children_call = match (&spread, children_call.is_empty()) {
        (Some(_), false) => {
            let inner: TokenStream = children_call.into_iter().skip(2).collect();
            quote!(.with_children #inner)
        }
        _ => children_call,
    };
    let span = tag.span;
    quote_spanned!(span=> #function(#start #(#setters)* #children_call .build()))
}

/// `aria-label` and `ariaLabel` as `aria_label`.
fn to_snake(name: &str) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        if ch == '-' {
            out.push('_');
        } else if ch.is_uppercase() {
            if !out.is_empty() {
                out.push('_');
            }
            out.extend(ch.to_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

/// `.child(...)` and `.children(...)` calls, with fragments flattened into the parent.
fn push_children(children: Vec<Node>, calls: &mut Vec<TokenStream>) {
    for child in children {
        match child {
            Node::Fragment(inner) => push_children(inner, calls),
            Node::Spread(expr) => calls.push(quote!(.children(#expr))),
            other => {
                let expr = emit_child_expr(other);
                calls.push(quote!(.child(#expr)));
            }
        }
    }
}

#[cfg(test)]
#[path = "tsx.test.rs"]
mod tests;
