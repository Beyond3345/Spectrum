//! The edits 2.8 made (`tests/fixtures/structures-edits.json`, from its own code): the rail's
//! tools, a selection moved, turned, mirrored, restyled, removed, copied and pasted, a joint
//! dropped on another or on a member, and the drawing's units changed; each model after, JSON for
//! JSON. 2.8 numbers its new ids from a counter that lasts the session, so new ids are compared by
//! where they first appear.

use crate::format::js_json;
use crate::studios::kit::P;
use crate::studios::structures::edit::{
    centre_of, connect, convert_units, copy_ids, fit_loads, in_box, list, mirror, move_by,
    paste_into, place_tool, remove_ids, restyle_ids, settle_node, snap_on_member, split_member,
    text, turn,
};
use crate::studios::structures::model::Model;
use serde_json::{Value, json};
use std::collections::HashSet;

fn ids(value: &Value) -> Vec<String> {
    serde_json::from_value(value.clone()).unwrap()
}

fn pt(value: &Value) -> P {
    P::new(value["x"].as_f64().unwrap(), value["y"].as_f64().unwrap())
}

/// The result as JSON, each id the model didn't have before written as the order it appears in.
fn canon(before: &Value, after: &Value) -> String {
    let had: HashSet<&str> = list(before, "nodes")
        .iter()
        .chain(list(before, "parts"))
        .map(|v| text(v, "id"))
        .collect();
    let model = if after.get("model").is_some() {
        &after["model"]
    } else {
        after
    };
    let mut json = js_json(after);
    let new = list(model, "nodes")
        .iter()
        .chain(list(model, "parts"))
        .map(|v| text(v, "id"))
        .filter(|id| !had.contains(id));
    for (n, id) in new.enumerate() {
        json = json.replace(&format!("\"{id}\""), &format!("\"@{n}\""));
    }
    json
}

#[test]
#[allow(clippy::too_many_lines, reason = "a case for each of 2.8's edits")]
fn every_edit_2_8_made_leaves_the_same_model() {
    let cases: Vec<Value> = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/structures-edits.json"
    ))
    .unwrap();
    assert!(cases.len() > 500, "{} edits", cases.len());
    let mut wrong = Vec::new();
    for case in &cases {
        let (name, args, model) = (
            case["name"].as_str().unwrap(),
            &case["args"],
            &case["before"],
        );
        let number = |v: &Value| v.as_f64().unwrap();
        let made = |made: Option<(Value, String)>| match made {
            Some((model, id)) => json!({ "model": model, "id": id }),
            None => Value::Null,
        };
        let after = match case["op"].as_str().unwrap() {
            "move" => move_by(model, &ids(&args[0]), pt(&args[1])),
            "turn" => turn(model, &ids(&args[0]), number(&args[1])),
            "mirror" => {
                let axis = args[1].as_str().unwrap().chars().next().unwrap();
                mirror(model, &ids(&args[0]), axis)
            }
            "restyle" => {
                let value = Some(&args[2]).filter(|v| !v.is_null());
                restyle_ids(model, &ids(&args[0]), args[1].as_str().unwrap(), value)
            }
            "remove" => remove_ids(model, &ids(&args[0])),
            "copy" => copy_ids(model, &ids(&args[0])),
            "paste" => {
                let (model, pasted) = paste_into(model, &args[0], pt(&args[1]));
                json!({ "model": model, "ids": pasted })
            }
            "centre" => {
                let c = centre_of(model, &ids(&args[0]));
                json!({ "x": c.x, "y": c.y })
            }
            "inside" => {
                let corner = |x: &str, y: &str| P::new(number(&args[0][x]), number(&args[0][y]));
                json!(in_box(
                    model,
                    corner("minX", "minY"),
                    corner("maxX", "maxY")
                ))
            }
            "units" => convert_units(model, args[0].as_str().unwrap(), args[1].as_str().unwrap()),
            "fit" => fit_loads(model),
            "split" => split_member(
                model,
                args[0].as_str().unwrap(),
                number(&args[1]),
                args[2].as_str().unwrap(),
            ),
            "settle" => settle_node(model, args[0].as_str().unwrap(), number(&args[1])),
            "place" => made(place_tool(
                model,
                args[0].as_str().unwrap(),
                pt(&args[1]),
                number(&args[2]),
            )),
            "connect" => made(connect(
                model,
                args[0].as_str().unwrap(),
                pt(&args[1]),
                pt(&args[2]),
                number(&args[3]),
            )),
            "snap" => {
                let p = snap_on_member(
                    &Model::read(model),
                    pt(&args[0]),
                    number(&args[1]),
                    number(&args[2]),
                );
                json!({ "x": p.x, "y": p.y })
            }
            op => panic!("{name}: an edit called {op}"),
        };
        let (ours, theirs) = (canon(model, &after), canon(model, &case["after"]));
        if ours != theirs {
            wrong.push(format!("── {name}\n   {ours}\n   {theirs}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {} differ:\n{}",
        wrong.len(),
        cases.len(),
        wrong.iter().take(6).cloned().collect::<Vec<_>>().join("\n")
    );
}
