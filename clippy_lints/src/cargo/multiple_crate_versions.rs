use cargo_metadata::{DependencyKind, Metadata, Node, Package, PackageId};
use clippy_utils::diagnostics::span_lint;
use itertools::Itertools as _;
use rustc_data_structures::fx::{FxHashMap, FxHashSet};
use rustc_hir::def_id::LOCAL_CRATE;
use rustc_lint::LateContext;
use rustc_span::DUMMY_SP;

use super::MULTIPLE_CRATE_VERSIONS;

pub(super) fn check(cx: &LateContext<'_>, metadata: &Metadata, allowed_duplicate_crates: &FxHashSet<String>) {
    let local_name = cx.tcx.crate_name(LOCAL_CRATE);
    let mut packages = metadata.packages.clone();
    packages.sort_by(|a, b| a.name.cmp(&b.name));

    if let Some(resolve) = &metadata.resolve
        && let Some(local_id) = packages.iter().find_map(|p| {
            // p.name contains the original crate names with dashes intact
            // local_name contains the crate name as a namespace, with the dashes converted to underscores
            // the code below temporarily rectifies this discrepancy
            if p.name
                .as_bytes()
                .iter()
                .map(|b| if b == &b'-' { &b'_' } else { b })
                .eq(local_name.as_str().as_bytes())
            {
                Some(&p.id)
            } else {
                None
            }
        })
    {
        let normal_deps = collect_normal_deps(&resolve.nodes, local_id);

        for (name, group) in &packages
            .iter()
            .filter(|p| !allowed_duplicate_crates.contains(p.name.as_str()))
            .chunk_by(|p| &p.name)
        {
            let group: Vec<&Package> = group.collect();

            if group.len() <= 1 {
                continue;
            }

            if group.iter().all(|p| normal_deps.contains(&p.id)) {
                let mut versions: Vec<_> = group.into_iter().map(|p| &p.version).collect();
                versions.sort();
                let versions = versions.iter().join(", ");

                span_lint(
                    cx,
                    MULTIPLE_CRATE_VERSIONS,
                    DUMMY_SP,
                    format!("multiple versions for dependency `{name}`: {versions}"),
                );
            }
        }
    }
}

fn collect_normal_deps<'a>(nodes: &'a [Node], local_id: &PackageId) -> FxHashSet<&'a PackageId> {
    let nodes_by_id: FxHashMap<&PackageId, &Node> = nodes.iter().map(|node| (&node.id, node)).collect();
    let mut normal_deps = FxHashSet::default();
    let mut stack = vec![local_id];

    while let Some(pkg_id) = stack.pop() {
        if let Some(node) = nodes_by_id.get(pkg_id) {
            for dep in &node.deps {
                if dep
                    .dep_kinds
                    .iter()
                    .any(|info| matches!(info.kind, DependencyKind::Normal))
                    && normal_deps.insert(&dep.pkg)
                {
                    stack.push(&dep.pkg);
                }
            }
        }
    }

    normal_deps
}

#[cfg(test)]
mod tests {
    use cargo_metadata::{MetadataCommand, Node, PackageId};
    use std::fmt::Write as _;

    use super::collect_normal_deps;

    fn pkg_id(id: &str) -> PackageId {
        PackageId { repr: id.to_owned() }
    }

    fn parse_nodes(nodes: &[String]) -> Vec<Node> {
        let json = format!(
            concat!(
                r#"{{"packages":[],"workspace_members":[],"#,
                r#""resolve":{{"nodes":[{}],"root":null}},"#,
                r#""workspace_root":"","target_directory":"","version":1}}"#,
            ),
            nodes.join(","),
        );
        MetadataCommand::parse(json)
            .expect("valid metadata JSON")
            .resolve
            .expect("resolve graph present")
            .nodes
    }

    fn node_json(id: &str, deps: &[(&str, Option<&str>)]) -> String {
        let mut deps_json = String::new();
        for (i, (pkg, kind)) in deps.iter().enumerate() {
            if i > 0 {
                deps_json.push(',');
            }
            let kind_json = match kind {
                Some(k) => format!(r#""{k}""#),
                None => "null".to_owned(),
            };
            write!(
                deps_json,
                r#"{{"name":"{pkg}","pkg":"{pkg}","dep_kinds":[{{"kind":{kind_json},"target":null}}]}}"#,
            )
            .unwrap();
        }
        format!(r#"{{"id":"{id}","dependencies":[],"deps":[{deps_json}]}}"#)
    }

    #[test]
    fn normal_deps_filtering_and_cycles() {
        let nodes = parse_nodes(&[
            node_json(
                "root",
                &[("a", None), ("dev_only", Some("dev")), ("shared", Some("dev"))],
            ),
            node_json("a", &[("b", None), ("build_only", Some("build")), ("shared", None)]),
            node_json("b", &[("a", None)]),
            node_json("dev_only", &[("under_dev", None)]),
            node_json("build_only", &[]),
            node_json("shared", &[]),
            node_json("under_dev", &[]),
            node_json("cyc1", &[("cyc2", None)]),
            node_json("cyc2", &[("cyc1", None)]),
        ]);

        let deps = collect_normal_deps(&nodes, &pkg_id("root"));
        assert!(deps.contains(&pkg_id("a")));
        assert!(deps.contains(&pkg_id("b")));
        assert!(deps.contains(&pkg_id("shared")));
        assert!(!deps.contains(&pkg_id("root")));
        assert!(!deps.contains(&pkg_id("dev_only")));
        assert!(!deps.contains(&pkg_id("under_dev")));
        assert!(!deps.contains(&pkg_id("build_only")));
        assert!(!deps.contains(&pkg_id("cyc1")));
        assert!(!deps.contains(&pkg_id("cyc2")));
    }

    #[test]
    fn diamond_graph_is_linear() {
        const DEPTH: usize = 30;
        let mut nodes_json = Vec::with_capacity(DEPTH * 2 + 3);
        nodes_json.push(node_json("leaf_root", &[]));
        nodes_json.push(node_json("diamond_root", &[("l0_a", None), ("l0_b", None)]));
        for level in 0..DEPTH - 1 {
            let next_a = format!("l{}_a", level + 1);
            let next_b = format!("l{}_b", level + 1);
            let deps = [(next_a.as_str(), None), (next_b.as_str(), None)];
            nodes_json.push(node_json(&format!("l{level}_a"), &deps));
            nodes_json.push(node_json(&format!("l{level}_b"), &deps));
        }
        nodes_json.push(node_json(&format!("l{}_a", DEPTH - 1), &[("target", None)]));
        nodes_json.push(node_json(&format!("l{}_b", DEPTH - 1), &[("target", None)]));
        nodes_json.push(node_json("target", &[]));

        let nodes = parse_nodes(&nodes_json);

        let leaf_deps = collect_normal_deps(&nodes, &pkg_id("leaf_root"));
        assert!(leaf_deps.is_empty());

        let diamond_deps = collect_normal_deps(&nodes, &pkg_id("diamond_root"));
        assert_eq!(diamond_deps.len(), DEPTH * 2 + 1);
        assert!(diamond_deps.contains(&pkg_id("target")));
        assert!(!diamond_deps.contains(&pkg_id("diamond_root")));
        assert!(!diamond_deps.contains(&pkg_id("leaf_root")));
    }
}
