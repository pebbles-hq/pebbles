//! Accessibility semantics tree (checklist 1.1): interactive widgets annotate their
//! subtree, and `RenderTree::semantics_tree()` yields a flat list of nodes (role,
//! label, state, window-space bounds) that the shell maps onto AccessKit. Verified
//! headlessly — no screen reader or platform needed to prove the tree is correct.

use pebbles_core::{IntoWidget, Ui, component};
use pebbles_foundation::{Alignment, MainAxisSize, Rect, Size, palette};
use pebbles_render::{SemanticsRole, TextEnv};
use pebbles_testing::draw_frame as frame;
use pebbles_widgets::components::{TabsVariant, list_tile, progress, tabs};
use pebbles_widgets::{
    ListView, OverlayHost, SizedBox, Transform, View, block_semantics, button, checkbox, column, container,
    exclude_semantics, merge_semantics, select, semantics, slider, stack, switch, text, text_field,
};

fn root() -> impl IntoWidget {
    column(vec![
        button("Save").into_widget(),
        checkbox(true).label("Accept terms").into_widget(),
        switch(false).label("Notifications").into_widget(),
        text_field().label("Email").into_widget(),
        // Slider + Select carry their own semantics nodes now (checklist 1.1).
        slider(200.0).label("Volume").into_widget(),
        select(["Apple", "Banana"]).value(1).into_widget(),
    ])
    .cross_axis_alignment(pebbles_foundation::CrossAxisAlignment::Start)
}

#[test]
fn interactive_widgets_populate_the_semantics_tree() {
    pebbles_widgets::overlay::init();
    pebbles_core::focus::init();

    let mut ui = Ui::new();
    let mut env = TextEnv::new();
    ui.mount_root(View::new(palette::WHITE, component(root)).into_widget());
    ui.layout(&mut env, Size::new(400.0, 400.0));

    let tree = ui.render_tree().semantics_tree();

    // Every interactive widget contributed a node with the right role + label.
    let by_role = |r: SemanticsRole| tree.iter().find(|n| n.props.role == r);

    let btn = by_role(SemanticsRole::Button).expect("button node");
    assert_eq!(btn.props.label, "Save");
    assert!(!btn.props.disabled);

    let cb = by_role(SemanticsRole::Checkbox).expect("checkbox node");
    assert_eq!(cb.props.label, "Accept terms");
    assert_eq!(cb.props.checked, Some(true));

    let sw = by_role(SemanticsRole::Switch).expect("switch node");
    assert_eq!(sw.props.label, "Notifications");
    assert_eq!(sw.props.checked, Some(false));

    let tf = by_role(SemanticsRole::TextInput).expect("text input node");
    assert_eq!(tf.props.label, "Email");

    let sl = by_role(SemanticsRole::Slider).expect("slider node");
    assert_eq!(sl.props.label, "Volume");
    assert_eq!(sl.props.value.as_deref(), Some("50"), "default single thumb at the domain midpoint");

    let combo = by_role(SemanticsRole::ComboBox).expect("select combo box node");
    assert_eq!(combo.props.label, "Banana", "the selected option's label is the name");
    assert_eq!(combo.props.value.as_deref(), Some("Banana"));

    // Nodes carry real window-space bounds (laid out, non-empty, stacked vertically).
    assert!(btn.bounds.width() > 0.0 && btn.bounds.height() > 0.0, "button has bounds");
    assert!(cb.bounds.y0 > btn.bounds.y0, "checkbox is below the button in the column");
}

// --- C7: long-tail roles ---------------------------------------------------

fn long_tail_roles() -> impl IntoWidget {
    use SemanticsRole::*;
    column(vec![
        semantics(MenuItem, "Copy", text("Copy")).into_widget(),
        semantics(Menu, "menu", text("m")).into_widget(),
        semantics(Dialog, "Settings", text("d")).into_widget(),
        semantics(Alert, "Saved", text("a")).into_widget(),
        semantics(List, "items", text("l")).into_widget(),
        semantics(ListItem, "row 1", text("li")).into_widget(),
    ])
}

