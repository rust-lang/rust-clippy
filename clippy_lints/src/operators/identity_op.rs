use clippy_utils::consts::{ConstEvalCtxt, Constant, FullInt};
use clippy_utils::diagnostics::span_lint_and_sugg;
use clippy_utils::source::snippet_with_applicability;
use clippy_utils::{ExprUseNode, clip, get_expr_use_site, peel_hir_expr_refs, unsext};
use rustc_errors::Applicability;
use rustc_hir::def::{DefKind, Res};
use rustc_hir::{BinOpKind, Expr, ExprKind, Node, Path, QPath};
use rustc_lint::LateContext;
use rustc_middle::ty::{self, Ty};
use rustc_span::{Span, kw};

use super::IDENTITY_OP;

pub(crate) fn check<'tcx>(
    cx: &LateContext<'tcx>,
    expr: &'tcx Expr<'_>,
    op: BinOpKind,
    left: &'tcx Expr<'_>,
    right: &'tcx Expr<'_>,
) {
    // The operations in this function are ordered roughly in cheapest to most expensive, this is so we can early return
    // before the expensive checks when possible. This means operations are matched in two different places. Update with
    // care.

    // Double dutty as a flag for if we check for identity values on the right side and early
    // returning.
    let is_commutative = match op {
        BinOpKind::Add | BinOpKind::BitOr | BinOpKind::BitXor | BinOpKind::Mul | BinOpKind::BitAnd => true,
        BinOpKind::Shl | BinOpKind::Shr | BinOpKind::Sub | BinOpKind::Div | BinOpKind::Rem => false,
        _ => return,
    };

    let ctxt = expr.span.ctxt();

    let right_ty = cx.typeck_results().expr_ty(right).peel_refs();
    if matches!(right_ty.kind(), ty::Int(_) | ty::Uint(_) | ty::Bool)
        && let left_ty = cx.typeck_results().expr_ty(left).peel_refs()
        && matches!(left_ty.kind(), ty::Int(_) | ty::Uint(_) | ty::Bool)
        // Exclude case where the left or right side is associated function call returns a type which is
        // `Self` that is not given explicitly, and the expression is not a let binding's init
        // expression and the let binding has a type annotation, or a function's return value.
        && (!is_assoc_fn_without_type_instance(cx, left) && !is_assoc_fn_without_type_instance(cx, right)
            || is_expr_used_with_type_annotation(cx, expr))
    {
        let right_eval = ConstEvalCtxt::new(cx).eval_local(right, ctxt).map(Constant::peel_refs);
        // Closure for lazy evaluation
        let left_eval = || ConstEvalCtxt::new(cx).eval_local(left, ctxt).map(Constant::peel_refs);

        let is_redundant = |op: BinOpKind, neutral_candidate: Option<&Constant>, ty: Ty<'_>| -> bool {
            let Some(candidate) = neutral_candidate else {
                return false;
            };
            match op {
                BinOpKind::Add => matches!(candidate, Constant::Int(0)),
                BinOpKind::Mul | BinOpKind::Div => matches!(candidate, Constant::Int(1)),
                BinOpKind::Shr | BinOpKind::Sub => {
                    matches!(candidate, Constant::Int(0))
                },
                BinOpKind::Shl => {
                    // `1 << 0` is a common pattern in bit manipulation code.
                    //
                    // Because `Shl` is not commutative, we assume here that `neutral_candidate`
                    // comes from the right side.
                    matches!(candidate, Constant::Int(0)) && !matches!(left_eval(), Some(Constant::Int(1)))
                },
                BinOpKind::BitOr | BinOpKind::BitXor => matches!(candidate, Constant::Int(0) | Constant::Bool(false)),
                BinOpKind::BitAnd => match (candidate, ty.kind()) {
                    (Constant::Bool(true), _) => true,
                    (Constant::Int(value), ty::Int(signed)) => *value == unsext(cx.tcx, -1_i128, signed),
                    (Constant::Int(value), ty::Uint(unsigned)) => *value == clip(cx.tcx, !0, unsigned),
                    _ => false,
                },
                BinOpKind::Rem => {
                    let ecx = ConstEvalCtxt::new(cx);
                    match (ecx.eval_full_int(left, ctxt), ecx.eval_full_int(right, ctxt)) {
                        (Some(FullInt::S(lv)), Some(FullInt::S(rv))) => lv.unsigned_abs() < rv.unsigned_abs(),
                        (Some(FullInt::U(lv)), Some(FullInt::U(rv))) => lv < rv,
                        _ => false,
                    }
                },
                _ => false,
            }
        };

        let meaningful_side = if is_redundant(op, right_eval.as_ref(), right_ty) {
            left
        } else if is_commutative && is_redundant(op, left_eval().as_ref(), left_ty) {
            right
        } else {
            return;
        };

        // We need to know whether a ref is coerced to a value
        // if a ref is coerced, then the suggested lint must deref it
        // e.g. `let _: i32 = x+0` with `x: &i32` should be replaced with `let _: i32 = *x`.
        // we do this by checking the _kind_ of the type of the expression
        // if it's a ref, we then check whether it is erased, and that's it.
        let peeled = peel_hir_expr_refs(meaningful_side).0;
        let is_coerced = match cx.typeck_results().expr_ty(peeled).kind() {
            ty::Ref(r, ..) => r.is_erased(),
            _ => false,
        };
        let paren = needs_parenthesis(cx, expr, meaningful_side);
        span_ineffective_operation(cx, expr.span, peeled.span, paren, is_coerced);
    }
}

#[derive(Copy, Clone)]
enum Parens {
    Needed,
    Unneeded,
}

