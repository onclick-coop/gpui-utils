//! Writes a `cva!` config's module: an enum or bool per variant, `Props`, `classes`, and for
//! `#[tailwind]` configs `parts` and `apply`. The config is parsed and checked in `tw_core::cva`.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Ident, LitStr};
use tw_core::cva::{Condition, CvaInput, Key, all_classes, is_bool, type_ident, variant_ident};

pub fn expand(input: CvaInput) -> syn::Result<TokenStream> {
    tw_core::cva::check(&input)?;
    let CvaInput { vis, name, base, variants, defaults, compounds, .. } = &input;
    let variants_list = variants.as_deref().unwrap_or(&[]);

    let mut types = vec![];
    let mut fields = vec![];
    let mut resolve = vec![];
    for variant in variants_list {
        let field = &variant.name;
        let default = defaults.iter().find(|(name, _)| name == field).map(|(_, key)| key);
        if is_bool(variant) {
            fields.push(quote!(pub #field: Prop<bool>));
            let arm = |value: bool| {
                let list = variant.options.iter().find(|(k, _)| k.0 == value.to_string()).map(|(_, c)| c.clone()).unwrap_or_default();
                quote!(#value => &[#(#list),*])
            };
            let (t, f) = (arm(true), arm(false));
            let default = match default {
                Some(key) => {
                    let value = key.0 == "true";
                    quote!(Some(#value))
                }
                None => quote!(None),
            };
            resolve.push((
                field.clone(),
                quote! {{
                    let value: Option<bool> = match props.#field { Prop::Null => None, Prop::Is(v) => Some(v), Prop::Unset => #default };
                    if let Some(value) = value { let list: &[&'static str] = match value { #t, #f }; out.extend_from_slice(list); }
                }},
                quote!(bool),
            ));
        } else {
            let type_name = type_ident(field);
            let idents: Vec<Ident> = variant.options.iter().map(|(k, _)| variant_ident(&k.0)).collect();
            let lists: Vec<&Vec<LitStr>> = variant.options.iter().map(|(_, c)| c).collect();
            let keys: Vec<&String> = variant.options.iter().map(|(k, _)| &k.0).collect();
            types.push(quote! {
                #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
                pub enum #type_name { #(#idents),* }
                impl #type_name {
                    /// Every value, in declaration order.
                    pub const ALL: &'static [#type_name] = &[#(#type_name::#idents),*];
                    /// The key as `components` writes it.
                    pub fn key(self) -> &'static str { match self { #(#type_name::#idents => #keys),* } }
                    /// The value with this key, so one config's value passes to another's by its
                    /// key, as `components` passes the same string to each `cva` call.
                    pub fn from_key(key: &str) -> ::core::option::Option<Self> { match key { #(#keys => ::core::option::Option::Some(#type_name::#idents),)* _ => ::core::option::Option::None } }
                    /// This value's classes.
                    pub fn classes(self) -> &'static [&'static str] { match self { #(#type_name::#idents => &[#(#lists),*]),* } }
                }
            });
            fields.push(quote!(pub #field: Prop<#type_name>));
            let default = match default {
                Some(key) => {
                    let ident = variant_ident(&key.0);
                    quote!(Some(#type_name::#ident))
                }
                None => quote!(None),
            };
            resolve.push((field.clone(), quote! {{
                let value: Option<#type_name> = match props.#field { Prop::Null => None, Prop::Is(v) => Some(v), Prop::Unset => #default };
                if let Some(value) = value { out.extend_from_slice(value.classes()); }
            }}, quote!(#type_name)));
        }
    }

    // Compound variants match against the defaults overlaid with the given props.
    let compound_checks = compounds.iter().map(|compound| {
        let checks = compound.conditions.iter().map(|(name, condition)| {
            let Some(variant) = variants_list.iter().find(|v| &v.name == name) else {
                return syn::Error::new(name.span(), format!("cva!: `{name}` is not a variant")).to_compile_error();
            };
            let value = |key: &Key| -> TokenStream {
                if is_bool(variant) {
                    let b = key.0 == "true";
                    quote!(#b)
                } else {
                    let t = type_ident(name);
                    let ident = variant_ident(&key.0);
                    quote!(#t::#ident)
                }
            };
            let default = defaults.iter().find(|(n, _)| n == name).map(|(_, key)| value(key));
            let default = match default {
                Some(v) => quote!(Prop::Is(#v)),
                None => quote!(Prop::Unset),
            };
            let merged = quote!(match props.#name { Prop::Unset => #default, other => other });
            match condition {
                Condition::Is(key) => {
                    let v = value(key);
                    quote!((#merged == Prop::Is(#v)))
                }
                Condition::AnyOf(keys) => {
                    let vs = keys.iter().map(value);
                    quote!([#(Prop::Is(#vs)),*].contains(&#merged))
                }
            }
        });
        let class = &compound.class;
        let class_name = &compound.class_name;
        quote! {
            if true #(&& #checks)* {
                out.extend_from_slice(&[#(#class),*]);
                out.extend_from_slice(&[#(#class_name),*]);
            }
        }
    });

    let resolve_blocks = resolve.iter().map(|(_, block, _)| block);
    let no_variants = variants.is_none();
    let body = if no_variants {
        quote!()
    } else {
        quote! {
            #(#resolve_blocks)*
            #(#compound_checks)*
        }
    };

    let apply = input.tailwind.then(|| tailwind_apply(&input));
    // `#[tailwind]` configs take compiled classes in props (`tw_class!("...")`), so they style
    // the element; plain configs take strings, as cva does.
    let (class_ty, class_text) =
        if input.tailwind { (quote!(::gpui_utils::tw::TwClass), quote!(c.text)) } else { (quote!(&'static str), quote!(*c)) };
    // For `#[tailwind]` configs, a function with the module's name, as `buttonVariants({...})`
    // is called in the original: `class={button_variants(props)}` in `tsx!` styles the element.
    let function = input.tailwind.then(|| {
        let doc = format!("Styles an element with the classes these props resolve to, as `{name}::apply` does.");
        quote! {
            #[doc = #doc]
            #[allow(dead_code)]
            #vis fn #name<E: ::gpui_utils::gpui::Styled + ::gpui_utils::gpui::InteractiveElement>(props: #name::Props) -> impl FnOnce(E) -> E {
                move |element| #name::apply(element, &props)
            }
        }
    });
    Ok(quote! {
        #vis mod #name {
            #[allow(unused_imports)]
            use super::*;
            #[allow(unused_imports)]
            use ::gpui_utils::cva::Prop;
            #(#types)*

            /// The props this config takes: each variant, plus `class` and `className`.
            #[derive(Clone, Debug, Default, PartialEq)]
            pub struct Props {
                #(#fields,)*
                pub class: Vec<#class_ty>,
                pub class_name: Vec<#class_ty>,
            }

            /// The base classes.
            pub const BASE: &[&str] = &[#(#base),*];

            /// Resolves the classes for these props, in cva's order: base, each variant,
            /// matching compound variants, then `class` and `className`.
            pub fn classes(props: &Props) -> Vec<&'static str> {
                let mut out = config_classes(props);
                out.extend(props.class.iter().map(|c| #class_text));
                out.extend(props.class_name.iter().map(|c| #class_text));
                // Empty strings drop out, as clsx drops them.
                out.retain(|c| !c.is_empty());
                out
            }

            /// The classes the config itself resolves to: base, variants, and compounds.
            #[allow(clippy::vec_init_then_push)]
            fn config_classes(props: &Props) -> Vec<&'static str> {
                let mut out: Vec<&'static str> = BASE.to_vec();
                #body
                out
            }

            #apply
        }

        #function
    })
}

/// For `#[tailwind]` configs: `parts` maps each class string to its styles, compiled by
/// `tw!`'s parser, and `apply` styles an element with the classes the props resolve to,
/// merging their hover and focus-visible styles.
fn tailwind_apply(input: &CvaInput) -> TokenStream {
    let mut seen = std::collections::HashSet::new();
    let arms = all_classes(input).into_iter().filter(|literal| seen.insert(literal.value())).map(|literal| {
        let styles = tw_core::tw::parse(&literal.value()).expect("checked in expand");
        let parts = tw_core::tw::parts_tokens(&styles);
        quote!(#literal => #parts,)
    });
    let theme = tw_core::tw::tokens::path().display().to_string();
    quote! {
        // Rebuilds the caller when its theme changes.
        const _: &[u8] = include_bytes!(#theme);

        /// The styles one of this config's class strings compiles to.
        pub fn parts(class: &str) -> ::gpui_utils::tw::TwParts {
            match class {
                #(#arms)*
                _ => ::gpui_utils::tw::TwParts { base: |s| s, hover: None, focus: None, focus_visible: None, responsive: |s| s },
            }
        }

        /// Styles `element` with the classes these props resolve to.
        pub fn apply<E: ::gpui_utils::gpui::Styled + ::gpui_utils::gpui::InteractiveElement>(element: E, props: &Props) -> E {
            let config = config_classes(props).into_iter().map(parts);
            let passed = props.class.iter().chain(props.class_name.iter()).map(|c| c.parts);
            ::gpui_utils::tw::apply_parts(element, config.chain(passed))
        }
    }
}
