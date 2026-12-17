use clippy_config::Conf;
use clippy_config::types::{DisallowedPathWithoutReplacement, DisallowedTraitScope, create_disallowed_map};
use clippy_utils::diagnostics::span_lint_and_then;
use clippy_utils::macros::{
    FormatArgsStorage, find_format_arg_expr, first_node_macro_backtrace, root_macro_call_first_node,
};
use clippy_utils::paths::{self, PathNS, find_crates, lookup_path};
use clippy_utils::sym;
use rustc_ast::{FormatArgs, FormatArgsPiece, FormatTrait};
use rustc_data_structures::fx::FxHashMap;
use rustc_errors::Diag;
use rustc_hir::def::{DefKind, Res};
use rustc_hir::def_id::{DefId, DefIdMap};
use rustc_hir::{Expr, ExprKind, PrimTy};
use rustc_infer::infer::TyCtxtInferExt as _;
use rustc_infer::traits::{Obligation, ObligationCause};
use rustc_lint::{LateContext, LateLintPass, LintContext as _, impl_lint_pass};
use rustc_middle::traits::EvaluationResult;
use rustc_middle::ty::{self, GenericArgs, TraitRef, Ty, TyCtxt, TypeVisitableExt as _};
use rustc_span::{DUMMY_SP, Span, Spanned, Symbol};
use rustc_trait_selection::traits::query::evaluate_obligation::InferCtxtExt as _;

declare_clippy_lint! {
    /// ### What it does
    /// Denies using a configured type via a configured trait interface.
    ///
    /// Note: This lint only triggers if entries are defined in the `clippy.toml` file.
    ///
    /// ### Why restrict this?
    /// Some trait implementations on certain types produce undesirable results.
    /// For example, `Debug` formatting of path types includes escaping and quoting
    /// that is usually not wanted in user-facing output.
    ///
    /// ### Known problems
    /// - A reference is treated like the type it refers to. A use of a trait implementation for
    ///   `&Foo` is linted as a use on `Foo`, and `implements` does not match a trait that only
    ///   `&Foo` implements.
    /// - Only direct uses are linted. A use through a wrapper type or through generic code is not:
    ///   with `Debug` disallowed for `PathBuf`, `println!("{:?}", Some(path))` is not linted.
    /// - Operators on primitive types (e.g. `1.0 == 2.0`) are not linted, and neither are implicit
    ///   uses such as deref coercions.
    ///
    /// ### Example
    /// An example `clippy.toml` configuration that disallows a trait for some types:
    /// ```toml
    /// # clippy.toml
    /// [[disallowed-trait-usage]]
    /// trait = "std::fmt::Debug"
    /// reason = "Debug output is not meant for end users"
    /// # Forbid `Debug` formatting of specific types:
    /// types = [
    ///     { path = "std::path::PathBuf", reason = "Use path.display() instead" },
    ///     "std::path::Path",
    /// ]
    /// # Forbid `Debug` formatting of every type implementing these traits:
    /// implements = [
    ///     { path = "std::error::Error", reason = "Use Display for errors" },
    /// ]
    /// ```
    ///
    /// Disallow a trait for every type:
    /// ```toml
    /// # clippy.toml
    /// [[disallowed-trait-usage]]
    /// trait = "std::fmt::Pointer"
    /// reason = "Do not print addresses"
    /// ```
    ///
    /// The same, written as a plain path without a reason:
    /// ```toml
    /// # clippy.toml
    /// disallowed-trait-usage = ["std::fmt::Pointer"]
    /// ```
    ///
    /// With the first configuration:
    /// ```no_run
    /// use std::path::PathBuf;
    /// let path = PathBuf::from("/tmp");
    /// println!("{path:?}"); // Triggers the lint
    /// ```
    /// Use instead:
    /// ```no_run
    /// use std::path::PathBuf;
    /// let path = PathBuf::from("/tmp");
    /// println!("{}", path.display()); // OK
    /// ```
    #[clippy::version = "1.102.0"]
    pub DISALLOWED_TRAIT_USAGE,
    restriction,
    "use of a type via a disallowed trait interface"
}

impl_lint_pass!(DisallowedTraitUsage => [DISALLOWED_TRAIT_USAGE]);

/// A configured path, together with the entry it was written as.
#[derive(Clone, Copy)]
struct DisallowedPathEntry {
    /// The path as written in the configuration.
    path: &'static str,

