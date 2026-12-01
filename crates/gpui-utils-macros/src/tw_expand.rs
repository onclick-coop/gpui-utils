//! A `tw!` call's expansion: the element with its base calls, then its hover,
//! focus-visible, and breakpoint calls.

use quote::quote;
use syn::Expr;

pub(crate) fn expand(element: Expr, styles: tw_core::tw::Styles) -> proc_macro2::TokenStream {
    let base = &styles.base;
    let hover = (!styles.hover.is_empty()).then(|| {
        let calls = &styles.hover;
        quote!(let __el = __el.hover(|__s| __s #(#calls)*);)
    });
    let focus = (!styles.focus.is_empty()).then(|| {
        let calls = &styles.focus;
        quote!(let __el = __el.focus(|__s| __s #(#calls)*);)
    });
    let groups = styles.groups.iter().map(|name| quote!(let __el = __el.group(#name);));
    let group_hover = styles.group_hover.iter().map(|(name, calls)| quote!(let __el = __el.group_hover(#name, |__s| __s #(#calls)*);));
    let focus_visible = (!styles.focus_visible.is_empty()).then(|| {
        let calls = &styles.focus_visible;
        quote!(let __el = __el.focus_visible(|__s| __s #(#calls)*);)
    });
    let responsive = styles.responsive.iter().map(|(bound, width, calls)| {
        let check = match bound {
            tw_core::tw::Bound::Min => quote!(::gpui_utils::tw::viewport_width() >= #width),
            tw_core::tw::Bound::Max => quote!(::gpui_utils::tw::viewport_width() < #width),
        };
        quote!(let __el = if #check { __el #(#calls)* } else { __el };)
    });
    let theme = tw_core::tw::tokens::path().display().to_string();
    quote! {{
        // Rebuilds the caller when its theme changes.
        const _: &[u8] = include_bytes!(#theme);
        #[allow(unused_imports)]
        use ::gpui_utils::gpui::{InteractiveElement as _, Styled as _};
        #[allow(unused_imports)]
        use ::gpui_utils::tw::{TwExt as _, TwFields as _};
        let __el = #element #(#base)*;
        #(#groups)*
        #hover
        #focus
        #focus_visible
        #(#group_hover)*
        #(#responsive)*
        __el
    }}
}
