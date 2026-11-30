//! The model: 2.8's JSON byte for byte, the values a field takes, the form's table of regions and
//! the inspector's rows.

use super::super::Values;
use super::super::model::{SHADES, fields, set_field};
use crate::format::js_json;
use crate::studio::{FieldKind, FieldValue};
use crate::studios::kit::P;
use serde_json::json;

fn values(more: &serde_json::Value) -> Values {
    Values::default().with(more)
}

#[test]
fn the_values_are_2_8s_json_byte_for_byte() {
    assert_eq!(
        serde_json::to_string(&Values::default()).unwrap(),
        concat!(
            r#"{"sets":"2","a":"$A$","b":"$B$","c":"$C$","universe":true,"u":"$U$","#,
            r#""shade":"black!20","shade1":false,"text1":"","shade2":false,"text2":"","#,
            r#""shade4":false,"text4":"","shade3":true,"text3":"","shade5":false,"text5":"","#,
            r#""shade6":false,"text6":"","shade7":false,"text7":"","shade0":false,"text0":""}"#
        )
    );
    assert_eq!(
        js_json(&Values::default().model()),
        concat!(
            r#"{"preset":"venn","values":{"sets":"2","a":"$A$","b":"$B$","c":"$C$","universe":true,"#,
            r#""u":"$U$","shade":"black!20","shade1":false,"text1":"","shade2":false,"text2":"","#,
            r#""shade4":false,"text4":"","shade3":true,"text3":"","shade5":false,"text5":"","#,
            r#""shade6":false,"text6":"","shade7":false,"text7":"","shade0":false,"text0":""}}"#
        )
    );
    assert_eq!(
        Values::of_model(&Values::default().model()),
        Values::default()
    );
}

#[test]
fn a_model_keeps_only_the_values_its_fields_take() {
    let values = Values::of_model(&json!({
        "preset": "venn",
        "values": {
            "sets": "4", "a": 7, "b": "B", "universe": "yes", "u": "$V$", "shade": "teal",
            "shade1": true, "text1": "x", "shade2": "on", "text2": "", "text9": "?"
        }
    }));
    assert_eq!(values.sets, "2", "a set count it doesn't offer");
    assert_eq!(values.a, "$A$", "a name that isn't text");
    assert_eq!(values.b, "B");
    assert!(
        values.universe,
        "a switch that isn't a bool keeps the preset's"
    );
    assert_eq!(values.u, "$V$");
    assert_eq!(
        values.shade, "black!20",
        "a shading that isn't one it writes"
    );
    assert!(
        values.shade1 && !values.shade2,
        "a switch that isn't a bool"
    );
    assert_eq!(values.text1, "x");
}

#[test]
fn the_regions_are_named_by_their_sets_names() {
    let bare = |tex: &str| tex.replace('$', "");
    let rows = |values: &Values| values.regions(bare);
    assert_eq!(
        rows(&Values::default()),
        vec![
            (1, "A only".to_owned()),
            (2, "B only".to_owned()),
            (3, "A and B".to_owned()),
            (0, "Outside every set".to_owned()),
        ],
        "two sets: four rows"
    );
    let three = values(&json!({
        "sets": "3", "universe": false, "a": "Physics", "b": "", "c": "Biology"
    }));
    assert_eq!(
        rows(&three)
            .iter()
            .map(|(_, name)| name.as_str())
            .collect::<Vec<_>>(),
        [
            "Physics only",
            "B only",
            "Biology only",
            "Physics and B only",
            "Physics and Biology only",
            "B and Biology only",
            "Physics, B and Biology",
        ],
        "three sets, no universal set: seven rows, an empty name its letter"
    );
}

