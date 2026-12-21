use clippy_utils::diagnostics::span_lint_and_then;
use itertools::Itertools as _;
use rustc_ast::token::{CommentKind, DocFragmentKind};
use rustc_errors::{Applicability, Diag};
use rustc_lint::LateContext;
use rustc_resolve::rustdoc::DocFragment;
use rustc_span::BytePos;
use std::ops::Range;

use super::{DOC_LAZY_CONTINUATION, DOC_OVERINDENTED_LIST_ITEMS, Fragments};

fn map_container_to_text(c: &super::Container) -> &'static str {
    match c {
        super::Container::Blockquote => "> ",
        // numbered list can have up to nine digits, plus the dot, plus four spaces on either side
        super::Container::List { indent, start: _ } => &"                  "[0..*indent],
    }
}

pub(super) fn check(
    cx: &LateContext<'_>,
    doc: &str,
    cooked_range: Range<usize>,
    fragments: &Fragments<'_>,
    containers: &[super::Container],
) {
    // Get blockquotes
    let ccount = doc[cooked_range.clone()].chars().filter(|c| *c == '>').count();
    let blockquote_level = containers
        .iter()
        .filter(|c| matches!(c, super::Container::Blockquote))
        .count();

    if ccount < blockquote_level
        && let Some(mut span) = fragments.span(cx, cooked_range.clone())
    {
        span_lint_and_then(
            cx,
            DOC_LAZY_CONTINUATION,
            span,
            "doc quote line without `>` marker",
            |diag| {
                let mut doc_start_range = &doc[cooked_range.clone()];
                let mut suggested = String::new();
                for c in containers {
                    let text = map_container_to_text(c);
                    if doc_start_range.starts_with(text) {
                        doc_start_range = &doc_start_range[text.len()..];
                        span = span.with_lo(
                            span.lo() + BytePos(u32::try_from(text.len()).expect("text is not 2**32 or bigger")),
                        );
                    } else if matches!(c, super::Container::Blockquote)
                        && let Some(i) = doc_start_range.find('>')
                    {
                        doc_start_range = &doc_start_range[i + 1..];
                        span = span
                            .with_lo(span.lo() + BytePos(u32::try_from(i).expect("text is not 2**32 or bigger") + 1));
                    } else {
                        suggested.push_str(text);
                    }
                }
                diag.span_suggestion_verbose(
                    span,
                    "add markers to start of line",
                    suggested,
                    Applicability::MachineApplicable,
                );
                maybe_note_comment_marker_indent(fragments, cooked_range.clone(), containers, diag);
                diag.help("if this not intended to be a quote at all, escape it with `\\>`");
            },
        );
        return;
    }

    if ccount != 0 && blockquote_level != 0 {
        // If this doc is a blockquote, we don't go further.
        return;
    }

    // List
    let leading_spaces = doc[cooked_range.clone()].chars().filter(|c| *c == ' ').count();
    let list_indentation = containers
        .iter()
        .map(|c| {
            if let super::Container::List { indent, start: _ } = c {
                *indent
            } else {
                0
            }
        })
        .sum();

    if leading_spaces != list_indentation
        && let Some(span) = fragments.span(cx, cooked_range.clone())
    {
        if leading_spaces < list_indentation {
            span_lint_and_then(
                cx,
                DOC_LAZY_CONTINUATION,
                span,
                "doc list item without indentation",
                |diag| {
                    // simpler suggestion style for indentation
                    let indent = list_indentation - leading_spaces;
                    diag.span_suggestion_verbose(
                        span.shrink_to_hi(),
                        "indent this line",
                        std::iter::repeat_n(" ", indent).join(""),
                        Applicability::MaybeIncorrect,
                    );
                    maybe_note_comment_marker_indent(fragments, cooked_range.clone(), containers, diag);
                    diag.help("if this is supposed to be its own paragraph, add a blank line");
                },
            );

            return;
        }

        let sugg = std::iter::repeat_n(" ", list_indentation).join("");
        span_lint_and_then(
            cx,
            DOC_OVERINDENTED_LIST_ITEMS,
            span,
            "doc list item overindented",
            |diag| {
                diag.span_suggestion_verbose(
                    span,
                    format!("try using `{sugg}` ({list_indentation} spaces)"),
                    sugg,
                    Applicability::MaybeIncorrect,
                );
                maybe_note_comment_marker_indent(fragments, cooked_range.clone(), containers, diag);
            },
        );
    }
}

fn maybe_note_comment_marker_indent(
    fragments: &Fragments<'_>,
    cooked_range: Range<usize>,
    containers: &[super::Container],
    diag: &mut Diag<'_>,
) {
    let Some(&super::Container::List {
        indent: _,
        start: list_start,
    }) = containers.first()
    else {
        return;
    };
    let Range {
        start: line_start,
        end: _,
    } = cooked_range;
    let Some(line_fragment) = find_fragment(fragments, line_start) else {
        return;
    };
    if line_fragment.indent > 0
        && let DocFragmentKind::Sugared(comment_kind) = line_fragment.kind
    {
        note_comment_marker_indent_inner(line_fragment, comment_kind, diag);
    } else if let DocFragmentKind::Raw(..) = line_fragment.kind
        && let Some(list_fragment) = find_fragment(fragments, list_start)
        && let DocFragmentKind::Sugared(comment_kind) = list_fragment.kind
        && list_fragment.indent > 0
    {
        note_comment_marker_indent_inner(list_fragment, comment_kind, diag);
    }
}

fn note_comment_marker_indent_inner(fragment: &DocFragment, comment_kind: CommentKind, diag: &mut Diag<'_>) {
    let note = if fragment.indent == 1 {
        "the first space is part of the comment marker, not the list indent".to_owned()
    } else {
        format!(
            "the first {} spaces are part of the comment marker, not the list indent",
            fragment.indent,
        )
    };
    match comment_kind {
        CommentKind::Line => {
            let indent = u32::try_from(fragment.indent).expect("you don't have 2**32 spaces indent");
            diag.span_note(
                // point at line marker (three chars) plus its indent
                fragment.span.with_hi(fragment.span.lo() + BytePos(3 + indent)),
                note,
            );
        },
        CommentKind::Block => {
            diag.note(note);
        },
    }
}

fn find_fragment<'a>(fragments: &Fragments<'a>, start: usize) -> Option<&'a DocFragment> {
    let mut starting_position = 0;
    fragments.fragments.iter().find(|fragment| {
        let ending_position = starting_position + fragment.doc.as_str().len();
        let matched = start >= starting_position && start < ending_position;
        starting_position = ending_position;
        matched
    })
}
