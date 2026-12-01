//! Compile-time styling macros for gpui-utils: `tw!` turns a Tailwind class string into
//! GPUI style calls, with values from the calling crate's `tw.theme.json`, and `cva!`
//! ports class-variance-authority. An unknown class or variant is a compile error.

mod cva_expand;
mod props;
mod routes_expand;
mod tsx;
mod tw_expand;

use tw_core::tw::{self, tokens};

use proc_macro::TokenStream;
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::{Expr, LitStr, Token, parse_macro_input};

struct TwInput {
    /// `theme = "path.json"`: a theme file other than the crate's `tw.theme.json`, relative
    /// to the crate, for tests that check classes against a theme of their own.
    theme: Option<LitStr>,
    element: Expr,
    classes: LitStr,
}

impl Parse for TwInput {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut theme = None;
        if input.peek(syn::Ident) && input.peek2(Token![=]) {
            let key: syn::Ident = input.parse()?;
            if key != "theme" {
                return Err(syn::Error::new(key.span(), "tw!: the only option is `theme = \"path.json\"`"));
            }
            input.parse::<Token![=]>()?;
            theme = Some(input.parse()?);
            input.parse::<Token![,]>()?;
        }
        let element = input.parse()?;
        input.parse::<Token![,]>()?;
        let classes = input.parse()?;
        Ok(TwInput { theme, element, classes })
    }
}

/// Applies Tailwind classes to an element: `tw!(div(), "flex items-center gap-3")`.
///
/// State classes (`hover:`, `focus-visible:`, `hover-focus:`) need an interactive
/// element; breakpoint classes (`lg:`, `max-sm:`) check the window width each render.
/// Values come from the calling crate's `tw.theme.json`; see `gpui_utils::tw`.
#[proc_macro]
pub fn tw(input: TokenStream) -> TokenStream {
    let TwInput { theme, element, classes } = parse_macro_input!(input as TwInput);
    let run = || {
        let styles = match tw::parse(&classes.value()) {
            Ok(styles) => styles,
            Err(unknown) => {
                let message = format!("tw!: unknown Tailwind classes: {}", unknown.join(" "));
                return syn::Error::new(classes.span(), message).to_compile_error();
            }
        };
        tw_expand::expand(element, styles)
    };
    match theme {
        None => run().into(),
        Some(path) => {
            let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
            let full = std::path::Path::new(&dir).join(path.value());
            match tokens::load(&full) {
                Ok(theme) => tokens::with_theme(theme, full, run).into(),
                Err(message) => syn::Error::new(path.span(), message).to_compile_error().into(),
            }
        }
    }
}

/// A typed builder for a component's props; see the `props` module docs.
#[proc_macro_derive(Props, attributes(prop))]
pub fn derive_props(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as syn::DeriveInput);
    props::derive(input).unwrap_or_else(|error| error.to_compile_error()).into()
}

/// TSX-like markup that expands to GPUI builder calls; see the `tsx` module docs.
#[proc_macro]
pub fn tsx(input: TokenStream) -> TokenStream {
    tsx::expand(input.into()).unwrap_or_else(|error| error.to_compile_error()).into()
}

/// A class string compiled for a `#[tailwind]` `cva!` config's `class` or `class_name` prop:
/// `tw_class!("bg-zinc-100")`. An unknown class is a compile error.
#[proc_macro]
pub fn tw_class(input: TokenStream) -> TokenStream {
    let literal = parse_macro_input!(input as LitStr);
    match tw::parse(&literal.value()) {
        Ok(styles) => {
            let parts = tw::parts_tokens(&styles);
            let theme = tokens::path().display().to_string();
            quote!({
                const _: &[u8] = include_bytes!(#theme);
                ::gpui_utils::tw::TwClass { text: #literal, parts: #parts }
            })
            .into()
        }
        Err(unknown) => {
            let message = format!("tw_class!: unknown Tailwind classes: {}", unknown.join(" "));
            syn::Error::new(literal.span(), message).to_compile_error().into()
        }
    }
}

/// A theme color as a value, resolved at compile time as a `bg-*` class resolves its color:
/// `tw_color!("lavender-300")`, `tw_color!("white/6")`, or `tw_color!("[#c4a7ff]")`. An
/// unknown color is a compile error. For code that needs the color's numbers, such as a
/// swatch that prints its hex.
#[proc_macro]
pub fn tw_color(input: TokenStream) -> TokenStream {
    // A literal, or `concat!` of literals, which a `macro_rules!` passes through unexpanded.
    let literal = match syn::parse::<LitStr>(input.clone()) {
        Ok(literal) => literal,
        Err(_) => match syn::parse::<syn::ExprMacro>(input) {
            Ok(call) if call.mac.path.is_ident("concat") => {
                let parts = match call.mac.parse_body_with(syn::punctuated::Punctuated::<LitStr, syn::Token![,]>::parse_terminated) {
                    Ok(parts) => parts,
                    Err(error) => return error.to_compile_error().into(),
                };
                let text: String = parts.iter().map(LitStr::value).collect();
                LitStr::new(&text, parts.first().map_or_else(proc_macro2::Span::call_site, LitStr::span))
            }
            _ => {
                return syn::Error::new(proc_macro2::Span::call_site(), "tw_color!: expected a string literal or concat! of them")
                    .to_compile_error()
                    .into();
            }
        },
    };
    match tw::color_value(&literal.value()) {
        Some([r, g, b, a]) => {
            let theme = tokens::path().display().to_string();
            quote!({
                const _: &[u8] = include_bytes!(#theme);
                ::gpui_utils::tw::TwColor { r: #r, g: #g, b: #b, a: #a }
            })
            .into()
        }
        None => {
            let message = format!("tw_color!: unknown color `{}`", literal.value());
            syn::Error::new(literal.span(), message).to_compile_error().into()
        }
    }
}

/// class-variance-authority's `cva` as a typed module; see the `cva` module docs.
#[proc_macro]
pub fn cva(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as tw_core::cva::CvaInput);
    cva_expand::expand(input).unwrap_or_else(|error| error.to_compile_error()).into()
}

/// A Vue Router-shaped config as a typed enum of routes; see `gpui_utils::router`.
#[proc_macro]
pub fn routes(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as tw_core::routes::RoutesInput);
    routes_expand::expand(input).unwrap_or_else(|error| error.to_compile_error()).into()
}

