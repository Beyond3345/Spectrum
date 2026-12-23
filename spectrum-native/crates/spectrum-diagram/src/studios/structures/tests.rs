//! The structures 2.8 solved and wrote (`tests/fixtures/structures.json`, from its own code
//! through `tests/fixtures/dump/structures.ts`), solved and written again: the TikZ byte for
//! byte, the status word for word, the reactions and member forces to the solver's own precision.

mod edits;
mod frame;

use super::code::structure_code;
use super::draw::{build_scene, read_style};
use super::model::Model;
use super::solve::{Status, displacement_at, forces_at, solve};
use serde_json::Value;

fn cases() -> Vec<Value> {
    serde_json::from_str(include_str!("../../../tests/fixtures/structures.json")).unwrap()
}

fn close(actual: f64, expected: &Value, scale: f64, what: &str) {
    let Some(expected) = expected.as_f64() else {
        assert!(
            !actual.is_finite(),
            "{what}: 2.8 has no number, got {actual}"
        );
        return;
    };
    assert!(
        (actual - expected).abs() <= 1e-7 * scale.max(expected.abs()).max(1e-9),
        "{what}: expected {expected}, got {actual}"
    );
}

#[test]
fn every_case_2_8_wrote_is_written_the_same() {
    let cases = cases();
    assert!(cases.len() > 500, "{} cases", cases.len());
    let mut wrong = Vec::new();
    for case in &cases {
        let name = case["name"].as_str().unwrap();
        let code = structure_code(&case["model"], case["style"].as_object().unwrap());
        let list =
            |key: &str| -> Vec<String> { serde_json::from_value(case[key].clone()).unwrap() };
        if code.body != case["body"].as_str().unwrap()
            || code.packages != list("packages")
            || code.libraries != list("libraries")
        {
            // the first line that differs says enough
            let theirs = case["body"].as_str().unwrap();
            let (ours, theirs) = code
                .body
                .lines()
                .zip(theirs.lines())
                .find(|(a, b)| a != b)
                .unwrap_or(("(a line more or less)", ""));
            wrong.push(format!(
                "── {name} {:?} / {:?}\n   {ours}\n   {theirs}",
                code.packages,
                list("packages")
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {} differ:\n{}",
        wrong.len(),
        cases.len(),
        wrong.join("\n")
    );
}

#[test]
fn every_case_2_8_solved_is_solved_the_same() {
    for case in &cases() {
        let name = case["name"].as_str().unwrap();
        let model = Model::read(&case["model"]);
        let solution = solve(&model);
        let status = &case["status"];
        let kind = match &solution.status {
            Status::Empty(_) => "empty",
            Status::Ok { .. } => "ok",
            Status::Unstable { .. } => "unstable",
            Status::Error(_) => "error",
        };
        assert_eq!(kind, status["kind"].as_str().unwrap(), "{name}");
        assert_eq!(
            solution.status.text(),
            status["text"].as_str().unwrap(),
            "{name}"
        );
        if let Status::Unstable { node, .. } = &solution.status {
            assert_eq!(node.as_deref(), status["node"].as_str(), "{name}");
        }
        let notes: Vec<String> = serde_json::from_value(case["notes"].clone()).unwrap();
        assert_eq!(solution.notes, notes, "{name}");
        let scale = case["tiny"].as_f64().unwrap() * 1e6;
        let reactions = case["reactions"].as_array().unwrap();
        assert_eq!(solution.reactions.len(), reactions.len(), "{name}");
        for (r, want) in solution.reactions.iter().zip(reactions) {
            assert_eq!(r.support, want["support"].as_str().unwrap(), "{name}");
            close(r.force.x, &want["force"]["x"], scale, name);
            close(r.force.y, &want["force"]["y"], scale, name);
            close(r.moment, &want["moment"], scale, name);
            close(r.local[0], &want["local"][0], scale, name);
        }
        if !solution.status.is_ok() {
            continue;
        }
        for (id, rows) in case["forces"].as_object().unwrap() {
            let Some(member) = model.member(id) else {
                continue;
            };
            let length = model.frame_of(member).length;
            for (at, row) in [0., length / 3., length / 2., length]
                .iter()
                .zip(rows.as_array().unwrap())
            {
                let forces = forces_at(&solution, id, *at);
                for (k, force) in forces.iter().enumerate() {
                    close(
                        *force,
                        &row[k],
                        scale * length.max(1.),
                        &format!("{name}: {id} at {at}"),
                    );
                }
                let (u, v) = displacement_at(&solution, id, *at);
                let largest = row[3]
                    .as_f64()
                    .unwrap_or(0.)
                    .abs()
                    .max(row[4].as_f64().unwrap_or(0.).abs());
                if row[3].is_number() {
                    close(
                        u,
                        &row[3],
                        largest.max(1e-6) * 10.,
                        &format!("{name}: {id} moves along at {at}"),
                    );
                    close(
                        v,
                        &row[4],
                        largest.max(1e-6) * 10.,
                        &format!("{name}: {id} moves across at {at}"),
                    );
                }
            }
        }
        // the canvas's own scene has what 2.8's canvas drew, block for block
        let scene = build_scene(
            &model,
            &solution,
            &read_style(case["style"].as_object().unwrap()),
            true,
        );
        let blocks: Vec<Value> = scene
            .blocks
            .iter()
            .map(|b| serde_json::json!([b.title, b.items.len()]))
            .collect();
        assert_eq!(Value::Array(blocks), case["canvas"], "{name}: the canvas");
    }
}

/// Joints, members and supports with these loads.
fn structure(nodes: &[(&str, f64, f64)], parts: &Value) -> Value {
    let nodes: Vec<Value> = nodes
        .iter()
        .map(|(id, x, y)| serde_json::json!({ "id": id, "x": x, "y": y, "name": id }))
        .collect();
    serde_json::json!({ "nodes": nodes, "parts": parts })
}

/// diagram-b-01, from the 3.1 audit.
#[test]
fn a_support_settling_under_a_beam_with_no_load_is_solved() {
    for length in [4., 5., 6., 7., 8., 10.] {
        let model = structure(
            &[("A", 0., 0.), ("B", length, 0.)],
            &serde_json::json!([
                { "id": "m1", "kind": "member", "a": "A", "b": "B" },
                { "id": "s1", "kind": "support", "node": "A", "type": "pin" },
                { "id": "s2", "kind": "support", "node": "B", "type": "roller", "settle": 0.01 }
            ]),
        );
        let solution = solve(&Model::read(&model));
        assert!(
            solution.status.is_ok(),
            "{length} m: {}",
            solution.status.text()
        );
    }
}

/// diagram-b-02, from the 3.1 audit.
#[test]
fn a_shear_or_moment_of_nothing_is_drawn_as_nothing() {
    let released = |id: &str, a: &str, b: &str, last: bool| serde_json::json!({ "id": id, "kind": "member", "a": a, "b": b, "release": [true, last] });
    let model = structure(
        &[("A", 0., 0.), ("B", 4., 0.), ("C", 2., 3.)],
        &serde_json::json!([
            released("m1", "A", "B", true),
            released("m2", "B", "C", true),
            released("m3", "A", "C", false),
            { "id": "s1", "kind": "support", "node": "A", "type": "pin" },
            { "id": "s2", "kind": "support", "node": "B", "type": "roller" },
            { "id": "p1", "kind": "force", "on": { "node": "C" }, "value": 10, "angle": -90 }
        ]),
    );
    let model = Model::read(&model);
    let solution = solve(&model);
    assert!(solution.status.is_ok(), "{}", solution.status.text());
    let style = serde_json::json!({ "figures": 5 });
    let scene = build_scene(
        &model,
        &solution,
        &read_style(style.as_object().unwrap()),
        true,
    );
    let mut wrong = Vec::new();
    for block in scene
        .blocks
        .iter()
        .filter(|b| b.title.contains("hear") || b.title.contains("ending"))
    {
        for item in &block.items {
            if let super::draw::Item::Line {
                pts, fill: Some(_), ..
            } = item
            {
                let next = pts.iter().cycle().skip(1);
                let area: f64 = pts
                    .iter()
                    .zip(next)
                    .map(|(p, q)| p.x * q.y - q.x * p.y)
                    .sum();
                if area.abs() > 1e-6 {
                    wrong.push(format!("{}: {:.2} cm²", block.title, area.abs() / 2.));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "drawn from rounding noise: {wrong:?}");
}

/// diagram-b-04, from the 3.1 audit.
#[test]
fn converting_units_keeps_the_answer_of_a_spring_left_at_its_default() {
    let model = structure(
        &[("A", 0., 0.), ("B", 2., 0.)],
        &serde_json::json!([
            { "id": "m1", "kind": "member", "a": "A", "b": "B" },
            { "id": "s1", "kind": "support", "node": "A", "type": "fixed" },
            { "id": "s2", "kind": "support", "node": "B", "type": "spring" },
            { "id": "p1", "kind": "force", "on": { "node": "B" }, "value": 10, "angle": -90 }
        ]),
    );
    let at_b = |model: &Value| {
        let solution = solve(&Model::read(model));
        assert!(solution.status.is_ok());
        solution
            .reactions
            .iter()
            .find(|r| r.node == "B")
            .unwrap()
            .force
            .y
    };
    let before = at_b(&model);
    let after = at_b(&super::edit::convert_units(&model, "kN-m", "kip-ft")) * 4.448_221_615;
    assert!(
        (before - after).abs() < 1e-3 * before.abs(),
        "{before:.2} kN became {after:.2} kN"
    );
}

/// diagram-b-03: BC drawn last, so both its ends slide.
#[test]
fn a_member_that_slides_at_both_ends_is_unstable() {
    let member = |id: &str, a: &str, b: &str| serde_json::json!({ "id": id, "kind": "member", "a": a, "b": b });
    for (up, way) in [(false, "up and down"), (true, "sideways")] {
        let at = |s: f64| if up { (0., s) } else { (s, 0.) };
        let nodes =
            [("A", 0.), ("B", 2.), ("C", 4.), ("D", 6.)].map(|(id, s)| (id, at(s).0, at(s).1));
        let mut model = structure(
            &nodes,
            &serde_json::json!([
                member("m1", "A", "B"),
                member("m2", "C", "D"),
                member("m3", "B", "C"),
                { "id": "s1", "kind": "support", "node": "A", "type": "fixed" },
                { "id": "s2", "kind": "support", "node": "D", "type": "fixed" },
                { "id": "p1", "kind": "force", "on": { "node": "B" }, "value": 10, "angle": -90 }
            ]),
        );
        for n in [1, 2] {
            model["nodes"][n]["shear"] = serde_json::json!(true);
        }
        let solution = solve(&Model::read(&model));
        let text = solution.status.text();
        assert!(
            matches!(solution.status, Status::Unstable { .. })
                && text.contains("member BC")
                && text.contains(way),
            "{text}"
        );
        let code = structure_code(&model, &serde_json::Map::new());
        assert!(!code.body.contains("NaN"), "{}", code.body);
        // one end sliding is held by the other
        model["nodes"][1]["shear"] = serde_json::json!(false);
        assert!(solve(&Model::read(&model)).status.is_ok());
    }
}

/// diagram-b-05
#[test]
fn a_joint_dropped_on_its_neighbour_takes_the_members_loads_along() {
    let model = structure(
        &[("A", 0., 0.), ("B", 4., 0.), ("C", 4., 0.)],
        &serde_json::json!([
            { "id": "m1", "kind": "member", "a": "A", "b": "B" },
            { "id": "m2", "kind": "member", "a": "B", "b": "C" },
            { "id": "s1", "kind": "support", "node": "A", "type": "fixed" },
            { "id": "p1", "kind": "force", "on": { "member": "m2", "at": 0 }, "value": 7, "angle": -90 },
            { "id": "p2", "kind": "dist", "member": "m2", "from": 0, "to": 0, "w1": 5, "w2": 5, "angle": -90 },
            { "id": "p3", "kind": "dim", "a": "B", "b": "C", "dir": "h", "offset": -1 },
            { "id": "p4", "kind": "dim", "a": "A", "b": "B", "dir": "h", "offset": -1 },
            { "id": "p5", "kind": "force", "on": { "node": "B" }, "value": 3, "angle": -90 }
        ]),
    );
    let after = super::edit::settle_node(&model, "B", 0.1);
    let ids: Vec<&str> = after["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["m1", "s1", "p4", "p5"]);
    assert_eq!(after["parts"][3]["on"]["node"], "C");
}

/// diagram-b-06
#[test]
fn a_load_typed_far_end_first_is_the_same_load() {
    let with = |from: f64, to: f64, w1: f64, w2: f64| {
        let model = structure(
            &[("A", 0., 0.), ("B", 6., 0.)],
            &serde_json::json!([
                { "id": "m1", "kind": "member", "a": "A", "b": "B" },
                { "id": "s1", "kind": "support", "node": "A", "type": "pin" },
                { "id": "s2", "kind": "support", "node": "B", "type": "roller" },
                { "id": "p1", "kind": "dist", "member": "m1", "from": from, "to": to, "w1": w1,
                    "w2": w2, "angle": -90 }
            ]),
        );
        let solution = solve(&Model::read(&model));
        assert!(solution.status.is_ok(), "{}", solution.status.text());
        structure_code(&model, &serde_json::Map::new()).body
    };
    assert_eq!(with(4., 2., 3., 6.), with(2., 4., 6., 3.));
}

/// diagram-b-08
#[test]
fn deflections_are_lengths_only_once_ei_is_entered() {
    let style = serde_json::json!({ "deflection": "fit" });
    let code = |ei: &[Option<f64>; 2], settle: f64, up: f64| {
        let model = structure(
            &[("A", 0., 0.), ("B", 3., 0.), ("C", 6., up)],
            &serde_json::json!([
                { "id": "m1", "kind": "member", "a": "A", "b": "B", "EI": ei[0] },
                { "id": "m2", "kind": "member", "a": "B", "b": "C", "EI": ei[1] },
                { "id": "s1", "kind": "support", "node": "A", "type": "pin" },
                { "id": "s2", "kind": "support", "node": "C", "type": "roller", "settle": settle },
                { "id": "p1", "kind": "force", "on": { "node": "B" }, "value": 10, "angle": -90 }
            ]),
        );
        structure_code(&model, style.as_object().unwrap()).body
    };
    // PL³/48EI = 45/EI
    for up in [0., 3.] {
        let none = code(&[None, None], 0., up);
        assert!(none.contains("kN\\,m$^3/EI$"), "{none}");
        assert!(up > 0. || none.contains("$-45$"), "{none}");
        let all = code(&[Some(1000.), Some(1000.)], 0., up);
        assert!(!all.contains("EI"), "{all}");
        assert!(
            up > 0. || (all.contains("$-0.045$") && all.contains("$\\delta$ (m)")),
            "{all}"
        );
        for unsure in [
            code(&[Some(2.), None], 0., up),
            code(&[None, None], 0.01, up),
        ] {
            let labelled = unsure.contains("EI")
                || unsure.contains("$\\delta$ (")
                || unsure.contains("delta_");
            assert!(!labelled, "{unsure}");
        }
    }
}
