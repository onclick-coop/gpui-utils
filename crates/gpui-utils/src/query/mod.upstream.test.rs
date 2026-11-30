//! Decision 7 in PLAN.md: every TanStack Query v5 test name and exported API name maps to
//! one of ours or to an exception from `src/query/README.md`'s differences.

use crate::test_support;

#[test]
#[ignore = "needs vp run check"]
fn tanstack_names_are_covered() {
    let _names = test_support::upstream("query");
    todo!("map TanStack's names to ours once `{}` writes them", test_support::UPSTREAM_COMMAND);
}
