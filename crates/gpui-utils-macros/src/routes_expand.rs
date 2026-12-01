//! Writes a `routes!` config's enum: a variant per route, with its params as fields, the
//! route's `name()`, `title()` and `parent()`, and the `Routes` impl the router reads. The
//! config is parsed and checked in `tw_core::routes`.

use proc_macro2::TokenStream;
use quote::quote;
use tw_core::routes::{Route, RoutesInput};

pub fn expand(input: RoutesInput) -> syn::Result<TokenStream> {
    tw_core::routes::check(&input)?;
    let RoutesInput { attrs, vis, name, routes } = &input;

    let variants = routes.iter().map(|route| {
        let variant = route.variant();
        let params = &route.params;
        if params.is_empty() { quote!(#variant) } else { quote!(#variant { #(#params: ::gpui_utils::gpui::SharedString),* }) }
    });
    // A pattern that matches a route whatever its params hold.
    let pattern = |route: &Route| {
        let variant = route.variant();
        if route.params.is_empty() { quote!(#name::#variant) } else { quote!(#name::#variant { .. }) }
    };
    // A value of a route that takes no params, as a parent or a redirect target is.
    let value = |route: &Route| {
        let variant = route.variant();
        quote!(#name::#variant)
    };
    let find = |key: &syn::Ident| routes.iter().find(|r| r.key == *key).expect("checked");

    let name_arms = routes.iter().map(|route| {
        let pattern = pattern(route);
        let key = route.key.to_string();
        quote!(#pattern => #key)
    });
    let title_arms = routes.iter().map(|route| {
        let pattern = pattern(route);
        match &route.title {
            Some(title) => quote!(#pattern => ::core::option::Option::Some(#title)),
            None => quote!(#pattern => ::core::option::Option::None),
        }
    });
    let parent_arms = routes.iter().map(|route| {
        let pattern = pattern(route);
        match route.parent {
            Some(index) => {
                let parent = value(&routes[index]);
                quote!(#pattern => ::core::option::Option::Some(#parent))
            }
            None => quote!(#pattern => ::core::option::Option::None),
        }
    });
    let redirect_arms = routes.iter().map(|route| {
        let pattern = pattern(route);
        match &route.redirect {
            Some(target) => {
                let target = value(find(target));
                quote!(#pattern => ::core::option::Option::Some(#target))
            }
            None => quote!(#pattern => ::core::option::Option::None),
        }
    });

    Ok(quote! {
        #(#attrs)*
        #[derive(Clone, Debug, PartialEq, Eq, Hash)]
        #vis enum #name {
            #(#variants,)*
        }

        impl #name {
            /// The route's name, as written in `routes!`.
            #vis fn name(&self) -> &'static str {
                match self { #(#name_arms,)* }
            }

            /// The route's own title, if it has one.
            #vis fn title(&self) -> ::core::option::Option<&'static str> {
                match self { #(#title_arms,)* }
            }

            /// The route this one is a child of.
            #vis fn parent(&self) -> ::core::option::Option<Self> {
                match self { #(#parent_arms,)* }
            }

            /// The route this one redirects to.
            #vis fn redirect(&self) -> ::core::option::Option<Self> {
                match self { #(#redirect_arms,)* }
            }
        }

        impl ::gpui_utils::router::Routes for #name {
            fn name(&self) -> &'static str {
                #name::name(self)
            }

            fn title(&self) -> ::core::option::Option<&'static str> {
                #name::title(self)
            }

            fn parent(&self) -> ::core::option::Option<Self> {
                #name::parent(self)
            }

            fn redirect(&self) -> ::core::option::Option<Self> {
                #name::redirect(self)
            }
        }
    })
}

#[cfg(test)]
#[path = "routes_expand.test.rs"]
mod tests;
