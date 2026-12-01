//! A parsed class string as `TwParts`, for `cva!`'s tailwind mode and `tw_class!`.

#[allow(unused_imports)]
use super::*;

/// Expands a parsed class string to a `::gpui_utils::tw::TwParts` value: one plain function per
/// state, so several class strings can be merged before they reach an element.
pub fn parts_tokens(styles: &Styles) -> TokenStream {
    // A group is an element method, not a style, so a merged style function can't carry it.
    if !styles.groups.is_empty() || !styles.group_hover.is_empty() {
        return quote!(compile_error!(
            "`group` and `group-hover:` need an element, so they work in `tw!` and `tsx!` but not in `cva!` or `tw_class!`"
        ));
    }
    let base = &styles.base;
    let style_fn = |calls: &[TokenStream]| {
        quote!(|__s: ::gpui_utils::gpui::StyleRefinement| -> ::gpui_utils::gpui::StyleRefinement {
            #[allow(unused_imports)]
            use ::gpui_utils::gpui::Styled as _;
            #[allow(unused_imports)]
            use ::gpui_utils::tw::{TwExt as _, TwFields as _};
            __s #(#calls)*
        })
    };
    let base_fn = style_fn(base);
    let optional = |calls: &[TokenStream]| {
        if calls.is_empty() {
            quote!(None)
        } else {
            let f = style_fn(calls);
            quote!(Some(#f))
        }
    };
    let hover = optional(&styles.hover);
    let focus = optional(&styles.focus);
    let focus_visible = optional(&styles.focus_visible);
    let responsive = styles.responsive.iter().map(|(bound, width, calls)| {
        let check = match bound {
            Bound::Min => quote!(::gpui_utils::tw::viewport_width() >= #width),
            Bound::Max => quote!(::gpui_utils::tw::viewport_width() < #width),
        };
        quote!(let __s = if #check { __s #(#calls)* } else { __s };)
    });
    quote!(::gpui_utils::tw::TwParts {
        base: #base_fn,
        hover: #hover,
        focus: #focus,
        focus_visible: #focus_visible,
        responsive: |__s: ::gpui_utils::gpui::StyleRefinement| -> ::gpui_utils::gpui::StyleRefinement {
            #[allow(unused_imports)]
            use ::gpui_utils::gpui::Styled as _;
            #[allow(unused_imports)]
            use ::gpui_utils::tw::{TwExt as _, TwFields as _};
            #(#responsive)*
            __s
        },
    })
}
