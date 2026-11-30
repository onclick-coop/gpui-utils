//! The markers `#[derive(Props)]` builders record which required props are set with.

/// A required prop not yet given.
pub struct Unset;

/// A required prop given.
pub struct Set;

use gpui::{AnyElement, IntoElement, SharedString};

/// Turns the children written in `tsx!` into a component's `children` prop, by the prop's
/// type: `tsx!` passes them as a tuple, and the type decides what it accepts, as TypeScript's
/// `children` types do. Children with a `{..spread}` or a fragment arrive as a `Vec`, which
/// only `Vec<AnyElement>` takes.
#[diagnostic::on_unimplemented(
    message = "these children don't fit the component's `children` prop, of type `{Self}`",
    label = "children given here"
)]
pub trait FromChildren<Children> {
    fn from_children(children: Children) -> Self;
}

impl FromChildren<Vec<AnyElement>> for Vec<AnyElement> {
    fn from_children(children: Vec<AnyElement>) -> Self {
        children
    }
}

/// A render prop: one closure child, as `{user => <h1>{user.name}</h1>}`.
impl<T: ?Sized + 'static, F: Fn(&T) -> AnyElement + 'static> FromChildren<(F,)> for Box<dyn Fn(&T) -> AnyElement> {
    fn from_children((f,): (F,)) -> Self {
        Box::new(f)
    }
}

/// One text child.
impl<S: Into<SharedString>> FromChildren<(S,)> for SharedString {
    fn from_children((text,): (S,)) -> Self {
        text.into()
    }
}

/// No children for an optional child.
impl FromChildren<()> for Option<AnyElement> {
    fn from_children((): ()) -> Self {
        None
    }
}

impl<A: IntoElement> FromChildren<(A,)> for Option<AnyElement> {
    fn from_children((a,): (A,)) -> Self {
        Some(a.into_any_element())
    }
}

/// Exactly one child.
impl<A: IntoElement> FromChildren<(A,)> for AnyElement {
    fn from_children((a,): (A,)) -> Self {
        a.into_any_element()
    }
}

/// Any number of children into a `Vec`, and exactly N into an array.
macro_rules! tuple_children {
    ($n:literal; $($name:ident),*) => {
        impl<$($name: IntoElement),*> FromChildren<($($name,)*)> for Vec<AnyElement> {
            #[allow(non_snake_case)]
            fn from_children(($($name,)*): ($($name,)*)) -> Self {
                vec![$($name.into_any_element()),*]
            }
        }

        impl<$($name: IntoElement),*> FromChildren<($($name,)*)> for [AnyElement; $n] {
            #[allow(non_snake_case)]
            fn from_children(($($name,)*): ($($name,)*)) -> Self {
                [$($name.into_any_element()),*]
            }
        }
    };
}

impl FromChildren<()> for Vec<AnyElement> {
    fn from_children((): ()) -> Self {
        Vec::new()
    }
}

tuple_children!(1; A);
tuple_children!(2; A, B);
tuple_children!(3; A, B, C);
tuple_children!(4; A, B, C, D);
tuple_children!(5; A, B, C, D, E);
tuple_children!(6; A, B, C, D, E, F);
tuple_children!(7; A, B, C, D, E, F, G);
tuple_children!(8; A, B, C, D, E, F, G, H);
tuple_children!(9; A, B, C, D, E, F, G, H, I);
tuple_children!(10; A, B, C, D, E, F, G, H, I, J);
tuple_children!(11; A, B, C, D, E, F, G, H, I, J, K);
tuple_children!(12; A, B, C, D, E, F, G, H, I, J, K, L);
tuple_children!(13; A, B, C, D, E, F, G, H, I, J, K, L, M);
tuple_children!(14; A, B, C, D, E, F, G, H, I, J, K, L, M, N);
tuple_children!(15; A, B, C, D, E, F, G, H, I, J, K, L, M, N, O);
tuple_children!(16; A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P);
