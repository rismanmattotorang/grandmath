//! Groups dotted names, such as `RiemannHypothesis.Zeta.Basic`, into a tree of clusters,
//! and opens clusters until a budget of boxes is used. The model is `lod_invariant` in
//! `proofs/GrandMath/Scene.lean`: opening keeps the front within its budget and shows
//! every name exactly once.

use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ClusterId(pub usize);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cluster {
    /// The name so far. Empty for the root.
    pub name: String,
    pub parent: Option<ClusterId>,
    pub children: Vec<ClusterId>,
    /// The given name that this leaf stands for, by its position.
    pub leaf: Option<usize>,
    /// How many of the given names are inside.
    pub count: usize,
}

/// A tree of names. Cluster 0 is the root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clusters {
    clusters: Vec<Cluster>,
    leaves: Vec<ClusterId>,
}

/// Edges between two boxes of a front, taken together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link {
    pub from: ClusterId,
    pub to: ClusterId,
    pub count: usize,
}

impl Clusters {
    pub fn new<'name>(names: impl IntoIterator<Item = &'name str>) -> Self {
        let mut tree = Self {
            clusters: vec![Cluster {
                name: String::new(),
                parent: None,
                children: Vec::new(),
                leaf: None,
                count: 0,
            }],
            leaves: Vec::new(),
        };
        // The module `A.B` and the folder `A/B/` often both exist. The folder is a cluster
        // and the module is a leaf of its own inside it.
        let mut folders: HashMap<String, ClusterId> = HashMap::new();
        let mut all: Vec<(usize, &str)> = names.into_iter().enumerate().collect();
        tree.leaves = vec![ClusterId(0); all.len()];
        all.sort_by(|a, b| a.1.cmp(b.1).then(a.0.cmp(&b.0)));
        for (_, name) in &all {
            let mut parent = ClusterId(0);
            for (at, _) in name.match_indices('.') {
                let prefix = &name[..at];
                parent = match folders.get(prefix) {
                    Some(folder) => *folder,
                    None => {
                        let folder = tree.add(prefix, parent, None);
                        folders.insert(prefix.to_owned(), folder);
                        folder
                    }
                };
            }
        }
        for (position, name) in all {
            let parent = folders.get(name).copied().unwrap_or_else(|| {
                name.rfind('.')
                    .and_then(|at| folders.get(&name[..at]).copied())
                    .unwrap_or(ClusterId(0))
            });
            let leaf = tree.add(name, parent, Some(position));
            tree.leaves[position] = leaf;
            let mut inside = Some(leaf);
            while let Some(cluster) = inside {
                tree.clusters[cluster.0].count += 1;
                inside = tree.clusters[cluster.0].parent;
            }
        }
        // Folders were all made first. Readers look for names in one order.
        for at in 0..tree.clusters.len() {
            let mut children = std::mem::take(&mut tree.clusters[at].children);
            children.sort_by(|a, b| tree.clusters[a.0].name.cmp(&tree.clusters[b.0].name));
            tree.clusters[at].children = children;
        }
        tree
    }

    fn add(&mut self, name: &str, parent: ClusterId, leaf: Option<usize>) -> ClusterId {
        let id = ClusterId(self.clusters.len());
        self.clusters.push(Cluster {
            name: name.to_owned(),
            parent: Some(parent),
            children: Vec::new(),
            leaf,
            count: 0,
        });
        self.clusters[parent.0].children.push(id);
        id
    }

    pub fn get(&self, cluster: ClusterId) -> &Cluster {
        &self.clusters[cluster.0]
    }

    /// The folder with this full name.
    pub fn named(&self, name: &str) -> Option<ClusterId> {
        self.clusters
            .iter()
            .position(|cluster| cluster.leaf.is_none() && cluster.name == name)
            .map(ClusterId)
    }

    /// The leaf of a given name, by its position.
    pub fn leaf(&self, position: usize) -> ClusterId {
        self.leaves[position]
    }

    /// The clusters to show: starts with the content of `root` and opens the largest
    /// cluster whose content still fits, until none does.
    pub fn front(&self, root: ClusterId, budget: usize) -> Vec<ClusterId> {
        let mut front = vec![root];
        // A cluster whose content did not fit cannot fit later: the front only grows.
        let mut tried = vec![false; self.clusters.len()];
        loop {
            let largest = front
                .iter()
                .enumerate()
                .filter(|(_, cluster)| {
                    !tried[cluster.0] && !self.clusters[cluster.0].children.is_empty()
                })
                .max_by_key(|(at, cluster)| (self.clusters[cluster.0].count, usize::MAX - at))
                .map(|(at, cluster)| (at, *cluster));
            let Some((at, cluster)) = largest else {
                return front;
            };
            tried[cluster.0] = true;
            let children = &self.clusters[cluster.0].children;
            if front.len() - 1 + children.len() <= budget {
                front.splice(at..=at, children.iter().copied());
            }
        }
    }

    /// Joins edges between given names into edges between the clusters of a front. Edges
    /// inside one cluster, and those that leave the front, are left out.
    pub fn links(
        &self,
        front: &[ClusterId],
        edges: impl IntoIterator<Item = (usize, usize)>,
    ) -> Vec<Link> {
        let mut shown: Vec<Option<ClusterId>> = vec![None; self.clusters.len()];
        for cluster in front {
            shown[cluster.0] = Some(*cluster);
        }
        // Parents come before their children, so one pass reaches every level.
        for index in 1..self.clusters.len() {
            if shown[index].is_none() {
                shown[index] = self.clusters[index].parent.and_then(|up| shown[up.0]);
            }
        }
        let mut links: BTreeMap<(ClusterId, ClusterId), usize> = BTreeMap::new();
        for (from, to) in edges {
            let ends = (shown[self.leaves[from].0], shown[self.leaves[to].0]);
            if let (Some(from), Some(to)) = ends
                && from != to
            {
                *links.entry((from, to)).or_default() += 1;
            }
        }
        links
            .into_iter()
            .map(|((from, to), count)| Link { from, to, count })
            .collect()
    }
}