/// Checks if a binary expression needs parenthesis when reduced to just its
/// right or left child.
///
/// e.g. `-(x + y + 0)` cannot be reduced to `-x + y`, as the behavior changes silently.
/// e.g. `1u64 + ((x + y + 0i32) as u64)` cannot be reduced to `1u64 + x + y as u64`, since
/// the cast expression will not apply to the same expression.
/// e.g. `0 + if b { 1 } else { 2 } + if b { 3 } else { 4 }` cannot be reduced
/// to `if b { 1 } else { 2 } + if b { 3 } else { 4 }` where the `if` could be
/// interpreted as a statement. The same behavior happens for `match`, `loop`,
/// and blocks.
/// e.g. `2 * (0 + { a })` can be reduced to `2 * { a }` without the need for parenthesis,
/// but `1 * ({ a } + 4)` cannot be reduced to `{ a } + 4`, as a block at the start of a line
/// will be interpreted as a statement instead of an expression.
///
/// See #8724, #13470
fn needs_parenthesis(cx: &LateContext<'_>, binary: &Expr<'_>, child: &Expr<'_>) -> Parens {
    match child.kind {
        ExprKind::Binary(_, lhs, _) | ExprKind::Cast(lhs, _) => {
            // For casts and binary expressions, we want to add parenthesis if
            // the parent HIR node is an expression, or if the parent HIR node
            // is a Block or Stmt, and the new left hand side would need
            // parenthesis be treated as a statement rather than an expression.
            if let Some((_, parent)) = cx.tcx.hir_parent_iter(binary.hir_id).next() {
                match parent {
                    Node::Expr(_) => return Parens::Needed,
                    Node::Block(_) | Node::Stmt(_) => {
                        // ensure we're checking against the leftmost expression of `child`
                        //
                        // ~~~~~~~~~~~ `binary`
                        //     ~~~ `lhs`
                        // 0 + {4} * 2
                        //     ~~~~~~~ `child`
                        return needs_parenthesis(cx, binary, lhs);
                    },
                    _ => return Parens::Unneeded,
                }
            }
        },
        ExprKind::If(..) | ExprKind::Match(..) | ExprKind::Block(..) | ExprKind::Loop(..) => {
            // For if, match, block, and loop expressions, we want to add parenthesis if
            // the closest ancestor node that is not an expression is a block or statement.
            // This would mean that the rustfix suggestion will appear at the start of a line, which causes
            // these expressions to be interpreted as statements if they do not have parenthesis.
            let mut prev_id = binary.hir_id;
            for (_, parent) in cx.tcx.hir_parent_iter(binary.hir_id) {
                if let Node::Expr(expr) = parent
                    && let ExprKind::Binary(_, lhs, _) | ExprKind::Cast(lhs, _) | ExprKind::Unary(_, lhs) = expr.kind
                    && lhs.hir_id == prev_id
                {
                    // Keep going until we find a node that encompasses left of `binary`
                    prev_id = expr.hir_id;
                    continue;
                }

                match parent {
                    Node::Block(_) | Node::Stmt(_) => return Parens::Needed,
                    _ => return Parens::Unneeded,
                };
            }
        },
        _ => {
            return Parens::Unneeded;
        },
    }
    Parens::Needed
}

fn span_ineffective_operation(
    cx: &LateContext<'_>,
    span: Span,
    arg: Span,
    parens: Parens,
    is_ref_coerced_to_val: bool,
) {
    let mut applicability = Applicability::MachineApplicable;
    let expr_snippet = snippet_with_applicability(cx, arg, "..", &mut applicability);
    let expr_snippet = if is_ref_coerced_to_val {
        format!("*{expr_snippet}")
    } else {
        expr_snippet.into_owned()
    };
    let suggestion = match parens {
        Parens::Needed => format!("({expr_snippet})"),
        Parens::Unneeded => expr_snippet,
    };

    span_lint_and_sugg(
        cx,
        IDENTITY_OP,
        span,
        "this operation has no effect",
        "consider reducing it to",
        suggestion,
        applicability,
    );
}

fn is_expr_used_with_type_annotation<'tcx>(cx: &LateContext<'tcx>, expr: &'tcx Expr<'tcx>) -> bool {
    match get_expr_use_site(cx.tcx, cx.typeck_results(), expr.span.ctxt(), expr).use_node(cx) {
        ExprUseNode::LetStmt(letstmt) => letstmt.ty.is_some(),
        ExprUseNode::Return(_) => true,
        _ => false,
    }
}

/// Check if the expression is an associated function without a type instance.
/// Example:
/// ```
/// trait Def {
///     fn def() -> Self;
/// }
/// impl Def for usize {
///     fn def() -> Self {
///         0
///     }
/// }
/// fn test() {
///     let _ = 0usize + &Default::default();
///     let _ = 0usize + &Def::def();
/// }
/// ```
fn is_assoc_fn_without_type_instance<'tcx>(cx: &LateContext<'tcx>, expr: &Expr<'tcx>) -> bool {
    if let ExprKind::Call(func, _) = peel_hir_expr_refs(expr).0.kind
        && let ExprKind::Path(QPath::Resolved(
            // If it's not None, don't need to go further.
            None,
            Path {
                res: Res::Def(DefKind::AssocFn, def_id),
                ..
            },
        )) = func.kind
        && let output_ty = cx
            .tcx
            .fn_sig(*def_id)
            .instantiate_identity()
            .skip_norm_wip()
            .skip_binder()
            .output()
        && let ty::Param(ty::ParamTy {
            name: kw::SelfUpper, ..
        }) = output_ty.kind()
    {
        return true;
    }
    false
}