    /// The configuration entry the path came from, carrying its `reason`.
    disallowed_path: &'static DisallowedPathWithoutReplacement,
}

impl From<(&'static str, &'static DisallowedPathWithoutReplacement)> for DisallowedPathEntry {
    fn from((path, disallowed_path): (&'static str, &'static DisallowedPathWithoutReplacement)) -> Self {
        Self { path, disallowed_path }
    }
}

/// The concrete types of a `types` list.
struct DisallowedTypes {
    def_ids: DefIdMap<DisallowedPathEntry>,
    prim_tys: FxHashMap<PrimTy, DisallowedPathEntry>,
}

impl DisallowedTypes {
    fn get(&self, ty: Ty<'_>) -> Option<DisallowedPathEntry> {
        match ty.kind() {
            ty::Adt(adt_def, _) => self.def_ids.get(&adt_def.did()).copied(),
            _ => ty_as_prim(ty).and_then(|prim| self.prim_tys.get(&prim).copied()),
        }
    }
}

/// Which types a trait is forbidden for.
enum Forbidden {
    /// Every type, for an entry with neither `types` nor `implements`.
    AllTypes,

    /// Only the configured types, for an entry with `types`, `implements`, or both.
    Specific {
        /// Concrete types, from `types`.
        types: DisallowedTypes,

        /// Traits whose implementors are disallowed, from `implements`.
        implements: Vec<(DefId, DisallowedPathEntry)>,
    },
}

/// One resolved `disallowed-trait-usage` entry: a trait plus the types it may not be used on.
struct ResolvedEntry {
    /// More than one, if several versions of the crate that defines the trait are loaded.
    trait_def_ids: Vec<DefId>,
    trait_path: &'static str,
    forbidden: Forbidden,

    /// The `reason` of the entry, applying to everything it forbids.
    reason: Option<&'static str>,
}

/// The lint pass of [`DISALLOWED_TRAIT_USAGE`].
pub struct DisallowedTraitUsage {
    format_args: FormatArgsStorage,

    /// In the order of the configuration.
    entries: Vec<ResolvedEntry>,
}

/// Returns true if path's root crate is loaded (or the path is a single segment).
fn is_crate_loaded(tcx: TyCtxt<'_>, sym_path: &[Symbol]) -> bool {
    sym_path.len() < 2 || !find_crates(tcx, sym_path[0]).is_empty()
}

/// Warns that a configured path does not refer to the expected kind of item.
fn emit_invalid_path_warning(tcx: TyCtxt<'_>, sym_path: &[Symbol], path: &str, expected: &str, span: Span) {
    // A `clippy.toml` is shared by all crates of a workspace, so it can name crates that the
    // crate being linted does not depend on. Don't warn about those:
    // https://github.com/rust-lang/rust-clippy/pull/14397#issuecomment-2848328221
    if !is_crate_loaded(tcx, sym_path) {
        return;
    }

    // Re-lookup in arbitrary namespace to produce a good "expected X, found Y" message
    let found = lookup_path(tcx, PathNS::Arbitrary, sym_path);
    let message = if let Some(&def_id) = found.first() {
        let (article, description) = tcx.article_and_description(def_id);
        format!("expected a {expected}, found {article} {description}")
    } else {
        format!("`{path}` does not refer to a reachable {expected}")
    };

    tcx.sess
        .dcx()
        .struct_span_warn(span, message)
        .with_help("add `allow-invalid = true` to the entry to suppress this warning")
        .emit();
}

/// Resolves the `types` of a `disallowed-trait-usage` entry.
#[expect(rustc::potential_query_instability, reason = "collected into another unordered map")]
fn resolve_types(tcx: TyCtxt<'_>, types: &'static [DisallowedPathWithoutReplacement]) -> DisallowedTypes {
    let (def_ids, prim_tys) = create_disallowed_map(
        tcx,
        types,
        PathNS::Type,
        |def_kind| matches!(def_kind, DefKind::Struct | DefKind::Union | DefKind::Enum),
        "type",
        true,
    );

    DisallowedTypes {
        def_ids: def_ids
            .into_items()
            .map(|(def_id, entry)| (def_id, entry.into()))
            .into(),
        prim_tys: prim_tys
            .into_iter()
            .map(|(prim_ty, entry)| (prim_ty, entry.into()))
            .collect(),
    }
}