#[test]
fn long_tail_roles_reach_the_tree() {
    pebbles_widgets::overlay::init();
    pebbles_core::focus::init();

    let mut ui = Ui::new();
    let mut env = TextEnv::new();
    ui.mount_root(View::new(palette::WHITE, component(long_tail_roles)).into_widget());
    ui.layout(&mut env, Size::new(400.0, 400.0));

    let tree = ui.render_tree().semantics_tree();
    let has =
        |r: SemanticsRole, label: &str| tree.iter().any(|n| n.props.role == r && n.props.label == label);
    assert!(has(SemanticsRole::MenuItem, "Copy"));
    assert!(has(SemanticsRole::Menu, "menu"));
    assert!(has(SemanticsRole::Dialog, "Settings"));
    assert!(has(SemanticsRole::Alert, "Saved"));
    assert!(has(SemanticsRole::List, "items"));
    assert!(has(SemanticsRole::ListItem, "row 1"));
}

fn progress_root() -> impl IntoWidget {
    progress(0.5, 200.0)
}

#[test]
fn progress_reports_a_progressbar_with_percent() {
    pebbles_widgets::overlay::init();
    pebbles_core::focus::init();

    let mut ui = Ui::new();
    let mut env = TextEnv::new();
    ui.mount_root(View::new(palette::WHITE, component(progress_root)).into_widget());
    ui.layout(&mut env, Size::new(300.0, 100.0));

    let tree = ui.render_tree().semantics_tree();
    let pb = tree.iter().find(|n| n.props.role == SemanticsRole::ProgressBar).expect("progressbar node");
    assert_eq!(pb.props.value.as_deref(), Some("50%"));
}

fn tabs_root() -> impl IntoWidget {
    tabs(0)
        .tab("Account", text("acct"), || {})
        .tab("Password", text("pw"), || {})
        .variant(TabsVariant::Underline)
}

#[test]
fn tabs_report_tablist_and_the_selected_tab() {
    pebbles_widgets::overlay::init();
    pebbles_core::focus::init();

    let mut ui = Ui::new();
    let mut env = TextEnv::new();
    ui.mount_root(View::new(palette::WHITE, component(tabs_root)).into_widget());
    ui.layout(&mut env, Size::new(400.0, 200.0));

    let tree = ui.render_tree().semantics_tree();
    assert!(tree.iter().any(|n| n.props.role == SemanticsRole::TabList), "tablist present");
    let tab_nodes: Vec<_> = tree.iter().filter(|n| n.props.role == SemanticsRole::Tab).collect();
    assert_eq!(tab_nodes.len(), 2, "two tab nodes");
    let account = tab_nodes.iter().find(|n| n.props.label == "Account").expect("Account tab");
    assert_eq!(account.props.value.as_deref(), Some("selected"), "selected tab carries the flag");
    let password = tab_nodes.iter().find(|n| n.props.label == "Password").expect("Password tab");
    assert_eq!(password.props.value, None, "unselected tab has no value");
}

fn list_root() -> impl IntoWidget {
    container().height(300.0).child(ListView::builder(3, 44.0, |i| list_tile(format!("Item {i}"))))
}

#[test]
fn list_view_reports_a_list_of_listitems() {
    pebbles_widgets::overlay::init();
    pebbles_core::focus::init();

    let mut ui = Ui::new();
    let mut env = TextEnv::new();
    ui.mount_root(View::new(palette::WHITE, component(list_root)).into_widget());
    ui.layout(&mut env, Size::new(400.0, 400.0));

    let tree = ui.render_tree().semantics_tree();
    assert!(tree.iter().any(|n| n.props.role == SemanticsRole::List), "list container present");
    let items: Vec<_> = tree.iter().filter(|n| n.props.role == SemanticsRole::ListItem).collect();
    assert!(items.len() >= 3, "each visible non-interactive tile is a ListItem (got {})", items.len());
    assert!(items.iter().any(|n| n.props.label == "Item 0"), "tile title is the ListItem label");
}

