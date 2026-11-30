//! Vue Router's interface for GPUI, routing by name: route records with names, titles,
//! redirects, and children; `push`, `replace`, `back`, `forward`, and `go` over one shared
//! history; and `useRoute()`'s resolved route with its `matched` chain.
//!
//! ```ignore
//! router::init(vec![
//!     RouteRecord::new("playground").title("Showcase"),
//!     RouteRecord::new("playground-switch").title("Switch").redirect("switch-variants")
//!         .children(vec![RouteRecord::new("switch-variants")]),
//! ], "playground", cx);
//! router::push("playground-switch", cx)?;                    // router.push({ name: 'playground-switch' })
//! router::push(RouteLocation::new("user").param("id", "7"), cx)?; // with params
//! let route = router::current(cx);                            // useRoute()
//! if route.is_active("playground-switch") { /* within the Switch section */ }
//! ```
//!
//! The router is a GPUI [`Global`] holding one [`Router`] entity, so every view shares one
//! history, as an app shares one Vue Router. Navigating notifies the entity, so a view that
//! observes it renders the new route, as a component using `useRoute()` does.
//!
//! Left out, since a GPUI app has no address bar: paths, the query string, the hash, and
//! URL parsing. Also not yet here: navigation guards and lazy components.

use gpui::{App, AppContext, Context, Entity, Global, KeyBinding, SharedString, actions};
use std::collections::BTreeMap;

/// A route: its name, its title (`meta.title`), where it redirects, and its children.
#[derive(Clone, Debug)]
pub struct RouteRecord {
    pub name: SharedString,
    pub title: Option<SharedString>,
    pub redirect: Option<SharedString>,
    pub children: Vec<RouteRecord>,
}

impl RouteRecord {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self { name: name.into(), title: None, redirect: None, children: Vec::new() }
    }

    /// The route's `meta.title`.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// The route to go to instead, as `redirect: { name }`.
    pub fn redirect(mut self, name: impl Into<SharedString>) -> Self {
        self.redirect = Some(name.into());
        self
    }

    pub fn children(mut self, children: Vec<RouteRecord>) -> Self {
        self.children = children;
        self
    }
}

/// Where to go: a route's name and its params, as `{ name, params }`.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct RouteLocation {
    pub name: SharedString,
    pub params: BTreeMap<SharedString, SharedString>,
}

impl RouteLocation {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self { name: name.into(), params: BTreeMap::new() }
    }

    pub fn param(mut self, key: impl Into<SharedString>, value: impl Into<SharedString>) -> Self {
        self.params.insert(key.into(), value.into());
        self
    }
}

impl From<&str> for RouteLocation {
    fn from(name: &str) -> Self {
        Self::new(name.to_owned())
    }
}

impl From<SharedString> for RouteLocation {
    fn from(name: SharedString) -> Self {
        Self::new(name)
    }
}

/// The current route, as `useRoute()` gives it: its name and params, the names it matched
/// from the outermost record to it, and the nearest title.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    pub name: SharedString,
    pub params: BTreeMap<SharedString, SharedString>,
    /// The route and its parents, outermost first: `route.matched`.
    pub matched: Vec<SharedString>,
    /// The nearest `meta.title` along `matched`, from the route outward.
    pub title: Option<SharedString>,
}

impl Route {
    /// Whether `name` is this route or one of its parents, as RouterLink's active state.
    pub fn is_active(&self, name: &str) -> bool {
        self.matched.iter().any(|m| m.as_ref() == name)
    }

    /// Whether `name` is this route itself, as RouterLink's exact-active state.
    pub fn is_exact_active(&self, name: &str) -> bool {
        self.name.as_ref() == name
    }
}

/// Navigation to a name no record has: Vue Router's "no match" error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoMatch(pub SharedString);

impl std::fmt::Display for NoMatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "no route named `{}`", self.0)
    }
}

impl std::error::Error for NoMatch {}

struct Record {
    parent: Option<SharedString>,
    title: Option<SharedString>,
    redirect: Option<SharedString>,
}

/// The routes and the history through them.
pub struct Router {
    records: BTreeMap<SharedString, Record>,
    entries: Vec<RouteLocation>,
    index: usize,
}

