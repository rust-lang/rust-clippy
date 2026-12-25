#![warn(clippy::doc_overindented_list_items)]

#[rustfmt::skip]
/// - first list item
///        overindented line
//~^ ERROR: doc list item overindented
///      this is overindented line too
//~^ ERROR: doc list item overindented
/// - second list item
fn foo() {}

#[rustfmt::skip]
///   - first list item
///        overindented line
//~^ ERROR: doc list item overindented
///      this is overindented line too
//~^ ERROR: doc list item overindented
///   - second list item
fn bar() {}

#[rustfmt::skip]
/// * first list item
///        overindented line
//~^ ERROR: doc list item overindented
///      this is overindented line too
//~^ ERROR: doc list item overindented
/// * second list item
fn baz() {}

#[rustfmt::skip]
/**
  * - first list item
  *        overindented line
  *      this is overindented line too
  * - second list item
  */
//~^^^^ ERROR: doc list item overindented
//~^^^^ ERROR: doc list item overindented
fn foo_block() {}

#[rustfmt::skip]
/**
  - first list item
       overindented line
     this is overindented line too
  - second list item
*/
//~^^^^ ERROR: doc list item overindented
//~^^^^ ERROR: doc list item overindented
fn bar_block() {}

#[rustfmt::skip]
/**
* first list item
       overindented line
     this is overindented line too
* second list item
*/
//~^^^^ ERROR: doc list item overindented
//~^^^^ ERROR: doc list item overindented
fn baz_block() {}

/// - some text
#[doc = "   goodbye"]
//~^ ERROR: doc list item overindented
fn confusing_mix() {}
