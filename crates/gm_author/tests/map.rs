//! Maps of a small library on disk.
#![allow(clippy::unwrap_used, reason = "a failed step is a failed test")]

use gm_author::{Provenance, check_layout, clusters, library_map, start};
use gm_index::Library;

#[test]
fn a_map_shows_every_module_once_and_opens_by_folder() {
    let folder = std::env::temp_dir().join(format!("gm-map-{}", std::process::id()));
    let write = |path: &str, text: &str| {
        let path = folder.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    for at in 0..40 {
        write(&format!("Top/Base/N{at}.lean"), "def one := 1\n");
        write(
            &format!("Top/Use/N{at}.lean"),
            &format!("import Top.Base.N{at}\n"),
        );
    }
    write("Top/Alone/A.lean", "def a := 1\n");
    write(
        "Top/End.lean",
        "import Top.Use.N1\ntheorem goal : 1 = 1 := rfl\n",
    );
    let library = Library::scan(&folder).unwrap();
    let tree = clusters(&library);
    let goals = library.declarations_named("goal");
    let from = Provenance {
        folder: "lean".into(),
        ..Provenance::default()
    };
    let root = start(&tree);
    assert_eq!(tree.get(root).name, "Top");
    let map = library_map("Small", &library, &tree, root, &goals, &from).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();

    assert!(check_layout(&map.scene).is_empty());
    let shown: usize = map.places.iter().map(|at| tree.get(at.cluster).count).sum();
    assert_eq!(shown, library.modules().len());
    // What is imported is above what imports it, and the goal stands out.
    let top = |name: &str| {
        let place = map
            .places
            .iter()
            .find(|at| tree.get(at.cluster).name == name);
        place.unwrap().area[1]
    };
    assert!(top("Top.Base") < top("Top.Use") && top("Top.Use") < top("Top.End"));
    let boxes = serde_json::to_string(&map.scene.nodes).unwrap();
    assert_eq!(boxes.matches(&format!("{:?}", "accent")).count(), 1);
    let last = map.scene.steps.last().unwrap();
    assert_eq!(last.anchor.as_ref().unwrap().path, "lean/Top/End.lean");

    let base = tree.named("Top.Base").unwrap();
    let inner = library_map("Small", &library, &tree, base, &goals, &from).unwrap();
    assert_eq!(inner.places.len(), 40);
    assert!(inner.scene.steps.iter().all(|step| step.anchor.is_none()));
}
