#![warn(clippy::doc_overindented_list_items)]

#[rustfmt::skip]
/// - first list item
///        overindented line
//~^ doc_overindented_list_items
///      this is overindented line too
//~^ doc_overindented_list_items
/// - second list item
fn foo() {}

#[rustfmt::skip]
///   - first list item
///        overindented line
//~^ doc_overindented_list_items
///      this is overindented line too
//~^ doc_overindented_list_items
///   - second list item
fn bar() {}

#[rustfmt::skip]
/// * first list item
///        overindented line
//~^ doc_overindented_list_items
///      this is overindented line too
//~^ doc_overindented_list_items
/// * second list item
fn baz() {}

#[rustfmt::skip]
/**
  * - first list item
  *        overindented line
  *      this is overindented line too
  * - second list item
  */
//~^^^^ doc_overindented_list_items
//~^^^^ doc_overindented_list_items
fn foo_block() {}

#[rustfmt::skip]
/**
  - first list item
       overindented line
     this is overindented line too
  - second list item
*/
//~^^^^ doc_overindented_list_items
//~^^^^ doc_overindented_list_items
fn bar_block() {}

#[rustfmt::skip]
/**
* first list item
       overindented line
     this is overindented line too
* second list item
*/
//~^^^^ doc_overindented_list_items
//~^^^^ doc_overindented_list_items
fn baz_block() {}

/// - some text
#[doc = "   goodbye"]
//~^ doc_overindented_list_items
fn confusing_mix() {}
