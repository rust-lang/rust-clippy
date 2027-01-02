use super::UNNECESSARY_AS_SLICE;
use clippy_utils::diagnostics::span_lint_and_sugg;
use clippy_utils::ty::{get_adt_inherent_method, peel_and_count_ty_refs};
use clippy_utils::{get_parent_expr, sym};
use rustc_errors::Applicability;
use rustc_hir::def::DefKind;
use rustc_hir::{Expr, ExprKind, HirId, PathSegment};
use rustc_infer::infer::TyCtxtInferExt as _;
use rustc_infer::traits::Obligation;
use rustc_lint::LateContext;
use rustc_middle::traits::{EvaluationResult, ObligationCause};
use rustc_middle::ty::{self, AssocItem, AssocTag, GenericArg, TraitRef, Ty, TypeVisitableExt as _};
use rustc_span::def_id::DefId;
use rustc_span::{DUMMY_SP, Symbol};
use rustc_trait_selection::traits::query::evaluate_obligation::InferCtxtExt as _;
use std::iter;

fn trait_may_apply<'tcx>(cx: &LateContext<'tcx>, ty: Ty<'tcx>, trait_id: DefId) -> bool {
    if ty.has_infer() || ty.has_escaping_bound_vars() {
        return false;
    }
    let ty = cx.tcx.erase_and_anonymize_regions(ty);
    let (infcx, param_env) = cx.tcx.infer_ctxt().build_with_typing_env(cx.typing_env());
    let args = infcx.fresh_args_for_item(DUMMY_SP, trait_id);
    let trait_ref = TraitRef::new(
        cx.tcx,
        trait_id,
        [GenericArg::from(ty)].into_iter().chain(args.into_iter().skip(1)),
    );
    let obligation = Obligation::new(cx.tcx, ObligationCause::dummy(), param_env, trait_ref);
    infcx
        .evaluate_obligation(&obligation)
        .is_ok_and(EvaluationResult::may_apply)
}

/// Checks whether removing `.as_slice()` / `.as_mut_slice()` would cause `method_name`
/// to resolve to an in-scope trait method on `recv_ty` (or one of its deref steps before `[T]`)
/// instead of the `[T]`/`Vec<T>` inherent method.
fn has_shadowing_trait_method<'tcx>(
    cx: &LateContext<'tcx>,
    parent_expr_id: HirId,
    recv_ty: Ty<'tcx>,
    vec_ty: Ty<'tcx>,
    n_refs: usize,
    method_name: Symbol,
) -> bool {
    let Some(traits) = cx.tcx.in_scope_traits(parent_expr_id) else {
        return false;
    };
    let vec_has_inherent = get_adt_inherent_method(cx, vec_ty, method_name).is_some_and(AssocItem::is_method);

    // `n_refs + 1` is the total number of deref steps from `recv_ty` down to `vec_ty` (before `[T]`).
    // When `Vec` itself has an inherent method with this name, it takes precedence over
    // trait methods on `Vec` and single-ref `&Vec`/`&mut Vec`, so only 2+ ref steps can shadow it.
    let step_count = if vec_has_inherent {
        n_refs.saturating_sub(1)
    } else {
        n_refs + 1
    };
    if step_count == 0 {
        return false;
    }

    let steps = iter::successors(Some(recv_ty), |ty| match *ty.kind() {
        ty::Ref(_, inner, _) => Some(inner),
        _ => None,
    })
    .take(step_count);

    traits.iter().any(|trait_cand| {
        let trait_id = trait_cand.def_id;
        if cx.tcx.def_kind(trait_id) != DefKind::Trait {
            return false;
        }
        cx.tcx
            .associated_items(trait_id)
            .filter_by_name_unhygienic_and_kind(method_name, AssocTag::Fn)
            .filter(|item| item.is_method())
            .any(|method| {
                let takes_ref_self = cx
                    .tcx
                    .fn_sig(method.def_id)
                    .instantiate_identity()
                    .skip_binder()
                    .inputs()
                    .first()
                    .copied()
                    .is_some_and(Ty::is_ref);

                steps.clone().any(|step_ty| {
                    trait_may_apply(cx, step_ty, trait_id)
                        || (!takes_ref_self
                            && (trait_may_apply(
                                cx,
                                Ty::new_imm_ref(cx.tcx, cx.tcx.lifetimes.re_erased, step_ty),
                                trait_id,
                            ) || trait_may_apply(
                                cx,
                                Ty::new_mut_ref(cx.tcx, cx.tcx.lifetimes.re_erased, step_ty),
                                trait_id,
                            )))
                })
            })
    })
}

pub(super) fn check<'tcx>(cx: &LateContext<'tcx>, expr: &Expr<'tcx>, recv: &Expr<'tcx>, name: Symbol) {
    if !expr.span.from_expansion()
        && let Some(parent_expr) = get_parent_expr(cx, expr)
        // the parent is also a method call
        && let ExprKind::MethodCall(PathSegment { ident: parent_method_ident, .. }, parent_recv, ..) = parent_expr.kind
        // Excluding `as_ptr` and `as_mut_ptr` because they are commonly used to get raw pointers for FFI or unsafe code, and removing them might change the semantics of the code.
        && !(parent_method_ident.name == sym::as_ptr || parent_method_ident.name == sym::as_mut_ptr)
        // the parent's recv is the same as the current expr
        && parent_recv.hir_id == expr.hir_id
        // the current expr is an inherent `Vec::as_slice` / `Vec::as_mut_slice`
        && cx
            .typeck_results()
            .type_dependent_def_id(expr.hir_id)
            .is_some_and(|fn_id| cx.tcx.trait_of_assoc(fn_id).is_none())
        // the parent is not a trait method
        && let opt_fn_id = cx.typeck_results().type_dependent_def_id(parent_expr.hir_id)
        && opt_fn_id.is_none_or(|fn_id| cx.tcx.trait_of_assoc(fn_id).is_none())
        // checking whether the recv is a `Vec`
        && let recv_ty = cx.typeck_results().expr_ty(recv)
        && let (vec_ty, n_refs, _) = peel_and_count_ty_refs(recv_ty)
        && vec_ty
            .ty_adt_def()
            .is_some_and(|adt| cx.tcx.is_diagnostic_item(sym::Vec, adt.did()))
        && !has_shadowing_trait_method(cx, parent_expr.hir_id, recv_ty, vec_ty, n_refs, parent_method_ident.name)
        && let Some(as_slice_span) = expr.span.trim_start(recv.span)
    {
        let parent_method_name = parent_method_ident.name;
        span_lint_and_sugg(
            cx,
            UNNECESSARY_AS_SLICE,
            as_slice_span,
            format!(
                "this `{name}` is unnecessary because the following method (`{parent_method_name}`) can be called on `Vec` directly"
            ),
            format!("remove `{name}`"),
            String::new(),
            Applicability::MachineApplicable,
        );
    }
}
