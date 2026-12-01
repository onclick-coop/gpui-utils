//! Routing inspired by Vue Router, by name instead of URL: routes with titles, redirects,
//! children and params, defined with `routes!`; `push`, `replace`, `back`, `forward` and `go`
//! over one shared history; and `useRoute()`'s current route with its `matched` chain.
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
//!
//! router::init(Page::Playground, cx);
//! router::push(Page::PlaygroundSwitch, cx);              // router.push({ name: 'playground_switch' })
//! router::push(Page::User { id: "7".into() }, cx);       // with params
//! let route = router::current::<Page>(cx);               // useRoute()
//! if route.is_active(Page::PlaygroundSwitch) { /* within the Switch section */ }
//! ```
//!
//! Routes are values of the app's enum, so a misspelled route or param is a compile error,
//! and `routes!` checks the tree as it compiles: no name twice, no redirect to a route that
//! doesn't exist or needs params, and no redirect loop.
//!
//! The router is a GPUI [`Global`] holding one [`Router`] entity, for the app's one route type,
//! so every view shares one history, as an app shares one Vue Router. Navigating notifies the entity, so a
//! view that observes it renders the new route, as a component using `useRoute()` does.
//!
//! Left out, since a GPUI app has no address bar: paths, the query string, the hash, and
//! URL parsing. Also not yet here: navigation guards and lazy components.

use gpui::{App, AppContext, Context, Entity, Global, KeyBinding, actions};
use std::rc::Rc;

pub use gpui_utils_macros::routes;

/// An app's routes, as `routes!` generates them: each value is a route, with its params.
pub trait Routes: Clone + PartialEq + std::fmt::Debug + 'static {
    /// The route's name, as written in `routes!`.
    fn name(&self) -> &'static str;
    /// The route's own title (`meta.title`), if it has one.
    fn title(&self) -> Option<&'static str>;
    /// The route this one is a child of.
    fn parent(&self) -> Option<Self>;
    /// The route this one redirects to.
    fn redirect(&self) -> Option<Self>;
}

/// The current route, as `useRoute()` gives it: the route with its params, the routes it
/// matched from the outermost to it, and the nearest title.
#[derive(Clone, Debug, PartialEq)]
pub struct CurrentRoute<R> {
    pub route: R,
    /// The route and its parents, outermost first: `route.matched`.
    pub matched: Vec<R>,
    /// The nearest title along `matched`, from the route outward.
    pub title: Option<&'static str>,
}

impl<R: Routes> CurrentRoute<R> {
    /// Whether `route` is this route or one of its parents, whatever its params, as
    /// RouterLink's active state.
    pub fn is_active(&self, route: R) -> bool {
        self.matched.iter().any(|m| m.name() == route.name())
    }

    /// Whether `route` is this route itself, whatever its params, as RouterLink's
    /// exact-active state.
    pub fn is_exact_active(&self, route: R) -> bool {
        self.route.name() == route.name()
    }
}

/// The history through an app's routes.
pub struct Router<R> {
    entries: Vec<R>,
    index: usize,
}

impl<R: Routes> Router<R> {
    /// A router starting at `initial`.
    pub fn new(initial: R) -> Self {
        Self { entries: vec![resolve(initial)], index: 0 }
    }

    /// The current route.
    pub fn current(&self) -> CurrentRoute<R> {
        let route = self.entries[self.index].clone();
        let mut matched = vec![route.clone()];
        while let Some(parent) = matched.last().and_then(Routes::parent) {
            matched.push(parent);
        }
        let title = matched.iter().find_map(Routes::title);
        matched.reverse();
        CurrentRoute { route, matched, title }
    }

    /// Goes to `to`, dropping any forward entries, as `router.push`. Going where the app
    /// already is changes nothing, as Vue Router skips a duplicate navigation.
    pub fn push(&mut self, to: R, cx: &mut Context<Self>) {
        let to = resolve(to);
        if to == self.entries[self.index] {
            return;
        }
        self.entries.truncate(self.index + 1);
        self.entries.push(to);
        self.index += 1;
        cx.notify();
    }

