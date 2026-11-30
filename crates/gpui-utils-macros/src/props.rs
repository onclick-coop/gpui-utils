//! `#[derive(Props)]`: a typed builder for a component's props, which `tsx!` calls for a
//! capitalized tag. `<Switch active={on} size={SwitchSize::Lg}/>` becomes
//! `Switch(SwitchProps::builder().active(on).size(SwitchSize::Lg).build())`.
//!
//! - A field is required unless it has `#[prop(default)]` (its type's `Default`) or
//!   `#[prop(default = expr)]`. Each required field has a type parameter on the builder that
//!   records whether it's set, so `build()` exists only once all are, and setting one twice
//!   fails: a missing or repeated prop is a compile error, as in TypeScript.
//! - `#[prop(into)]` takes anything that converts into the field's type, as `&str` for a
//!   `SharedString`.
//! - An `Option<T>` field is optional and its setter takes the `T`; with `#[prop(nullable)]`
//!   the setter takes the `Option<T>` itself, so a caller can pass `None`, as Vue's
//!   `default: null` prop takes `null`.
//! - An unknown prop has no setter, and a wrongly typed value doesn't fit the setter, so both
//!   are compile errors too.

use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use syn::{Data, DeriveInput, Error, Fields, Ident, Result, Type};

struct Field {
    name: Ident,
    ty: Type,
    default: Option<TokenStream>,
    into: bool,
    /// The setter takes the `Option` itself, so a caller can pass `None`, as Vue's `default: null`.
    nullable: bool,
}

