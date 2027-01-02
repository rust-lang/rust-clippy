#![warn(clippy::doc_lazy_continuation)]
#![expect(clippy::doc_overindented_list_items)]

/// 1. nest here
/// lazy continuation
//~^ doc_lazy_continuation
fn one() {}

/**
 * 1. nest here
 * lazy continuation
 */
//~^^ doc_lazy_continuation
fn one_block() {}

/// 1. first line
/// lazy list continuations don't make warnings with this lint
//~^ doc_lazy_continuation
/// because they don't have the
//~^ doc_lazy_continuation
fn two() {}

/**
  1. first line
  lazy list continuations don't make warnings with this lint
  because they don't have the
*/
//~^^^ doc_lazy_continuation
//~^^^ doc_lazy_continuation
fn two_block() {}

///   - nest here
/// lazy continuation
//~^ doc_lazy_continuation
fn three() {}

/**
      - nest here
    lazy continuation
*/
//~^^ doc_lazy_continuation
fn three_block() {}

///   - first line
/// lazy list continuations don't make warnings with this lint
//~^ doc_lazy_continuation
/// because they don't have the
//~^ doc_lazy_continuation
fn four() {}

/**
      - first line
    lazy list continuations don't make warnings with this lint
    because they don't have the
*/
//~^^^ doc_lazy_continuation
//~^^^ doc_lazy_continuation
fn four_block() {}

///   - nest here
/// lazy continuation
//~^ doc_lazy_continuation
fn five() {}

/**
      - nest here
    lazy continuation
*/
//~^^ doc_lazy_continuation
fn five_block() {}

///   - - first line
/// this will warn on the lazy continuation
//~^ doc_lazy_continuation
///     and so should this
//~^ doc_lazy_continuation
fn six() {}

/**
  - - first line
this will warn on the lazy continuation
    and so should this
*/
//~^^^ doc_lazy_continuation
//~^^^ doc_lazy_continuation
fn six_block() {}

///   - - first line
///
///     this is not a lazy continuation
fn seven() {}

/**
  - - first line

    this is not a lazy continuation
*/
fn seven_block() {}

#[rustfmt::skip]
// https://github.com/rust-lang/rust-clippy/pull/12770#issuecomment-2118601768
/// Returns a list of ProtocolDescriptors from a Serde JSON input.
///
/// Defined Protocol Identifiers for the Protocol Descriptor
/// We intentionally omit deprecated profile identifiers.
/// From Bluetooth Assigned Numbers:
/// https://www.bluetooth.com/specifications/assigned-numbers/service-discovery
///
/// # Arguments
/// * `protocol_descriptors`: A Json Representation of the ProtocolDescriptors
///     to set up. Example:
///  'protocol_descriptors': [
//~^ doc_lazy_continuation
///      {
///          'protocol': 25,  # u64 Representation of ProtocolIdentifier::AVDTP
///          'params': [
///              {
///                 'data': 0x0103  # to indicate 1.3
///              },
///              {
///                  'data': 0x0105  # to indicate 1.5
///              }
///          ]
///      },
///      {
///          'protocol': 1,  # u64 Representation of ProtocolIdentifier::SDP
///          'params': [{
///              'data': 0x0019
///          }]
///      }
///  ]
//~^ doc_lazy_continuation
fn eight() {}

#[rustfmt::skip]
// https://github.com/rust-lang/rust-clippy/issues/13705
/// - \[text in square brackets\] with a long following description
///   that goes over multiple lines
pub fn backslash_escaped_square_braces() {}
