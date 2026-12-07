//! The visible tree as ONE flat list of fixed-height entries (VS Code's explorer is a
//! flat virtual list): node rows and the app's rows inside expandable files, in display
//! order. Rendering, keyboard navigation and `scroll_into_view` all walk this, so they
//! can't disagree; the renderer builds only the entries inside the viewport.

#[allow(clippy::wildcard_imports)]
use super::*;

/// One row of the flat list.
pub(super) enum Entry {
    /// A tree node (a compact chain is one row, identified by its LAST folder). The chain
    /// nodes carry no children — rows never read them.
    Node { chain: Vec<FsNode>, depth: usize, filtering: bool },
    /// A row inside an expandable file (or its "Loading…" placeholder).
    File(Box<virt::RowP>),
}

impl Entry {
    /// The node id of a node row.
    pub(super) fn node_id(&self) -> Option<u64> {
        match self {
            Entry::Node { chain, .. } => chain.last().map(|n| n.id),
            Entry::File(_) => None,
        }
    }

    /// The row's identity: the key it keeps while rows shift around it.
    pub(super) fn key(&self) -> pebbles_core::Key {
        match self {
            Entry::Node { chain, filtering, .. } => node::row_key(chain, *filtering).into(),
            Entry::File(p) => virt::file_row_key(p).into(),
        }
    }

    /// The row's widget — its own memoised component, keyed by identity, so hover,
    /// selection and focus re-render one row only.
    pub(super) fn widget(&self, explorer: &FileExplorer) -> AnyWidget {
        match self {
            Entry::Node { chain, depth, filtering } => {
                node::row_widget(explorer, chain.clone(), *depth, *filtering)
            }
            Entry::File(p) => virt::file_row_widget(p),
        }
    }
}

/// `n` without its children (what a row needs to render).
fn shallow(n: &FsNode) -> FsNode {
    FsNode {
        id: n.id,
        name: n.name.clone(),
        kind: n.kind,
        children: Vec::new(),
        loaded: n.loaded,
        icon: n.icon,
        color: n.color,
    }
}

impl FileExplorer {
    /// The visible entries in display order (folders expanded, the filter and compact
    /// folders applied). `file_rows`: include the app's rows inside expandable files
    /// (rendering and reveal need them; keyboard navigation does not).
    pub(super) fn flatten(&self, file_rows: bool) -> Vec<Entry> {
        struct Cx<'a> {
            ex: &'a FileExplorer,
            q: String,
            expanded: HashSet<u64>,
            renaming: Option<u64>,
            file_rows: bool,
            compact: bool,
            item_fn: Option<items::ItemFn>,
        }
        impl Cx<'_> {
            /// The folder item a folder is, if any. Paths are carried down the walk: asking the
            /// explorer by id would search the whole tree per row.
            fn item(&self, n: &FsNode, path: Option<&Path>) -> Option<FolderItem> {
                if n.kind != FsKind::Folder {
                    return None;
                }
                (self.item_fn.as_ref()?)(path?)
            }
        }
        fn go(
            cx: &Cx<'_>,
            nodes: &[FsNode],
            depth: usize,
            anc: bool,
            dir: Option<&Path>,
            out: &mut Vec<Entry>,
        ) {
            let filtering = !cx.q.is_empty();
            for n in nodes {
                if !filter_keeps(n, &cx.q, anc) {
                    continue;
                }
                // Compact folders: the chain is ONE row (its last folder).
                let mut last_path = dir.map(|d| d.join(&n.name));
                let item = cx.item(n, last_path.as_deref());
                let mut chain = vec![n];
                if cx.compact && !filtering && n.kind == FsKind::Folder && item.is_none() {
                    loop {
                        let last = *chain.last().expect("non-empty");
                        if !last.loaded || last.children.len() != 1 || last.children[0].kind != FsKind::Folder
                        {
                            break;
                        }
                        let next = &last.children[0];
                        let next_path = last_path.as_ref().map(|p| p.join(&next.name));
                        // A folder item ends a chain (it stays its own row).
                        if cx.item(next, next_path.as_deref()).is_some() {
                            break;
                        }
                        chain.push(next);
                        last_path = next_path;
                    }
                }
                let last = *chain.last().expect("non-empty");
                let id = last.id;
                let open = filtering || chain.iter().all(|c| cx.expanded.contains(&c.id));
                let renaming = cx.renaming == Some(id);
                out.push(Entry::Node {
                    chain: chain.iter().map(|c| shallow(c)).collect::<Vec<_>>(),
                    depth,
                    filtering,
                });
                let is_folder = last.kind == FsKind::Folder && item.is_none();
                if cx.file_rows && !is_folder && open && !renaming && !filtering {
                    // A folder item's rows are its main file's.
                    let path = item.as_ref().map(|it| it.open.clone()).or_else(|| last_path.clone());
                    if let Some(path) = path
                        && cx.ex.is_expandable_file(&path)
                    {
                        virt::push_file_entries(cx.ex, path, depth + 1, out);
                    }
                }
                if is_folder && open && !renaming {
                    go(
                        cx,
                        &last.children,
                        depth + 1,
                        anc || name_matches(last, &cx.q),
                        last_path.as_deref(),
                        out,
                    );
                }
            }
        }
        let cx = Cx {
            ex: self,
            q: self.filter.get().trim().to_lowercase(),
            expanded: self.expanded.get(),
            renaming: self.renaming.get(),
            file_rows,
            compact: self.compact.get(),
            item_fn: self.item_fn.get(),
        };
        let root = self.fs_root.get();
        let mut out = Vec::new();
        self.tree.with(|t| go(&cx, &t.root, 0, false, root.as_deref(), &mut out));
        out
    }
}
