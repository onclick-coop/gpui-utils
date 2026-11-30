//! Decision 5 in PLAN.md: each of class-variance-authority 0.7.1's own test cases, its
//! config, props, and class string, resolved by ours. Pass is equal class strings.

use crate::test_support;

#[test]
#[ignore = "needs vp run check"]
fn cva_cases_match() {
    let _cases = test_support::upstream("cva");
    todo!("resolve each upstream case once `{}` writes it", test_support::UPSTREAM_COMMAND);
}