    /// Replaces the current entry with `to`, as `router.replace`.
    pub fn replace(&mut self, to: R, cx: &mut Context<Self>) {
        let to = resolve(to);
        if to == self.entries[self.index] {
            return;
        }
        self.entries[self.index] = to;
        cx.notify();
    }

    /// Moves `delta` entries through the history, as `router.go`; past either end, nothing.
    pub fn go(&mut self, delta: isize, cx: &mut Context<Self>) {
        let target = self.index as isize + delta;
        if delta == 0 || target < 0 || target as usize >= self.entries.len() {
            return;
        }
        self.index = target as usize;
        cx.notify();
    }

    /// Whether there's an entry to go back to.
    pub fn can_go_back(&self) -> bool {
        self.index > 0
    }
}

/// Follows redirects to the route `to` lands on. `routes!` rejects loops, so this ends.
fn resolve<R: Routes>(mut to: R) -> R {
    while let Some(next) = to.redirect() {
        to = next;
    }
    to
}

struct GlobalRouter<R: Routes>(Entity<Router<R>>);

impl<R: Routes> Global for GlobalRouter<R> {}

/// Moves the history by a number of entries, whatever the app's route type.
type Go = Rc<dyn Fn(isize, &mut App)>;

/// `back` and `forward` take no route type, so `init` leaves a way to move the history.
struct GlobalHistory(Go);

impl Global for GlobalHistory {}

/// Creates the app's router, starting at `initial`, once at startup: `createRouter` and
/// `app.use(router)`. An app has one router and one route type, since `back`, `forward` and
/// the history keys move a single history; a second call panics.
pub fn init<R: Routes>(initial: R, cx: &mut App) {
    assert!(!cx.has_global::<GlobalHistory>(), "router::init runs once per app, with one route type");
    let entity = cx.new(|_| Router::new(initial));
    cx.set_global(GlobalRouter(entity));
    cx.set_global(GlobalHistory(Rc::new(|delta, cx| router::<R>(cx).update(cx, |router, cx| router.go(delta, cx)))));
}

/// The app's router entity, for observing: `useRouter()`. Panics if [`init`] hasn't run for `R`.
pub fn router<R: Routes>(cx: &App) -> Entity<Router<R>> {
    cx.global::<GlobalRouter<R>>().0.clone()
}

/// The current route: `useRoute()`.
pub fn current<R: Routes>(cx: &App) -> CurrentRoute<R> {
    router::<R>(cx).read(cx).current()
}

/// `router.push(to)`.
pub fn push<R: Routes>(to: R, cx: &mut App) {
    router::<R>(cx).update(cx, |router, cx| router.push(to, cx));
}

/// `router.replace(to)`.
pub fn replace<R: Routes>(to: R, cx: &mut App) {
    router::<R>(cx).update(cx, |router, cx| router.replace(to, cx));
}

/// `router.go(delta)`.
pub fn go(delta: isize, cx: &mut App) {
    let history = cx.global::<GlobalHistory>().0.clone();
    history(delta, cx);
}

/// `router.back()`.
pub fn back(cx: &mut App) {
    go(-1, cx);
}

/// `router.forward()`.
pub fn forward(cx: &mut App) {
    go(1, cx);
}

actions!(router, [Back, Forward]);

/// Binds the history keys: Alt-Left and Alt-Right, or Cmd-[ and Cmd-] on Apple platforms,
/// which go back and forward from anywhere in the app.
pub fn bind_keys(cx: &mut App) {
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    cx.bind_keys([KeyBinding::new("cmd-[", Back, None), KeyBinding::new("cmd-]", Forward, None)]);
    #[cfg(not(any(target_os = "macos", target_os = "ios")))]
    cx.bind_keys([KeyBinding::new("alt-left", Back, None), KeyBinding::new("alt-right", Forward, None)]);
    cx.on_action(|_: &Back, cx| back(cx));
    cx.on_action(|_: &Forward, cx| forward(cx));
}

#[cfg(test)]
#[path = "router.test.rs"]
mod tests;