/// Resolves the `implements` of a `disallowed-trait-usage` entry.
fn resolve_implements(
    tcx: TyCtxt<'_>,
    implements: &'static [DisallowedPathWithoutReplacement],
) -> Vec<(DefId, DisallowedPathEntry)> {
    let (def_ids, _) = create_disallowed_map(
        tcx,
        implements,
        PathNS::Type,
        |def_kind| matches!(def_kind, DefKind::Trait),
        "trait",
        false,
    );

    let mut implements_def_ids: Vec<(DefId, DisallowedPathEntry)> = def_ids
        .into_items()
        .into_sorted_stable_ord_by_key(|(_, (path, _))| path)
        .into_iter()
        .map(|(def_id, entry)| (def_id, entry.into()))
        .collect();

    // In the order of the configuration, so that a type that implements several of the traits
    // is reported for the first one listed.
    implements_def_ids.sort_by_key(|(_, entry)| {
        implements
            .iter()
            .position(|disallowed_path| disallowed_path.path() == entry.path)
    });
    implements_def_ids
}

/// Resolves the `trait` of a `disallowed-trait-usage` entry.
///
/// Returns one `DefId` for each loaded version of the crate that defines the trait.
fn resolve_trait_def_ids(tcx: TyCtxt<'_>, path: &str, allow_invalid: bool, span: Span) -> Vec<DefId> {
    let sym_path: Vec<Symbol> = path.split("::").map(Symbol::intern).collect();
    let def_ids: Vec<DefId> = lookup_path(tcx, PathNS::Type, &sym_path)
        .into_iter()
        .filter(|&def_id| matches!(tcx.def_kind(def_id), DefKind::Trait))
        .collect();

    if def_ids.is_empty() && !allow_invalid {
        emit_invalid_path_warning(tcx, &sym_path, path, "trait", span);
    }
    def_ids
}

/// Checks whether `ty` implements a trait, for any generic arguments of the trait.
///
/// For example, `String` implements `AsRef`, because it implements `AsRef<str>`.
fn implements_trait_for_any_args<'tcx>(cx: &LateContext<'tcx>, ty: Ty<'tcx>, trait_def_id: DefId) -> bool {
    let tcx = cx.tcx;

    let ty = tcx.erase_and_anonymize_regions(ty);
    if ty.has_escaping_bound_vars() {
        return false;
    }

    let (infcx, param_env) = tcx.infer_ctxt().build_with_typing_env(cx.typing_env());
    let args = GenericArgs::for_item(tcx, trait_def_id, |param, _| {
        let is_self = param.index == 0;
        if is_self {
            ty.into()
        } else {
            infcx.var_for_def(DUMMY_SP, param)
        }
    });
    let trait_ref = TraitRef::new_from_args(tcx, trait_def_id, args);
    let obligation = Obligation::new(tcx, ObligationCause::dummy(), param_env, trait_ref);

    // Unknown generic arguments can match several impls, which evaluates as ambiguous:
    // `String` implements both `AsRef<str>` and `AsRef<[u8]>`.
    infcx
        .evaluate_obligation(&obligation)
        .is_ok_and(EvaluationResult::may_apply)
}

impl DisallowedTraitUsage {
    pub fn new(tcx: TyCtxt<'_>, conf: &'static Conf, format_args: FormatArgsStorage) -> Self {
        let entries = conf
            .disallowed_trait_usage
            .iter()
            .filter_map(|entry| {
                let Spanned {
                    node: trait_path,
                    span: trait_span,
                } = &entry.trait_path;
                let trait_def_ids = resolve_trait_def_ids(tcx, trait_path, entry.allow_invalid, *trait_span);

                let forbidden = match &entry.scope {
                    DisallowedTraitScope::AllTypes => Forbidden::AllTypes,
                    DisallowedTraitScope::Specific { types, implements } => Forbidden::Specific {
                        types: resolve_types(tcx, types),
                        implements: resolve_implements(tcx, implements),
                    },
                };

                if trait_def_ids.is_empty() {
                    None
                } else {
                    Some(ResolvedEntry {
                        trait_def_ids,
                        trait_path,
                        forbidden,
                        reason: entry.reason.as_deref(),
                    })
                }
            })
            .collect();

        Self { format_args, entries }
    }

