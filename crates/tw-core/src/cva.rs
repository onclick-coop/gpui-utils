//! `cva!`: class-variance-authority 0.7.1's `cva` as a typed, compile-time macro.
//!
//! ```ignore
//! cva! {
//!     pub mod button {
//!         base: ["flex", "items-center"],
//!         variants: {
//!             color: { primary: ["bg-primary"], ghost_rose: ["text-rose-400"] },
//!             disabled: { true: ["opacity-50"], false: [] },
//!             size: { 0: ["h-10"], 1: ["h-14"] },
//!         },
//!         default_variants: { color: primary, size: 1 },
//!         compound_variants: [
//!             { conditions: { color: [primary, ghost_rose], disabled: false }, class: ["x"], class_name: [] },
//!         ],
//!     }
//! }
//! ```
//!
//! Each variant becomes an enum (keys in CamelCase, numeric keys as `V0`), or `bool`
//! when its keys are `true` and `false`. `Props` holds each variant as a `Prop`:
//! `Unset` is `undefined` (the default applies), `Null` is `null` (the variant is
//! off). `classes(&Props)` resolves classes exactly as `cva` does. A wrong variant
//! name or value is a compile error, like TypeScript's `VariantProps`.
//!
//! This module parses and checks a config; `gpui-utils-macros` writes the module from it.

use proc_macro2::Span;
use syn::parse::{Parse, ParseStream};
use syn::{Ident, LitStr, Token, Visibility, braced, bracketed};

/// A variant key as written: an identifier, `true`/`false`, an integer, or a string.
#[derive(Clone, PartialEq)]
pub struct Key(pub String);

impl Parse for Key {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        if input.peek(syn::LitInt) {
            return Ok(Key(input.parse::<syn::LitInt>()?.base10_digits().to_owned()));
        }
        if input.peek(syn::LitBool) {
            return Ok(Key(input.parse::<syn::LitBool>()?.value.to_string()));
        }
        if input.peek(LitStr) {
            return Ok(Key(input.parse::<LitStr>()?.value()));
        }
        Ok(Key(syn::ext::IdentExt::parse_any(input).map(|i: Ident| i.to_string())?))
    }
}

pub fn classes(input: ParseStream) -> syn::Result<Vec<LitStr>> {
    let content;
    bracketed!(content in input);
    Ok(content.parse_terminated(|i| i.parse::<LitStr>(), Token![,])?.into_iter().collect())
}

pub struct Variant {
    pub name: Ident,
    pub options: Vec<(Key, Vec<LitStr>)>,
}

pub enum Condition {
    Is(Key),
    AnyOf(Vec<Key>),
}

pub struct Compound {
    pub conditions: Vec<(Ident, Condition)>,
    pub class: Vec<LitStr>,
    pub class_name: Vec<LitStr>,
}

pub struct CvaInput {
    pub tailwind: bool,
    pub vis: Visibility,
    pub name: Ident,
    pub base: Vec<LitStr>,
    /// `None` when the config has no `variants` at all, as `cva(base)` alone.
    pub variants: Option<Vec<Variant>>,
    pub defaults: Vec<(Ident, Key)>,
    pub compounds: Vec<Compound>,
}

impl Parse for CvaInput {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let attrs = input.call(syn::Attribute::parse_outer)?;
        let tailwind = attrs.iter().any(|a| a.path().is_ident("tailwind"));
        let vis = input.parse()?;
        input.parse::<Token![mod]>()?;
        let name = input.parse()?;
        let body;
        braced!(body in input);
        let mut out = CvaInput { tailwind, vis, name, base: vec![], variants: None, defaults: vec![], compounds: vec![] };
        while !body.is_empty() {
            let field: Ident = body.parse()?;
            body.parse::<Token![:]>()?;
            match field.to_string().as_str() {
                "base" => out.base = classes(&body)?,
                "variants" => {
                    let list;
                    braced!(list in body);
                    let mut variants = vec![];
                    while !list.is_empty() {
                        let name: Ident = list.parse()?;
                        list.parse::<Token![:]>()?;
                        let options_body;
                        braced!(options_body in list);
                        let mut options = vec![];
                        while !options_body.is_empty() {
                            let key: Key = options_body.parse()?;
                            options_body.parse::<Token![:]>()?;
                            options.push((key, classes(&options_body)?));
                            let _ = options_body.parse::<Option<Token![,]>>()?;
                        }
                        variants.push(Variant { name, options });
                        let _ = list.parse::<Option<Token![,]>>()?;
                    }
                    out.variants = Some(variants);
                }
                "default_variants" => {
                    let list;
                    braced!(list in body);
                    while !list.is_empty() {
                        let name: Ident = list.parse()?;
                        list.parse::<Token![:]>()?;
                        // A repeated key: the last wins, as in a JavaScript object literal.
                        out.defaults.retain(|(n, _)| n != &name);
                        out.defaults.push((name, list.parse()?));
                        let _ = list.parse::<Option<Token![,]>>()?;
                    }
                }
                "compound_variants" => {
                    let list;
                    bracketed!(list in body);
                    while !list.is_empty() {
                        let item;
                        braced!(item in list);
                        let mut compound = Compound { conditions: vec![], class: vec![], class_name: vec![] };
                        while !item.is_empty() {
                            let key: Ident = item.parse()?;
                            item.parse::<Token![:]>()?;
                            match key.to_string().as_str() {
                                "conditions" => {
                                    let conditions;
                                    braced!(conditions in item);
                                    while !conditions.is_empty() {
                                        let name: Ident = conditions.parse()?;
                                        conditions.parse::<Token![:]>()?;
                                        let condition = if conditions.peek(syn::token::Bracket) {
                                            let any;
                                            bracketed!(any in conditions);
                                            Condition::AnyOf(any.parse_terminated(Key::parse, Token![,])?.into_iter().collect())
                                        } else {
                                            Condition::Is(conditions.parse()?)
                                        };
                                        compound.conditions.retain(|(n, _)| n != &name);
                                        compound.conditions.push((name, condition));
                                        let _ = conditions.parse::<Option<Token![,]>>()?;
                                    }
                                }
                                "class" => compound.class = classes(&item)?,
                                "class_name" => compound.class_name = classes(&item)?,
                                other => return Err(syn::Error::new(key.span(), format!("cva!: unknown compound field `{other}`"))),
                            }
                            let _ = item.parse::<Option<Token![,]>>()?;
                        }
                        out.compounds.push(compound);
                        let _ = list.parse::<Option<Token![,]>>()?;
                    }
                }
                other => return Err(syn::Error::new(field.span(), format!("cva!: unknown field `{other}`"))),
            }
            let _ = body.parse::<Option<Token![,]>>()?;
        }
        Ok(out)
    }
}

