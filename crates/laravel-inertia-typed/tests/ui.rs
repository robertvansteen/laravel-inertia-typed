//! The macros and the typed builder turn mistakes into compile errors with a fix in the message.

#[test]
fn ui() {
    let cases = trybuild::TestCases::new();
    cases.compile_fail("tests/ui/*.rs");
}