fn named_list() -> impl IntoWidget {
    semantics(
        SemanticsRole::Group,
        "Cards",
        ListView::builder(100, 20.0, |i| text(format!("row {i}")).into_widget()),
    )
}

/// A list has no name of its own; the group it fills gives it one (it used to erase the group's instead).
#[test]
fn a_list_takes_the_name_of_the_group_it_fills() {
    let mut h = pebbles_testing::Harness::new().window(200.0, 200.0);
    h.mount(named_list);
    h.draw();
    let named: Vec<_> = h.semantics_tree().into_iter().filter(|n| n.props.label == "Cards").collect();
    assert_eq!(named.len(), 1);
    assert_eq!(named[0].props.role, SemanticsRole::List);
}

fn locked_button() -> impl IntoWidget {
    button("Locked").disabled(true)
}

#[test]
fn disabled_state_is_reported() {
    pebbles_widgets::overlay::init();
    pebbles_core::focus::init();

    let mut ui = Ui::new();
    let mut env = TextEnv::new();
    ui.mount_root(View::new(palette::WHITE, component(locked_button)).into_widget());
    ui.layout(&mut env, Size::new(200.0, 100.0));

    let tree = ui.render_tree().semantics_tree();
    let btn = tree.iter().find(|n| n.props.role == SemanticsRole::Button).expect("button");
    assert_eq!(btn.props.label, "Locked");
    assert!(btn.props.disabled, "a disabled button reports disabled to a11y");
}

// --- Semantics combinators: Merge / Exclude / Block -------------------------

#[test]
fn exclude_semantics_hides_its_subtree() {
    pebbles_widgets::overlay::init();
    pebbles_core::focus::init();
    let mut ui = Ui::new();
    let mut env = TextEnv::new();
    ui.mount_root(
        View::new(
            palette::WHITE,
            component(|| {
                column(vec![exclude_semantics(button("Hidden")).into_widget(), button("Shown").into_widget()])
                    .cross_axis_alignment(pebbles_foundation::CrossAxisAlignment::Start)
            }),
        )
        .into_widget(),
    );
    ui.layout(&mut env, Size::new(400.0, 200.0));

    let tree = ui.render_tree().semantics_tree();
    assert!(tree.iter().any(|n| n.props.label == "Shown"), "the sibling is still announced");
    assert!(!tree.iter().any(|n| n.props.label == "Hidden"), "the excluded subtree is gone");
}

#[test]
fn merge_semantics_collapses_to_one_group_node() {
    pebbles_widgets::overlay::init();
    pebbles_core::focus::init();
    let mut ui = Ui::new();
    let mut env = TextEnv::new();
    ui.mount_root(
        View::new(
            palette::WHITE,
            component(|| {
                merge_semantics(
                    column(vec![button("First").into_widget(), button("Second").into_widget()])
                        .cross_axis_alignment(pebbles_foundation::CrossAxisAlignment::Start),
                )
            }),
        )
        .into_widget(),
    );
    ui.layout(&mut env, Size::new(400.0, 200.0));

    let tree = ui.render_tree().semantics_tree();
    let groups: Vec<_> = tree.iter().filter(|n| n.props.role == SemanticsRole::Group).collect();
    assert_eq!(groups.len(), 1, "the subtree merged into one node");
    assert!(
        groups[0].props.label.contains("First") && groups[0].props.label.contains("Second"),
        "both labels are joined: {:?}",
        groups[0].props.label
    );
    assert!(
        !tree.iter().any(|n| n.props.role == SemanticsRole::Button),
        "the individual buttons no longer appear"
    );
}

