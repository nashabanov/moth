use moth_core::lifecycle::ProfileRef;
use moth_tui::Selection;
use uuid::Uuid;
#[test]
fn selection_survives_filtering_but_requires_reselection_after_an_edit() {
    let a = ProfileRef {
        id: Uuid::from_u128(1),
        revision: 1,
    };
    let b = ProfileRef {
        id: Uuid::from_u128(2),
        revision: 1,
    };
    let mut list = Selection::default();
    list.refresh(vec![("home".into(), a), ("office".into(), b)]);
    assert_eq!(list.selected().unwrap().1, a);
    list.filter("fi".into());
    assert_eq!(list.selected().unwrap().1, b);
    list.refresh(vec![
        ("home".into(), a),
        ("office".into(), ProfileRef { revision: 2, ..b }),
    ]);
    assert!(list.selected().is_none());
    list.navigate(1);
    assert_eq!(list.selected().unwrap().1.revision, 2);
}