impl Router {
    /// A router over `routes`, starting at `initial`.
    pub fn new(routes: Vec<RouteRecord>, initial: impl Into<RouteLocation>) -> Result<Self, NoMatch> {
        let mut records = BTreeMap::new();
        fn add(records: &mut BTreeMap<SharedString, Record>, route: RouteRecord, parent: Option<SharedString>) {
            let name = route.name.clone();
            records.insert(name.clone(), Record { parent, title: route.title, redirect: route.redirect });
            for child in route.children {
                add(records, child, Some(name.clone()));
            }
        }
        for route in routes {
            add(&mut records, route, None);
        }
        let mut router = Self { records, entries: Vec::new(), index: 0 };
        let start = router.resolve(initial.into())?;
        router.entries.push(start);
        Ok(router)
    }

    /// Follows redirects to the route a location lands on.
    fn resolve(&self, mut to: RouteLocation) -> Result<RouteLocation, NoMatch> {
        // A redirect chain longer than the routes would loop.
        for _ in 0..=self.records.len() {
            let record = self.records.get(&to.name).ok_or_else(|| NoMatch(to.name.clone()))?;
            match &record.redirect {
                Some(next) => to = RouteLocation { name: next.clone(), params: to.params },
                None => return Ok(to),
            }
        }
        Err(NoMatch(to.name))
    }

    /// Whether a route has this name: `router.hasRoute`.
    pub fn has_route(&self, name: &str) -> bool {
        self.records.contains_key(name)
    }

    /// The current route.
    pub fn current(&self) -> Route {
        let location = &self.entries[self.index];
        let mut matched = Vec::new();
        let mut name = Some(location.name.clone());
        while let Some(current) = name {
            name = self.records.get(&current).and_then(|r| r.parent.clone());
            matched.push(current);
        }
        let title = matched.iter().find_map(|n| self.records.get(n).and_then(|r| r.title.clone()));
        matched.reverse();
        Route { name: location.name.clone(), params: location.params.clone(), matched, title }
    }

    /// Goes to `to`, dropping any forward entries, as `router.push`. Going where the app
    /// already is changes nothing, as Vue Router skips a duplicate navigation.
    pub fn push(&mut self, to: impl Into<RouteLocation>, cx: &mut Context<Self>) -> Result<(), NoMatch> {
        let to = self.resolve(to.into())?;
        if to == self.entries[self.index] {
            return Ok(());
        }
        self.entries.truncate(self.index + 1);
        self.entries.push(to);
        self.index += 1;
        cx.notify();
        Ok(())
    }

    /// Replaces the current entry with `to`, as `router.replace`.
    pub fn replace(&mut self, to: impl Into<RouteLocation>, cx: &mut Context<Self>) -> Result<(), NoMatch> {
        let to = self.resolve(to.into())?;
        if to == self.entries[self.index] {
            return Ok(());
        }
        self.entries[self.index] = to;
        cx.notify();
        Ok(())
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

struct GlobalRouter(Entity<Router>);

impl Global for GlobalRouter {}

/// Creates the app's router over `routes`, starting at `initial`, once at startup:
/// `createRouter` and `app.use(router)`.
pub fn init(routes: Vec<RouteRecord>, initial: impl Into<RouteLocation>, cx: &mut App) -> Result<(), NoMatch> {
    let router = Router::new(routes, initial)?;
    let router = cx.new(|_| router);
    cx.set_global(GlobalRouter(router));
    Ok(())
}

/// The app's router entity, for observing: `useRouter()`. Panics if [`init`] hasn't run.
pub fn router(cx: &App) -> Entity<Router> {
    cx.global::<GlobalRouter>().0.clone()
}

/// The current route: `useRoute()`.
pub fn current(cx: &App) -> Route {
    router(cx).read(cx).current()
}

/// `router.push(to)`.
pub fn push(to: impl Into<RouteLocation>, cx: &mut App) -> Result<(), NoMatch> {
    let to = to.into();
    router(cx).update(cx, |router, cx| router.push(to, cx))
}

/// `router.replace(to)`.
pub fn replace(to: impl Into<RouteLocation>, cx: &mut App) -> Result<(), NoMatch> {
    let to = to.into();
    router(cx).update(cx, |router, cx| router.replace(to, cx))
}

/// `router.back()`.
pub fn back(cx: &mut App) {
    router(cx).update(cx, |router, cx| router.go(-1, cx));
}

/// `router.forward()`.
pub fn forward(cx: &mut App) {
    router(cx).update(cx, |router, cx| router.go(1, cx));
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