pub fn derive(input: DeriveInput) -> Result<TokenStream> {
    let Data::Struct(data) = &input.data else {
        return Err(Error::new(Span::call_site(), "Props: derive it on a struct with named fields"));
    };
    let Fields::Named(named) = &data.fields else {
        return Err(Error::new(Span::call_site(), "Props: derive it on a struct with named fields"));
    };
    let mut fields = Vec::new();
    for field in &named.named {
        let mut default = None;
        let mut into = false;
        let mut nullable = false;
        for attr in field.attrs.iter().filter(|a| a.path().is_ident("prop")) {
            attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("default") {
                    default = Some(if meta.input.peek(syn::Token![=]) {
                        let value: syn::Expr = meta.value()?.parse()?;
                        quote!(#value)
                    } else {
                        quote!(::core::default::Default::default())
                    });
                    Ok(())
                } else if meta.path.is_ident("into") {
                    into = true;
                    Ok(())
                } else if meta.path.is_ident("nullable") {
                    nullable = true;
                    Ok(())
                } else {
                    Err(meta.error("Props: expected `default`, `default = ...`, `into`, or `nullable`"))
                }
            })?;
        }
        // An `Option` field is optional on its own, as TypeScript's `x?: T`.
        if default.is_none() && single_arg(&field.ty, "Option").is_some() {
            default = Some(quote!(::core::option::Option::None));
        }
        let name = field.ident.clone().unwrap();
        // The builder's own names.
        if ["build", "builder", "into_builder", "__state"].contains(&name.to_string().as_str()) {
            return Err(Error::new(name.span(), format!("Props: `{name}` is the builder's own name; rename the prop")));
        }
        if nullable && single_arg(&field.ty, "Option").is_none() {
            return Err(Error::new(name.span(), "Props: `nullable` is for an `Option` field"));
        }
        fields.push(Field { name, ty: field.ty.clone(), default, into, nullable });
    }
    // `x` and `with_x` would both make a `with_x` setter for spreads.
    for field in &fields {
        let unraw = syn::ext::IdentExt::unraw(&field.name).to_string();
        if let Some(base) = unraw.strip_prefix("with_")
            && fields.iter().any(|f| syn::ext::IdentExt::unraw(&f.name) == base)
        {
            return Err(Error::new(
                field.name.span(),
                format!("Props: `{unraw}` clashes with the `with_{base}` setter that `{base}` gets over a spread"),
            ));
        }
    }

    let name = &input.ident;
    let vis = &input.vis;
    // The struct's own generics: parameters with bounds (`sp`), as arguments (`sa`), and its
    // where clause (`wc`), which the builder and every impl carry ahead of the prop markers.
    let sp: Vec<TokenStream> = input.generics.params.iter().map(|p| quote!(#p)).collect();
    let sa: Vec<TokenStream> = input
        .generics
        .params
        .iter()
        .map(|p| match p {
            syn::GenericParam::Type(t) => {
                let ident = &t.ident;
                quote!(#ident)
            }
            syn::GenericParam::Lifetime(l) => {
                let lifetime = &l.lifetime;
                quote!(#lifetime)
            }
            syn::GenericParam::Const(c) => {
                let ident = &c.ident;
                quote!(#ident)
            }
        })
        .collect();
    let wc = &input.generics.where_clause;
    let sp_bare: Vec<TokenStream> = input
        .generics
        .params
        .iter()
        .map(|p| match p {
            syn::GenericParam::Type(t) => {
                let (ident, bounds) = (&t.ident, &t.bounds);
                if bounds.is_empty() { quote!(#ident) } else { quote!(#ident: #bounds) }
            }
            // A const parameter's default belongs only on the struct.
            syn::GenericParam::Const(c) => {
                let (ident, ty) = (&c.ident, &c.ty);
                quote!(const #ident: #ty)
            }
            other => quote!(#other),
        })
        .collect();
    let builder = format_ident!("{name}Builder");
    let complete = format_ident!("{name}Complete");
    let required: Vec<&Field> = fields.iter().filter(|f| f.default.is_none()).collect();
    let required_names = required.iter().map(|f| f.name.to_string()).collect::<Vec<_>>().join("`, `");
    let params: Vec<Ident> = (0..required.len()).map(|i| format_ident!("P{i}")).collect();
    let slots = fields.iter().map(|f| {
        let (field, ty) = (&f.name, &f.ty);
        quote!(#field: ::core::option::Option<#ty>)
    });
    let names: Vec<&Ident> = fields.iter().map(|f| &f.name).collect();
    let unset = params.iter().map(|_| quote!(::gpui_utils::props::Unset));
    let all_set = params.iter().map(|_| quote!(::gpui_utils::props::Set));

    let setters = fields.iter().map(|field| {
        let field_name = &field.name;
        let (arg_ty, value) = setter_arg(field);
        let doc = format!("Sets `{field_name}`.");
        match required.iter().position(|r| r.name == field.name) {
            // An optional prop keeps the builder's type.
            None => quote! {
                impl<#(#sp_bare,)* #(#params),*> #builder<#(#sa,)* #(#params),*> #wc {
                    #[doc = #doc]
                    pub fn #field_name(mut self, value: #arg_ty) -> Self {
                        self.#field_name = ::core::option::Option::Some(#value);
                        self
                    }
                }
            },
            // A required prop moves its parameter from Unset to Set, once.
            Some(index) => {
                let before =
                    params.iter().enumerate().map(|(i, p)| if i == index { quote!(::gpui_utils::props::Unset) } else { quote!(#p) });
                let after = params.iter().enumerate().map(|(i, p)| if i == index { quote!(::gpui_utils::props::Set) } else { quote!(#p) });
                let generics = params.iter().enumerate().filter(|(i, _)| *i != index).map(|(_, p)| p);
                let moves = names
                    .iter()
                    .map(|n| if *n == field_name { quote!(#n: ::core::option::Option::Some(#value)) } else { quote!(#n: self.#n) });
                quote! {
                    impl<#(#sp_bare,)* #(#generics),*> #builder<#(#sa,)* #(#before),*> #wc {
                        #[doc = #doc]
                        pub fn #field_name(self, value: #arg_ty) -> #builder<#(#sa,)* #(#after),*> {
                            #builder { #(#moves,)* __state: ::core::marker::PhantomData }
                        }
                    }
                }
            }
        }
    });
    let builds = fields.iter().map(|field| {
        let field_name = &field.name;
        match &field.default {
            Some(default) => quote!(#field_name: self.#field_name.unwrap_or_else(|| #default)),
            None => quote!(#field_name: self.#field_name.expect("set, as the builder's type records")),
        }
    });
    // Spreads: a whole props value starts a builder with everything set, and `with_*`
    // setters override fields after it, in any state. tsx! calls them only after `{..props}`,
    // so the plain setters still catch a prop written twice.
    let from_fields = names.iter().map(|n| quote!(#n: ::core::option::Option::Some(props.#n)));
    let overrides = fields.iter().map(|field| {
        let field_name = &field.name;
        // A raw field name (`r#type`) loses its `r#` here: `with_type`.
        let with = format_ident!("with_{}", syn::ext::IdentExt::unraw(field_name));
        let (arg_ty, value) = setter_arg(field);
        let doc = format!("Sets `{field_name}` over a spread.");
        quote! {
            #[doc = #doc]
            pub fn #with(mut self, value: #arg_ty) -> Self {
                self.#field_name = ::core::option::Option::Some(#value);
                self
            }
        }
    });
    let all_set_again: Vec<TokenStream> = params.iter().map(|_| quote!(::gpui_utils::props::Set)).collect();
    let message = format!("<{}> is missing a required prop: `{required_names}`", name.to_string().trim_end_matches("Props"));
    let none = names.iter().map(|n| quote!(#n: ::core::option::Option::None));

    Ok(quote! {
        #[doc = "The typed builder `tsx!` calls for these props."]
        #[must_use]
        #vis struct #builder<#(#sp,)* #(#params = ::gpui_utils::props::Unset),*> #wc {
            #(#slots,)*
            __state: ::core::marker::PhantomData<(#(#params,)*)>,
        }

        impl<#(#sp_bare),*> #name<#(#sa),*> #wc {
            /// A builder holding these props, for a spread (`{..props}`) that attributes override.
            pub fn into_builder(self) -> #builder<#(#sa,)* #(#all_set_again),*> {
                ::core::convert::From::from(self)
            }

            /// A builder with every prop unset.
            pub fn builder() -> #builder<#(#sa,)* #(#unset),*> {
                #builder { #(#none,)* __state: ::core::marker::PhantomData }
            }
        }

        #(#setters)*

        #[doc = "Holds once every required prop is set."]
        #[diagnostic::on_unimplemented(message = #message, label = "a required prop is missing here")]
        #vis trait #complete {}
        impl<#(#sp_bare),*> #complete for #builder<#(#sa,)* #(#all_set),*> #wc {}

        impl<#(#sp_bare),*> ::core::convert::From<#name<#(#sa),*>> for #builder<#(#sa,)* #(#all_set_again),*> #wc {
            fn from(props: #name<#(#sa),*>) -> Self {
                #builder { #(#from_fields,)* __state: ::core::marker::PhantomData }
            }
        }

        impl<#(#sp_bare,)* #(#params),*> #builder<#(#sa,)* #(#params),*> #wc {
            #(#overrides)*
        }

        impl<#(#sp_bare,)* #(#params),*> #builder<#(#sa,)* #(#params),*> #wc {
            /// The props, once every required one is set.
            pub fn build(self) -> #name<#(#sa),*>
            where
                Self: #complete,
            {
                #name { #(#builds,)* }
            }
        }
    })
}

/// A setter's argument type and how it becomes the field's value:
/// - `#[prop(into)]` takes anything that converts into the field's type;
/// - an `Option<T>` field is an optional prop, as TypeScript's `x?: T`: left out it's `None`,
///   and its setter takes the `T` (by the same rules) and wraps it in `Some`;
/// - a `Box<dyn Trait>` or `Rc<dyn Trait>` field (a callback or render prop) takes the
///   unboxed `impl Trait`, so a plain closure fits and its parameter types are inferred.
fn setter_arg(field: &Field) -> (TokenStream, TokenStream) {
    // `children` keeps its type: `FromChildren` converts what tsx! passes, boxing included.
    if field.name == "children" {
        let ty = &field.ty;
        return (quote!(#ty), quote!(value));
    }
    // A nullable `Option<T>` takes the `Option`, each value converting when `into` is set.
    if field.nullable {
        let inner = single_arg(&field.ty, "Option").expect("checked in derive");
        return if field.into {
            (quote!(::core::option::Option<impl ::core::convert::Into<#inner>>), quote!(value.map(::core::convert::Into::into)))
        } else {
            (quote!(::core::option::Option<#inner>), quote!(value))
        };
    }
    let (arg, wrap) = arg_for(&field.ty, field.into);
    (arg, wrap(quote!(value)))
}

type Wrap = Box<dyn Fn(TokenStream) -> TokenStream>;

fn arg_for(ty: &Type, into: bool) -> (TokenStream, Wrap) {
    if let Some(inner) = single_arg(ty, "Option") {
        let (arg, wrap) = arg_for(inner, into);
        return (
            arg,
            Box::new(move |v| {
                let v = wrap(v);
                quote!(::core::option::Option::Some(#v))
            }),
        );
    }
    for (pointer, ctor) in [("Box", quote!(::std::boxed::Box::new)), ("Rc", quote!(::std::rc::Rc::new))] {
        if let Some(Type::TraitObject(object)) = single_arg(ty, pointer) {
            let bounds = &object.bounds;
            return (quote!(impl #bounds + 'static), Box::new(move |v| quote!(#ctor(#v))));
        }
    }
    if into {
        return (quote!(impl ::core::convert::Into<#ty>), Box::new(|v| quote!(::core::convert::Into::into(#v))));
    }
    (quote!(#ty), Box::new(|v| v))
}

/// `T` in `Wrapper<T>` when the type's last path segment is `wrapper`.
fn single_arg<'a>(ty: &'a Type, wrapper: &str) -> Option<&'a Type> {
    let Type::Path(path) = ty else { return None };
    let last = path.path.segments.last()?;
    if last.ident != wrapper {
        return None;
    }
    let syn::PathArguments::AngleBracketed(args) = &last.arguments else { return None };
    match args.args.first()? {
        syn::GenericArgument::Type(inner) => Some(inner),
        _ => None,
    }
}
