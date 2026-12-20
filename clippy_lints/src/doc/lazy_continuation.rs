use clippy_utils::diagnostics::{span_lint_and_sugg, span_lint_and_then};
use itertools::Itertools as _;
use rustc_errors::Applicability;
use rustc_lint::LateContext;
use rustc_span::BytePos;
use std::ops::Range;

use super::{DOC_LAZY_CONTINUATION, DOC_OVERINDENTED_LIST_ITEMS, Fragments};

fn map_container_to_text(c: &super::Container) -> &'static str {
    match c {
        super::Container::Blockquote => "> ",
        // numbered list can have up to nine digits, plus the dot, plus four spaces on either side
        super::Container::List { indent, .. } => &"                  "[0..*indent],
    }
}

fn check_blockquote(
    cx: &LateContext<'_>,
    doc: &str,
    cooked_range: Range<usize>,
    fragments: &Fragments<'_>,
    containers: &[super::Container],
) -> bool {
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
                let mut doc_start_range = &doc[cooked_range];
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
                diag.help("if this not intended to be a quote at all, escape it with `\\>`");
            },
        );
        return true;
    }

    ccount != 0 && blockquote_level != 0
}

fn check_list(
    cx: &LateContext<'_>,
    doc: &str,
    cooked_range: Range<usize>,
    fragments: &Fragments<'_>,
    containers: &[super::Container],
) {
    let leading_spaces = doc[cooked_range.clone()].chars().filter(|c| *c == ' ').count();
    let cooked_list_indentation: usize = containers
        .iter()
        .map(|c| {
            if let super::Container::List { indent, .. } = c {
                *indent
            } else {
                0
            }
        })
        .sum();
    let item_fragment_indent = containers
        .iter()
        .rev()
        .find_map(|c| {
            if let super::Container::List { fragment_indent, .. } = c {
                Some(*fragment_indent)
            } else {
                None
            }
        })
        .unwrap_or(0);
    let cont_fragment_indent = fragments.indent_at(cooked_range.end);
    let list_indentation = (cooked_list_indentation + item_fragment_indent).saturating_sub(cont_fragment_indent);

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
                    diag.help("if this is supposed to be its own paragraph, add a blank line");
                },
            );

            return;
        }

        let sugg = std::iter::repeat_n(" ", list_indentation).join("");
        span_lint_and_sugg(
            cx,
            DOC_OVERINDENTED_LIST_ITEMS,
            span,
            "doc list item overindented",
            format!("try using `{sugg}` ({list_indentation} spaces)"),
            sugg,
            Applicability::MaybeIncorrect,
        );
    }
}

pub(super) fn check(
    cx: &LateContext<'_>,
    doc: &str,
    cooked_range: Range<usize>,
    fragments: &Fragments<'_>,
    containers: &[super::Container],
) {
    if !check_blockquote(cx, doc, cooked_range.clone(), fragments, containers) {
        check_list(cx, doc, cooked_range, fragments, containers);
    }
}
