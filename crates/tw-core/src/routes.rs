//! `routes!`: a Vue Router-shaped config, parsed and checked at compile time.
//!
//! ```ignore
//! routes! {
//!     pub enum Page {
//!         playground: { title: "Showcase" },
//!         playground_switch: { title: "Switch", redirect: switch_variants, children: {
//!             switch_variants: {},
//!         }},
//!         user: { params: { id } },
//!     }
//! }
//! ```
//!
//! Each route becomes a variant of the named enum, in CamelCase as `cva!` names its variants,
//! with its params as fields. `check` rejects what Vue Router would only find at run time:
//! a name used twice, a redirect to a route that doesn't exist, a redirect loop, and a
//! redirect to a route that needs params. A route with params can't have children, since a
//! child's parent is a route value with no params to fill in.
//!
//! This module parses and checks a config; `gpui-utils-macros` writes the enum from it.

use crate::cva::variant_ident;
use proc_macro2::Span;
use syn::parse::{Parse, ParseStream};
use syn::{Attribute, Ident, LitStr, Token, Visibility, braced};

/// One route, with its place in the tree.
pub struct Route {
    /// The route's name as written, which is also what `name()` returns.
    pub key: Ident,
    pub title: Option<LitStr>,
    pub redirect: Option<Ident>,
    pub params: Vec<Ident>,
    /// The index of the route this one is a child of.
    pub parent: Option<usize>,
}

impl Route {
    /// The route's variant: `playground_switch` becomes `PlaygroundSwitch`.
    pub fn variant(&self) -> Ident {
        let mut ident = variant_ident(&self.key.to_string());
        ident.set_span(self.key.span());
        ident
    }
}

/// A whole `routes!` config: the enum's attributes, visibility and name, and every route,
/// parents before their children.
pub struct RoutesInput {
    pub attrs: Vec<Attribute>,
    pub vis: Visibility,
    pub name: Ident,
    pub routes: Vec<Route>,
}

impl Parse for RoutesInput {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let attrs = input.call(Attribute::parse_outer)?;
        let vis = input.parse()?;
        input.parse::<Token![enum]>()?;
        let name = input.parse()?;
        let body;
        braced!(body in input);
        let mut routes = Vec::new();
        parse_routes(&body, None, &mut routes)?;
        if routes.is_empty() {
            return Err(syn::Error::new(Span::call_site(), "routes!: the enum needs at least one route"));
        }
        Ok(RoutesInput { attrs, vis, name, routes })
    }
}

/// Routes at one level, `name: { ... },`, appending each before its children.
fn parse_routes(input: ParseStream, parent: Option<usize>, routes: &mut Vec<Route>) -> syn::Result<()> {
    while !input.is_empty() {
        // A plain identifier, so a keyword such as `self` or `type` isn't a route name.
        let key: Ident = input.parse()?;
        input.parse::<Token![:]>()?;
        let fields;
        braced!(fields in input);
        let index = routes.len();
        routes.push(Route { key, title: None, redirect: None, params: Vec::new(), parent });
        let mut seen: Vec<String> = Vec::new();
        while !fields.is_empty() {
            let field: Ident = fields.parse()?;
            fields.parse::<Token![:]>()?;
            if seen.contains(&field.to_string()) {
                return Err(syn::Error::new(field.span(), format!("routes!: `{field}` is given twice")));
            }
            seen.push(field.to_string());
            match field.to_string().as_str() {
                "title" => routes[index].title = Some(fields.parse()?),
                "redirect" => routes[index].redirect = Some(fields.parse()?),
                "params" => {
                    let list;
                    braced!(list in fields);
                    routes[index].params = list.parse_terminated(Ident::parse, Token![,])?.into_iter().collect();
                }
                "children" => {
                    let list;
                    braced!(list in fields);
                    parse_routes(&list, Some(index), routes)?;
                }
                other => {
                    return Err(syn::Error::new(
                        field.span(),
                        format!("routes!: unknown field `{other}`; a route takes `title`, `redirect`, `params` and `children`"),
                    ));
                }
            }
            let _ = fields.parse::<Option<Token![,]>>()?;
        }
        let _ = input.parse::<Option<Token![,]>>()?;
    }
    Ok(())
}

/// Checks the tree: every name is used once, every redirect goes to a route that exists and
/// needs no params, no redirect chain loops, and no route with params has children.
pub fn check(input: &RoutesInput) -> syn::Result<()> {
    let routes = &input.routes;
    let find = |key: &Ident| routes.iter().position(|r| r.key == *key);
    for (index, route) in routes.iter().enumerate() {
        if let Some(first) = routes[..index].iter().position(|r| r.key == route.key) {
            let mut error = syn::Error::new(route.key.span(), format!("routes!: `{}` is defined twice", route.key));
            error.combine(syn::Error::new(routes[first].key.span(), "first defined here"));
            return Err(error);
        }
        // Two names can make one variant: `foo_bar` and `foo__bar` are both `FooBar`.
        if let Some(first) = routes[..index].iter().find(|r| r.variant() == route.variant()) {
            return Err(syn::Error::new(
                route.key.span(),
                format!("routes!: `{}` and `{}` both become the variant `{}`", first.key, route.key, route.variant()),
            ));
        }
        let mut seen = std::collections::BTreeSet::new();
        for param in &route.params {
            if !seen.insert(param.to_string()) {
                return Err(syn::Error::new(param.span(), format!("routes!: the param `{param}` is listed twice")));
            }
        }
    }
    for route in routes {
        if !route.params.is_empty() && routes.iter().any(|r| r.parent.is_some_and(|p| std::ptr::eq(&routes[p], route))) {
            return Err(syn::Error::new(
                route.key.span(),
                format!(
                    "routes!: `{}` takes params, so it can't have children; a child's parent is a route with no params to fill in",
                    route.key
                ),
            ));
        }
        let Some(target) = &route.redirect else { continue };
        let Some(index) = find(target) else {
            return Err(syn::Error::new(target.span(), format!("routes!: `{}` redirects to `{target}`, which isn't a route", route.key)));
        };
        if !routes[index].params.is_empty() {
            return Err(syn::Error::new(
                target.span(),
                format!("routes!: `{}` redirects to `{target}`, which needs params a redirect can't supply", route.key),
            ));
        }
    }
    // Follow each redirect chain; meeting a route twice is a loop.
    for (start, route) in routes.iter().enumerate() {
        let mut seen = vec![start];
        let mut current = route;
        while let Some(target) = &current.redirect {
            let next = find(target).expect("checked above");
            if seen.contains(&next) {
                let names: Vec<String> = seen.iter().map(|&i| routes[i].key.to_string()).chain([routes[next].key.to_string()]).collect();
                return Err(syn::Error::new(route.key.span(), format!("routes!: the redirects loop: {}", names.join(" -> "))));
            }
            seen.push(next);
            current = &routes[next];
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "routes.test.rs"]
mod tests;
