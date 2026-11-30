//! Decision 6 in PLAN.md: the upstream JSX cases about types or Vue directives, matched by
//! name to our trybuild cases, and each upstream case's tree compared with our parser's.

use crate::test_support;

#[test]
#[ignore = "needs vp run check"]
fn tsx_cases_match() {
    let _cases = test_support::upstream("tsx");
    todo!("match upstream cases to ours once `{}` writes them", test_support::UPSTREAM_COMMAND);
}
