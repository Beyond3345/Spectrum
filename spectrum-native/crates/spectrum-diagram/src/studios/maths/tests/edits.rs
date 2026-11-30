//! The group edits 2.8 made (`tests/fixtures/vectors-edits.json`, from its own code): a selection
//! moved, turned, mirrored and restyled, a line's equation changed, things removed and copied, and
//! what a marquee takes; each model after, JSON for JSON.

use crate::format::js_json;
use crate::studios::kit::P;
use crate::studios::maths::edit::{copy_ids, remove_ids, set_equation};
use crate::studios::maths::group::{ids_inside, mirror_ids, move_ids, restyle_ids, turn_ids};
use crate::studios::maths::model::VectorModel;
use serde_json::{Value, json};

fn ids(value: &Value) -> Vec<String> {
    serde_json::from_value(value.clone()).unwrap()
}

#[test]
fn every_edit_2_8_made_leaves_the_same_model() {
    let cases: Vec<Value> = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/vectors-edits.json"
    ))
    .unwrap();
    assert!(cases.len() > 100, "{} edits", cases.len());
    for case in &cases {
        let (name, args) = (case["name"].as_str().unwrap(), &case["args"]);
        let mut model = case["before"].clone();
        let number = |v: &Value| v.as_f64().unwrap();
        let after = match case["op"].as_str().unwrap() {
            "move" => {
                let by = P::new(number(&args[1]["x"]), number(&args[1]["y"]));
                move_ids(&mut model, &ids(&args[0]), by);
                model
            }
            "turn" => {
                turn_ids(&mut model, &ids(&args[0]), number(&args[1]));
                model
            }
            "mirror" => {
                let axis = args[1].as_str().unwrap().chars().next().unwrap();
                mirror_ids(&mut model, &ids(&args[0]), axis);
                model
            }
            "restyle" => {
                let value = Some(&args[2]).filter(|v| !v.is_null());
                restyle_ids(&mut model, &ids(&args[0]), args[1].as_str().unwrap(), value);
                model
            }
            "remove" => {
                remove_ids(&mut model, &ids(&args[0]));
                model
            }
            "copy" => copy_ids(&model, &ids(&args[0])).unwrap(),
            "equation" => {
                let (id, key) = (args[0].as_str().unwrap(), args[1].as_str().unwrap());
                assert!(
                    set_equation(&mut model, id, key, number(&args[2])),
                    "{name}"
                );
                model
            }
            "inside" => {
                let read = VectorModel::read(&model).unwrap();
                let corner = |x: &str, y: &str| P::new(number(&args[1][x]), number(&args[1][y]));
                let inside = ids_inside(
                    &read,
                    args[0].as_str().unwrap(),
                    (corner("minX", "minY"), corner("maxX", "maxY")),
                    &read.resolve(),
                );
                json!(inside)
            }
            op => panic!("{name}: an edit called {op}"),
        };
        assert_eq!(js_json(&after), js_json(&case["after"]), "{name}");
    }
}