    /// Checks the traits that the placeholders of a format string use, e.g. `Debug` for `{:?}`.
    fn check_format_args<'tcx>(&self, cx: &LateContext<'tcx>, expr: &'tcx Expr<'tcx>, format_args: &FormatArgs) {
        for piece in &format_args.template {
            if let FormatArgsPiece::Placeholder(placeholder) = piece
                && let Ok(index) = placeholder.argument.index
                && let Some(arg) = format_args.arguments.all_args().get(index)
                && let Some(arg_expr) = find_format_arg_expr(expr, arg)
                && let Some(trait_def_id) = format_trait_def_id(cx, placeholder.format_trait)
            {
                let ty = cx.typeck_results().expr_ty(arg_expr);
                let report_span = placeholder.span.unwrap_or(arg_expr.span);
                self.check_type_trait(cx, ty, trait_def_id, report_span);
            }
        }
    }

    /// Checks an expression that the type checker resolved to a method call.
    ///
    /// That is `value.method()`, and also an overloaded operator such as `a == b`.
    fn check_method_call<'tcx>(&self, cx: &LateContext<'tcx>, expr: &Expr<'tcx>, span: Span) {
        let typeck_results = cx.typeck_results();
        if let Some(method_def_id) = typeck_results.type_dependent_def_id(expr.hir_id) {
            let method_parent = cx.tcx.parent(method_def_id);
            if matches!(cx.tcx.def_kind(method_parent), DefKind::Trait)
                // The `Self` type of the trait, after auto-deref of the receiver
                && let Some(self_ty) = self_ty_of_args(typeck_results.node_args(expr.hir_id))
            {
                self.check_type_trait(cx, self_ty, method_parent, span);
            }
        }
    }

    /// Lints the use of a trait on a type, if an entry disallows it.
    ///
    /// Only the first entry that matches is reported.
    fn check_type_trait<'tcx>(&self, cx: &LateContext<'tcx>, ty: Ty<'tcx>, trait_def_id: DefId, span: Span) {
        // A reference is treated like the type it refers to
        let ty = ty.peel_refs();

        for entry in &self.entries {
            let ResolvedEntry {
                trait_def_ids,
                trait_path,
                forbidden,
                reason,
            } = entry;

            if !trait_def_ids.contains(&trait_def_id) {
                continue;
            }

            let note_reason = |diag: &mut Diag<'_>| {
                if let Some(reason) = reason {
                    diag.note((*reason).to_owned());
                }
            };

            match forbidden {
                Forbidden::AllTypes => {
                    span_lint_and_then(
                        cx,
                        DISALLOWED_TRAIT_USAGE,
                        span,
                        format!("use of trait `{trait_path}` is disallowed"),
                        note_reason,
                    );
                    return;
                },
                Forbidden::Specific { types, implements } => {
                    // Prefer an exact `types` match
                    let matched = types.get(ty).map(|entry| (entry, "use of")).or_else(|| {
                        implements
                            .iter()
                            .find(|&&(impl_trait_id, _)| implements_trait_for_any_args(cx, ty, impl_trait_id))
                            .map(|&(_, entry)| (entry, "use of implementor of"))
                    });

                    if let Some((DisallowedPathEntry { path, disallowed_path }, prefix)) = matched {
                        span_lint_and_then(
                            cx,
                            DISALLOWED_TRAIT_USAGE,
                            span,
                            format!("{prefix} `{path}` via trait `{trait_path}` is disallowed"),
                            |diag| {
                                disallowed_path.diag_amendment(span)(diag);
                                note_reason(diag);
                            },
                        );
                        return;
                    }
                },
            }
        }
    }
}

/// The primitive type that `ty` is, in the form that a configured path such as `"i32"` resolves to.
fn ty_as_prim(ty: Ty<'_>) -> Option<PrimTy> {
    match *ty.kind() {
        ty::Bool => Some(PrimTy::Bool),
        ty::Char => Some(PrimTy::Char),
        ty::Str => Some(PrimTy::Str),
        ty::Int(int_ty) => Some(PrimTy::Int(int_ty)),
        ty::Uint(uint_ty) => Some(PrimTy::Uint(uint_ty)),
        ty::Float(float_ty) => Some(PrimTy::Float(float_ty)),
        _ => None,
    }
}