/// `ghost-rose` → `GhostRose`, `0` → `V0`.
pub fn variant_ident(key: &str) -> Ident {
    let mut out = String::new();
    if key.starts_with(|c: char| c.is_ascii_digit()) {
        out.push('V');
    }
    let mut upper = true;
    for c in key.chars() {
        if c == '-' || c == '_' || c == '.' {
            upper = true;
        } else if upper {
            out.extend(c.to_uppercase());
            upper = false;
        } else {
            out.push(c);
        }
    }
    Ident::new(&out, Span::call_site())
}

pub fn type_ident(name: &Ident) -> Ident {
    variant_ident(&name.to_string())
}

pub fn is_bool(variant: &Variant) -> bool {
    variant.options.iter().all(|(key, _)| key.0 == "true" || key.0 == "false")
}

/// Every class literal a config names: base, each variant's, and each compound's.
pub fn all_classes(input: &CvaInput) -> Vec<LitStr> {
    let mut out = input.base.clone();
    for variant in input.variants.iter().flatten() {
        for (_, list) in &variant.options {
            out.extend(list.iter().cloned());
        }
    }
    for compound in &input.compounds {
        out.extend(compound.class.iter().cloned());
        out.extend(compound.class_name.iter().cloned());
    }
    out
}

/// Checks a config before it's written: every class parses when the config is `#[tailwind]`,
/// a true/false variant's defaults and conditions are `true` or `false`, and each default is
/// one of its variant's values. cva itself would quietly match nothing in each case.
pub fn check(input: &CvaInput) -> syn::Result<()> {
    if input.tailwind {
        for literal in all_classes(input) {
            if let Err(unknown) = crate::tw::parse(&literal.value()) {
                return Err(syn::Error::new(literal.span(), format!("cva!: unknown Tailwind classes: {}", unknown.join(" "))));
            }
        }
    }
    let CvaInput { variants, defaults, compounds, .. } = input;
    let variants_list = variants.as_deref().unwrap_or(&[]);
    // A true/false variant takes only `true` or `false`, as an enum variant takes only its
    // own keys; cva would quietly match nothing.
    let bool_key = |name: &Ident, key: &Key| -> syn::Result<()> {
        match variants_list.iter().find(|v| &v.name == name) {
            Some(v) if is_bool(v) && key.0 != "true" && key.0 != "false" => {
                Err(syn::Error::new(name.span(), format!("cva!: `{name}` is a true/false variant, so `{}` isn't one of its values", key.0)))
            }
            _ => Ok(()),
        }
    };
    for (name, key) in defaults {
        bool_key(name, key)?;
    }
    for compound in compounds {
        for (name, condition) in &compound.conditions {
            match condition {
                Condition::Is(key) => bool_key(name, key)?,
                Condition::AnyOf(keys) => keys.iter().try_for_each(|k| bool_key(name, k))?,
            }
        }
    }

    for variant in variants_list {
        let field = &variant.name;
        if is_bool(variant) {
            continue;
        }
        if let Some((_, key)) = defaults.iter().find(|(name, _)| name == field)
            && !variant.options.iter().any(|(k, _)| k.0 == key.0)
        {
            return Err(syn::Error::new(field.span(), format!("cva!: default `{}` is not a value of `{field}`", key.0)));
        }
    }
    Ok(())
}