#[test]
fn block_semantics_drops_the_lower_layers() {
    pebbles_widgets::overlay::init();
    pebbles_core::focus::init();
    let mut ui = Ui::new();
    let mut env = TextEnv::new();
    ui.mount_root(
        View::new(
            palette::WHITE,
            component(|| {
                // A behind layer, then a barrier on top (like a modal over its scrim).
                stack(vec![button("Behind").into_widget(), block_semantics(button("Front")).into_widget()])
            }),
        )
        .into_widget(),
    );
    ui.layout(&mut env, Size::new(400.0, 200.0));

    let tree = ui.render_tree().semantics_tree();
    assert!(tree.iter().any(|n| n.props.label == "Front"), "the barrier's own content is announced");
    assert!(!tree.iter().any(|n| n.props.label == "Behind"), "the layer below is blocked");
}

#[test]
fn an_open_modal_blocks_the_page_semantics_behind_it() {
    pebbles_widgets::overlay::init();
    pebbles_widgets::dialog::init();
    pebbles_core::focus::init();
    let mut ui = Ui::new();
    let mut env = TextEnv::new();
    let win = Size::new(400.0, 400.0);
    ui.mount_root(
        View::new(palette::WHITE, component(|| OverlayHost::wrap(button("Behind Modal")))).into_widget(),
    );
    ui.layout(&mut env, win);
    // No modal yet: the page button is announced.
    let tree = ui.render_tree().semantics_tree();
    assert!(tree.iter().any(|n| n.props.label == "Behind Modal"), "page button announced when no modal");

    // Open a modal dialog over the page.
    pebbles_widgets::dialog(button("Inside Modal")).open();
    frame(&mut ui, &mut env, win);
    let tree = ui.render_tree().semantics_tree();
    assert!(
        !tree.iter().any(|n| n.props.label == "Behind Modal"),
        "the page behind an open modal is a11y-blocked so a screen reader can't walk it"
    );
    assert!(tree.iter().any(|n| n.props.role == SemanticsRole::Dialog), "the modal itself is announced");
    assert!(tree.iter().any(|n| n.props.label == "Inside Modal"), "the modal's own content is announced");
}

// --- bounds under ancestor transforms ---------------------------------------

fn transformed() -> impl IntoWidget {
    // A 100x40 area scaled 2x about its top-left, then shifted: it paints at (30, 20)..(230, 100).
    let button = semantics(SemanticsRole::Button, "Scaled", SizedBox::new(Some(100.0), Some(40.0), None));
    let merged = merge_semantics(semantics(
        SemanticsRole::Label,
        "Merged",
        SizedBox::new(Some(100.0), Some(40.0), None),
    ));
    let inner = column(vec![button.into_widget(), merged.into_widget()])
        .main_axis_size(MainAxisSize::Min)
        .cross_axis_alignment(pebbles_foundation::CrossAxisAlignment::Start);
    column(vec![
        Transform::translate(30.0, 20.0, Transform::scale(2.0, inner).alignment(Alignment::TOP_LEFT))
            .alignment(Alignment::TOP_LEFT)
            .into_widget(),
    ])
    .cross_axis_alignment(pebbles_foundation::CrossAxisAlignment::Start)
}

#[test]
fn bounds_include_ancestor_transforms() {
    let mut ui = Ui::new();
    let mut env = TextEnv::new();
    ui.mount_root(View::new(palette::WHITE, component(transformed)).into_widget());
    ui.layout(&mut env, Size::new(600.0, 400.0));

    let tree = ui.render_tree().semantics_tree();
    let bounds = |label: &str| tree.iter().find(|n| n.props.label == label).expect(label).bounds;
    assert_eq!(bounds("Scaled"), Rect::new(30.0, 20.0, 230.0, 100.0));
    assert_eq!(bounds("Merged"), Rect::new(30.0, 100.0, 230.0, 180.0));
}