#[test]
fn the_fields_are_the_ones_the_drawing_has() {
    let ids =
        |values: &Values| -> Vec<String> { fields(values).into_iter().map(|f| f.id).collect() };
    let two = values(&json!({ "universe": false }));
    let shown = ids(&two);
    assert_eq!(
        shown,
        [
            "sets", "a", "b", "universe", "shade", "shade1", "text1", "shade2", "text2", "shade3",
            "text3"
        ],
        "two sets hide the third set's fields and the outside"
    );
    assert!(
        !shown.iter().any(|id| id.ends_with('c')
            || ["4", "5", "6", "7", "0"]
                .iter()
                .any(|digit| id.contains(digit))
            || id == "u"),
        "no third set, no outside, no universal set's name"
    );
    let all = fields(&values(&json!({ "sets": "3" })));
    assert_eq!(all.len(), 23, "three sets and the frame show them all");
    let label = |id: &str| {
        all.iter()
            .find(|field| field.id == id)
            .map(|field| field.label.clone())
            .unwrap_or_default()
    };
    assert_eq!(label("shade3"), "Shade A and B only");
    assert_eq!(label("text7"), "Count or text in A, B and C");
    assert_eq!(label("text0"), "Count or text in outside every set");
    let sets = &all[0];
    assert_eq!(
        sets.kind,
        FieldKind::Choice(vec![
            ("2".to_owned(), "Two".to_owned()),
            ("3".to_owned(), "Three".to_owned())
        ])
    );
    assert_eq!(sets.value, FieldValue::Text("3".into()));
    let shading = all.iter().find(|field| field.id == "shade").unwrap();
    assert_eq!(
        shading.kind,
        FieldKind::Choice(
            SHADES
                .iter()
                .map(|(value, name)| ((*value).to_owned(), (*name).to_owned()))
                .collect()
        )
    );
    let universe = all.iter().find(|field| field.id == "universe").unwrap();
    assert_eq!(universe.value, FieldValue::On(true));
}

#[test]
fn a_field_only_takes_what_it_offers() {
    let mut values = Values::default();
    assert!(set_field(
        &mut values,
        "sets",
        &FieldValue::Text("3".into())
    ));
    assert_eq!(values.sets, "3");
    assert!(!set_field(
        &mut values,
        "sets",
        &FieldValue::Text("4".into())
    ));
    assert!(!set_field(&mut values, "sets", &FieldValue::On(true)));
    assert!(set_field(
        &mut values,
        "shade",
        &FieldValue::Text("blue!25".into())
    ));
    assert_eq!(values.shade, "blue!25");
    assert!(!set_field(
        &mut values,
        "shade",
        &FieldValue::Text("teal".into())
    ));
    assert!(set_field(&mut values, "shade3", &FieldValue::On(false)));
    assert!(!values.shaded(3));
    assert!(set_field(
        &mut values,
        "text0",
        &FieldValue::Text("7".into())
    ));
    assert_eq!(values.text(0), "7");
    assert!(!set_field(&mut values, "shade8", &FieldValue::On(true)));
    assert!(!set_field(
        &mut values,
        "text",
        &FieldValue::Text("x".into())
    ));
    assert!(!set_field(&mut values, "a", &FieldValue::On(true)));
}

#[test]
fn a_click_lands_in_the_region_it_is_drawn_in() {
    let two = Values::default();
    assert_eq!(super::super::region_at(&two, P::new(-1.5, 0.)), Some(1));
    assert_eq!(super::super::region_at(&two, P::new(0., 0.)), Some(3));
    assert_eq!(super::super::region_at(&two, P::new(1.5, 0.)), Some(2));
    assert_eq!(
        super::super::region_at(&two, P::new(2.5, 1.5)),
        Some(0),
        "outside every set, inside the frame"
    );
    assert_eq!(
        super::super::region_at(&two, P::new(0., 3.5)),
        None,
        "outside the frame"
    );
    let plain = values(&json!({ "universe": false }));
    assert_eq!(super::super::region_at(&plain, P::new(2.5, 1.5)), None);
    let three = values(&json!({ "sets": "3" }));
    assert_eq!(super::super::region_at(&three, P::new(0., 0.)), Some(7));
    assert_eq!(
        super::super::region_at(&two, P::new(0., -1.9)),
        Some(0),
        "a two-set drawing has no third set's region: that point is outside"
    );
    assert_eq!(
        super::super::region_at(&plain, P::new(0., -1.9)),
        None,
        "and without the frame the outside isn't drawn either"
    );
    assert_eq!(
        super::super::region_at(&three, P::new(0., -1.9)),
        Some(4),
        "three sets: the third set's own region"
    );
}

#[test]
fn clicking_a_region_shades_it_and_clicking_it_again_lifts_it() {
    let mut values = Values::default();
    assert_eq!(
        super::super::toggle_region_at(&mut values, P::new(0., 0.)),
        Some(3)
    );
    assert!(
        !values.shaded(3),
        "the lens starts shaded, so a click lifts it"
    );
    assert_eq!(
        super::super::toggle_region_at(&mut values, P::new(0., 0.)),
        Some(3)
    );
    assert!(values.shaded(3));
    assert_eq!(
        super::super::toggle_region_at(&mut values, P::new(0., 9.)),
        None,
        "outside the frame nothing changes"
    );
    assert!(!values.shaded(1));
}