/// The trait that a format placeholder uses, e.g. `LowerHex` for `{:x}`.
fn format_trait_def_id(cx: &LateContext<'_>, format_trait: FormatTrait) -> Option<DefId> {
    match format_trait {
        FormatTrait::Debug => cx.tcx.get_diagnostic_item(sym::Debug),
        FormatTrait::Display => cx.tcx.get_diagnostic_item(sym::Display),
        FormatTrait::Pointer => cx.tcx.get_diagnostic_item(sym::Pointer),

        // These have no diagnostic item:
        FormatTrait::Binary => paths::FMT_BINARY.only(cx),
        FormatTrait::LowerExp => paths::FMT_LOWER_EXP.only(cx),
        FormatTrait::LowerHex => paths::FMT_LOWER_HEX.only(cx),
        FormatTrait::Octal => paths::FMT_OCTAL.only(cx),
        FormatTrait::UpperExp => paths::FMT_UPPER_EXP.only(cx),
        FormatTrait::UpperHex => paths::FMT_UPPER_HEX.only(cx),
    }
}

/// Is this `format_args!`, or one of its built-in variants?
fn is_format_args_macro(cx: &LateContext<'_>, macro_def_id: DefId) -> bool {
    matches!(
        cx.tcx.item_name(macro_def_id),
        sym::const_format_args | sym::format_args | sym::format_args_nl
    )
}

/// The `Self` type in the generic arguments of a trait item.
fn self_ty_of_args(args: GenericArgs<'_>) -> Option<Ty<'_>> {
    args.iter().next().and_then(ty::GenericArg::as_type)
}

/// The `Self` type of a path to a trait item, e.g. of `Trait::method` or `<Type as Trait>::CONST`.
fn trait_item_path_self_ty<'tcx>(cx: &LateContext<'tcx>, path_expr: &Expr<'tcx>) -> Option<Ty<'tcx>> {
    let typeck_results = cx.typeck_results();
    let args = match typeck_results.expr_ty(path_expr).kind() {
        // The paths that `for` loops and `.await` desugar to have no node args,
        // but the type of a path to a function always has the generic arguments.
        // The binder is for late-bound lifetimes of the function, which `Self` can't name.
        ty::FnDef(_, args) => args.skip_binder(),
        _ => typeck_results.node_args(path_expr.hir_id),
    };
    self_ty_of_args(args)
}

impl<'tcx> LateLintPass<'tcx> for DisallowedTraitUsage {
    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx Expr<'tcx>) {
        if self.entries.is_empty() {
            return;
        }

        // Check the placeholders of format strings. These need special handling, because
        // `format_args!` does not expand to calls of the formatting traits (`Debug::fmt`, …).
        // Every format macro (`println!`, `panic!`, a local wrapper, …) expands to `format_args!`,
        // so looking for that finds them all, also when they are nested in other macros.
        if let Some(macro_call) =
            first_node_macro_backtrace(cx, expr).find(|macro_call| is_format_args_macro(cx, macro_call.def_id))
            && let Some(format_args) = self.format_args.get(cx, expr, macro_call.expn)
        {
            self.check_format_args(cx, expr, format_args);
            return;
        }

        if expr.span.in_external_macro(cx.sess().source_map()) {
            // The user can't change code coming from an external macro. The exception is
            // `write!(w, …)`, which expands to `w.write_fmt(…)`: a use of a `Write` trait on `w`.
            if let ExprKind::MethodCall(_, receiver, ..) = expr.kind
                && let Some(macro_call) = root_macro_call_first_node(cx, expr)
                && matches!(
                    cx.tcx.get_diagnostic_name(macro_call.def_id),
                    Some(sym::write_macro | sym::writeln_macro)
                )
            {
                self.check_method_call(cx, expr, receiver.span);
            }
            return;
        }

        match expr.kind {
            // Method calls where the method comes from a trait, e.g. `value.method()`
            ExprKind::MethodCall(name, ..) => self.check_method_call(cx, expr, name.ident.span),
            // Overloaded operators, e.g. `a == b` or `a[b]`
            ExprKind::Binary(..) | ExprKind::AssignOp(..) | ExprKind::Unary(..) | ExprKind::Index(..) => {
                self.check_method_call(cx, expr, expr.span);
            },
            // Paths to trait items, e.g. `Trait::method(&value)` or `<Type as Trait>::CONST`.
            // This includes the calls that `for` loops and `.await` desugar to.
            ExprKind::Path(ref qpath) => {
                if let Res::Def(DefKind::AssocFn | DefKind::AssocConst, def_id) = cx.qpath_res(qpath, expr.hir_id) {
                    let parent = cx.tcx.parent(def_id);
                    if matches!(cx.tcx.def_kind(parent), DefKind::Trait)
                        && let Some(self_ty) = trait_item_path_self_ty(cx, expr)
                    {
                        self.check_type_trait(cx, self_ty, parent, expr.span);
                    }
                }
            },
            _ => {},
        }
    }
}
