//! The Circuits studio through the frame's own doors: 2.8's circuit starters written as 2.8
//! wrote them, the canvas's gestures, the inspector, and code typed by hand read back.

use super::*;
use crate::draw::P;
use crate::format::{drawn_text, read_diagram_file};
use crate::scene::Pt;
use crate::session::Session;
use crate::studio::Studios;
use model::End;
use std::sync::Arc;

fn studios() -> Studios {
    Studios::new(vec![Arc::new(Circuits::new())])
}

fn empty() -> Drawing {
    let studio = Circuits::new();
    Drawing::new(
        DiagramLanguage::Tikz,
        Some("circuitikz"),
        studio.new_style(&ComposerDefaults::default(), "circuitikz", &Value::Null),
        studio.empty_model("circuitikz").unwrap_or_default(),
        &[],
    )
}

fn circuit_starters() -> Vec<&'static crate::catalogue::Starter> {
    crate::catalogue::starters()
        .iter()
        .filter(|s| s.drawing().is_some_and(|d| d.pkg() == Some("circuitikz")))
        .collect()
}

fn place(studio: &Circuits, drawing: &mut Drawing, tool: &str, at: (f32, f32)) -> String {
    let made = studio.gesture(
        drawing,
        &Gesture::Place {
            tool: tool.into(),
            at: Pt::new(at.0, at.1),
        },
    );
    made.and_then(|ids| ids.into_iter().next())
        .unwrap_or_default()
}

fn draw(studio: &Circuits, drawing: &mut Drawing, tool: &str, points: &[(f32, f32)]) -> String {
    let made = studio.gesture(
        drawing,
        &Gesture::Draw {
            tool: tool.into(),
            points: points.iter().map(|(x, y)| Pt::new(*x, *y)).collect(),
        },
    );
    made.and_then(|ids| ids.into_iter().next())
        .unwrap_or_default()
}

#[test]
fn the_catalogue_and_the_templates_are_2_8s() {
    // 120 circuitikz parts, the rest the other sets'; every MOSFET style and MU Style's parts
    assert_eq!(catalogue().iter().filter(|p| p.set.is_none()).count(), 120);
    let group = |name: &str| catalogue().iter().filter(|p| p.group == name).count();
    assert_eq!(
        (group("MOSFETs"), group("MU Style"), group("Supports")),
        (16, 12, 5)
    );
    assert_eq!(group("Logic"), 7);
    // the circuit templates and the logic schematic, the mechanical and general drawings
    let starters = circuit_starters();
    assert_eq!(
        starters.len(),
        23,
        "{:?}",
        starters.iter().map(|s| &s.title).collect::<Vec<_>>()
    );
}

#[test]
fn every_circuit_2_8_starts_with_is_written_as_2_8_wrote_it() {
    let studio = Circuits::new();
    for starter in circuit_starters() {
        let name = &starter.title;
        let text = starter.file_text().unwrap_or_default();
        let file = read_diagram_file(text);
        let Some(drawing) = file.drawing else {
            panic!("{name}: no drawing")
        };
        assert!(studio.draws(&drawing), "{name}");
        let code = studio
            .to_code(&drawing, &[], &CodeContext::default())
            .unwrap_or_default();
        assert_eq!(
            drawn_text(DiagramLanguage::Tikz, &code),
            file.code,
            "{name}"
        );
        // and its file is saved at the version 2.8 saved it at
        let version = crate::studio::frame_version(&drawing).max(studio.version(&drawing));
        assert_eq!(version, drawing.version(), "{name}");
        // opened, nothing is changed; its code reads back as the same drawing
        let mut session = Session::open(
            text,
            DiagramLanguage::Tikz,
            &studios(),
            CodeContext::default(),
        );
        assert_eq!(session.opened(), crate::session::Opened::Drawn, "{name}");
        assert_eq!(session.file_text(), text, "{name}");
        assert!(session.reparse(), "{name}");
        assert_eq!(session.raw_lines(), 0, "{name}");
        assert!(!session.edited_by_hand(), "{name}");
        let again = session.drawing().map(|d| read(d).unwrap_or_default());
        let was = read(&drawing).unwrap_or_default();
        assert_eq!(
            again.as_ref().map(|m| &m.junctions),
            Some(&was.junctions),
            "{name}"
        );
        let drawn = |m: &CircuitModel| -> Vec<Element> {
            let mut all: Vec<Element> = m
                .elements
                .iter()
                .filter(|el| !matches!(el, Element::Wire(w) if w.points.len() < 2))
                .cloned()
                .collect();
            all.sort_by(|a, b| a.id().cmp(b.id()));
            all
        };
        assert_eq!(again.as_ref().map(drawn), Some(drawn(&was)), "{name}");
    }
}

#[test]
fn parts_are_placed_wired_and_follow_each_other() {
    let studio = Circuits::new();
    let mut drawing = empty();
    let nmos = place(&studio, &mut drawing, "part:nmos", (10., -10.));
    let model = read(&drawing).unwrap_or_default();
    let Some(Element::Node(placed)) = model.find(&nmos) else {
        panic!("no transistor")
    };
    assert_eq!(placed.name.as_deref(), Some("M1"));
    // its gate's lead is on the grid across it, its drain's and source's along theirs
    let scene = studio.scene(&drawing);
    let port = |pin: &str| {
        let item = scene.item(&nmos)?;
        item.ports
            .iter()
            .find(|p| p.id == pin)
            .map(|p| P::from_canvas(p.at))
    };
    let (gate, drain) = (port("G").unwrap_or_default(), port("D").unwrap_or_default());
    assert!((gate.y - gate.y.round()).abs() < 1e-6 && (drain.x - drain.x.round()).abs() < 1e-6);
    // a resistor dragged from near the drain takes hold of it
    #[allow(clippy::cast_possible_truncation, reason = "grid steps")]
    let near = (drain.x as f32 + 0.4, -(drain.y as f32) - 0.3);
    let r = draw(
        &studio,
        &mut drawing,
        "part:resistor",
        &[near, (near.0.round(), -22.)],
    );
    // and a wire clicked from the left onto the gate
    #[allow(clippy::cast_possible_truncation, reason = "grid steps")]
    let wire = draw(
        &studio,
        &mut drawing,
        "wire",
        &[
            (0., -5.),
            (0., -(gate.y as f32)),
            (gate.x.round() as f32, -(gate.y.round() as f32)),
        ],
    );
    let model = read(&drawing).unwrap_or_default();
    let Some(Element::Path(resistor)) = model.find(&r) else {
        panic!("no resistor")
    };
    assert_eq!(resistor.a, End::pin(&nmos, "D"));
    assert_eq!(
        resistor.label.as_ref().map(|l| l.text.as_str()),
        Some("R_1")
    );
    let Some(Element::Wire(w)) = model.find(&wire) else {
        panic!("no wire")
    };
    assert_eq!(w.points.last(), Some(&End::pin(&nmos, "G")));
    assert_eq!(w.routes, ["--", "--"]);
    // the transistor moved: the wire and the resistor follow it
    let moved = studio.gesture(
        &mut drawing,
        &Gesture::Move {
            ids: vec![nmos.clone()],
            dx: 4.,
            dy: 0.,
        },
    );
    assert_eq!(moved, Some(vec![nmos.clone()]));
    let scene = studio.scene(&drawing);
    let end =
        |id: &str, handle: usize| scene.item(id).map(|i| P::from_canvas(i.handles[handle].at));
    assert_eq!(end(&wire, 2).map(|p| p.x), Some(gate.x + 4.));
    assert_eq!(end(&r, 0).map(|p| p.x), Some(drain.x + 4.));
    // the code says so too
    let code = studio
        .to_code(&drawing, &[], &CodeContext::default())
        .unwrap_or_default();
    assert!(
        code.body.contains("\\draw (M1.D) to[R, l={$R_1$}]"),
        "{}",
        code.body
    );
    assert!(code.body.contains("-- (M1.G);"), "{}", code.body);
}

#[test]
fn a_drag_s_end_lets_a_dropped_part_take_hold() {
    let studio = Circuits::new();
    let mut drawing = empty();
    let wire = draw(&studio, &mut drawing, "wire", &[(0., 0.), (8., 0.)]);
    let ground = place(&studio, &mut drawing, "part:ground", (8., 6.));
    let moved = Gesture::Move {
        ids: vec![ground.clone()],
        dx: 0.,
        dy: -6.,
    };
    assert!(studio.gesture(&mut drawing, &moved).is_some());
    // the wire didn't move, so it hasn't taken hold until the drag ends
    let held = |drawing: &Drawing| {
        let model = read(drawing).unwrap_or_default();
        matches!(model.find(&wire), Some(Element::Wire(w)) if w.points[1] == End::pin(&ground, "center"))
    };
    assert!(!held(&drawing));
    assert!(
        studio
            .run(&mut drawing, std::slice::from_ref(&ground), "settle")
            .is_some()
    );
    assert!(held(&drawing));
    // nothing more to settle
    assert_eq!(
        studio.run(&mut drawing, std::slice::from_ref(&ground), "settle"),
        None
    );
}

#[test]
fn return_twice_puts_the_second_part_clear_of_the_first() {
    let studio = Circuits::new();
    let mut drawing = empty();
    let first = place(&studio, &mut drawing, "part:resistor", (0., 0.));
    let second = place(&studio, &mut drawing, "part:resistor", (0., 0.));
    let model = read(&drawing).unwrap_or_default();
    let ends = |id: &str| match model.find(id) {
        Some(Element::Path(p)) => (
            p.a.point().unwrap_or_default(),
            p.b.point().unwrap_or_default(),
        ),
        _ => panic!("no part {id}"),
    };
    assert_eq!(ends(&first), (P::new(0., 0.), P::new(8., 0.)));
    let (a, b) = ends(&second);
    assert!(
        a.distance(P::new(0., 0.)) >= 4. && (b.x - a.x - 8.).abs() < 1e-9,
        "{a:?} {b:?}"
    );
    // a voltage between two points goes down, + at the top
    let between = place(&studio, &mut drawing, "part:voltage-between", (20., 0.));
    let model = read(&drawing).unwrap_or_default();
    let Some(Element::Path(v)) = model.find(&between) else {
        panic!("no voltage")
    };
    assert_eq!(v.b.point(), Some(P::new(20., -8.)));
    assert_eq!(v.voltage.as_ref().map(|m| m.text.as_str()), Some("v_1"));
}

#[test]
fn turns_flips_handles_copies_and_deletes() {
    let studio = Circuits::new();
    let mut drawing = empty();
    let r = draw(&studio, &mut drawing, "part:diode", &[(0., 0.), (8., 0.)]);
    let picked = vec![r.clone()];
    let commands: Vec<String> = studio
        .commands(&drawing, &picked)
        .into_iter()
        .map(|c| c.id)
        .collect();
    assert_eq!(
        commands,
        ["group", "turn", "turn45", "flipx", "flipy"],
        "a part can be grouped with others, turned or flipped"
    );
    assert!(studio.run(&mut drawing, &picked, "turn").is_some());
    assert!(studio.run(&mut drawing, &picked, "flipx").is_some());
    let model = read(&drawing).unwrap_or_default();
    let Some(Element::Path(d)) = model.find(&r) else {
        panic!("no diode")
    };
    assert_eq!(
        (d.a.point(), d.b.point(), d.invert),
        (Some(P::new(4., -4.)), Some(P::new(4., 4.)), true)
    );
    // its end dragged by its handle
    let reshaped = Gesture::Reshape {
        id: r.clone(),
        handle: "1".into(),
        to: Pt::new(4., -12.),
    };
    assert!(studio.gesture(&mut drawing, &reshaped).is_some());
    // copied and pasted: a new part with the next label kept as it was copied
    let clip = studio.copy(&drawing, &picked).unwrap_or_default();
    let pasted = studio.paste(&mut drawing, &clip);
    assert_eq!(pasted.len(), 1);
    assert!(studio.remove(&mut drawing, &picked));
    let model = read(&drawing).unwrap_or_default();
    assert_eq!(model.elements.len(), 1);
    let Some(Element::Path(copy)) = model.find(&pasted[0]) else {
        panic!("no copy")
    };
    assert_eq!(copy.b.point(), Some(P::new(6., 10.)));
    // a wire alone has nothing to turn, but can be grouped into a block
    let wire = draw(&studio, &mut drawing, "wire", &[(20., 0.), (28., 0.)]);
    let commands: Vec<String> = studio
        .commands(&drawing, &[wire])
        .into_iter()
        .map(|c| c.id)
        .collect();
    assert_eq!(commands, ["group"]);
}

#[test]
fn annotate_and_its_presets_draw_over_the_circuit() {
    let studio = Circuits::new();
    let mut drawing = empty();
    assert_eq!(studio.tool_kind("annotate:line"), Some(ToolKind::Trace));
    assert_eq!(studio.tool_kind("part:resistor"), Some(ToolKind::Draw));
    assert_eq!(studio.tool_kind("part:nmos"), Some(ToolKind::Place));
    let arrow = draw(
        &studio,
        &mut drawing,
        "annotate:line",
        &[(0., 0.), (4., 0.), (4., -4.)],
    );
    let preset = studio.gesture(
        &mut drawing,
        &Gesture::Place {
            tool: "preset:loop".into(),
            at: Pt::new(20., 0.),
        },
    );
    assert_eq!(preset.map(|ids| ids.len()), Some(2));
    let model = read(&drawing).unwrap_or_default();
    assert!(
        matches!(model.find(&arrow), Some(Element::Annotation(a)) if a.arrows.as_deref() == Some("->"))
    );
    assert_eq!(studio.version(&drawing), 4, "annotations are 2.4's");
    let code = studio
        .to_code(&drawing, &[], &CodeContext::default())
        .unwrap_or_default();
    assert!(code.libraries.contains(&"arrows.meta".to_owned()));
    assert_eq!(
        studio.inspector(&drawing, &[arrow]).map(|i| i.title),
        Some("Arrow".to_owned())
    );
}

#[test]
fn the_inspector_edits_a_part_as_2_8s_panel_did() {
    let mut session = Session::open(
        &crate::catalogue::new_file_text(
            crate::catalogue::starter("circuit").unwrap_or(&crate::catalogue::starters()[0]),
            &ComposerDefaults::default(),
            &studios(),
            &CodeContext::default(),
        )
        .unwrap_or_default(),
        DiagramLanguage::Tikz,
        &studios(),
        CodeContext::default(),
    );
    let made = session.gesture(&Gesture::Draw {
        tool: "part:resistor".into(),
        points: vec![Pt::new(40., 40.), Pt::new(48., 40.)],
    });
    let picked = made.unwrap_or_default();
    let fields = |session: &Session| {
        let (studio, drawing) = (session.studio()?, session.drawing()?);
        studio.inspector(drawing, &picked)
    };
    let rows = fields(&session).unwrap_or_else(|| panic!("no inspector"));
    assert_eq!(rows.title, "Resistor");
    let row = |id: &str| rows.fields.iter().find(|f| f.id == id);
    // a name is a text field, a value a siunitx one; a resistor has no polarity to flip
    assert_eq!(row("label").map(|f| &f.kind), Some(&FieldKind::Text));
    assert_eq!(row("value").map(|f| &f.kind), Some(&FieldKind::Value));
    assert!(row("invert").is_none() && row("mirror").is_none());
    assert_eq!(
        row("voltage").and_then(|f| f.fold),
        Some("Voltage, current and more")
    );
    // the label's side is named as the part runs
    assert!(
        matches!(row("labelSide").map(|f| &f.kind), Some(FieldKind::Choice(sides)) if sides[0].1 == "Above")
    );
    assert!(session.set_field(&picked, "value", &FieldValue::Text("10 kΩ".into())));
    assert!(session.set_field(&picked, "voltage", &FieldValue::Text("v_R".into())));
    assert!(session.set_field(&picked, "voltageFlip", &FieldValue::On(true)));
    assert!(session.set_field(&picked, "current", &FieldValue::Text("i_1".into())));
    assert!(session.set_field(&picked, "poleStart", &FieldValue::Text("*".into())));
    assert!(!session.set_field(&picked, "poleStart", &FieldValue::Text("?".into())));
    let code = session.code().to_owned();
    assert!(
        code.contains("to[R, *-, l={$R_1$}, a^={\\qty{10}{\\kilo\\ohm}}, v<={$v_R$}, i={$i_1$}]")
            || code.contains("to[R, *-, l2 halign=c"),
        "{code}"
    );
    assert!(code.contains("\\usepackage{siunitx}"), "{code}");
    // a diode has a polarity, and its options
    let diode = session
        .gesture(&Gesture::Draw {
            tool: "part:diode".into(),
            points: vec![Pt::new(40., 50.), Pt::new(48., 50.)],
        })
        .unwrap_or_default();
    let rows = session
        .studio()
        .zip(session.drawing())
        .and_then(|(s, d)| s.inspector(d, &diode))
        .map(|i| i.fields)
        .unwrap_or_default();
    assert!(rows.iter().any(|f| f.id == "invert"));
    assert!(rows.iter().any(|f| f.id.starts_with("option:")));
}

#[test]
fn pins_take_their_package_s_numbers() {
    let studio = Circuits::new();
    let mut drawing = empty();
    let nmos = vec![place(&studio, &mut drawing, "part:nmos", (10., -10.))];
    let amp = vec![place(&studio, &mut drawing, "part:op-amp", (30., -10.))];
    for (pin, number) in [("G", "6"), ("S", "7"), ("D", "8")] {
        assert!(studio.set_field(
            &mut drawing,
            &nmos,
            &format!("pin:{pin}"),
            &FieldValue::Text(number.into())
        ));
    }
    assert!(studio.set_field(
        &mut drawing,
        &nmos,
        "pinShow",
        &FieldValue::Text("both".into())
    ));
    assert!(studio.set_field(&mut drawing, &amp, "pin:out", &FieldValue::Text("1".into())));
    assert!(studio.set_field(
        &mut drawing,
        &amp,
        "pinShow",
        &FieldValue::Text("numbers".into())
    ));
    let code = studio
        .to_code(&drawing, &[], &CodeContext::default())
        .unwrap_or_default();
    assert!(code.body.contains("at (M1.G) {G\\,6};"), "{}", code.body);
    assert!(
        code.body.contains("anchor=south west] at (U1.out) {1};"),
        "{}",
        code.body
    );
    // and they read back from the code
    let parsed = studio
        .parse(&code.body, DiagramLanguage::Tikz, None)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(crate::studio::raw_lines(&parsed.raw), 0);
    let model = CircuitModel::read(&parsed.model).unwrap_or_default();
    let Some(Element::Node(read)) = model.elements.first() else {
        panic!("no transistor")
    };
    assert_eq!(read.pin_show.as_deref(), Some("both"));
    assert_eq!(read.pin_numbers.get("D"), Some(&Value::from("8")));
    // letters alone are 2.8's Label pins
    assert!(studio.set_field(
        &mut drawing,
        &nmos,
        "pinShow",
        &FieldValue::Text(String::new())
    ));
    let code = studio
        .to_code(&drawing, &[], &CodeContext::default())
        .unwrap_or_default();
    assert!(code.body.contains("at (M1.G) {G};"), "{}", code.body);
}

#[test]
fn a_block_is_made_from_the_selection_and_placed_from_the_parts_list() {
    let studio = Circuits::new();
    let mut drawing = empty();
    let resistor = draw(
        &studio,
        &mut drawing,
        "part:resistor",
        &[(0., 0.), (8., 0.)],
    );
    let made = studio
        .run(&mut drawing, std::slice::from_ref(&resistor), "group")
        .unwrap_or_default();
    assert_eq!(made.len(), 1);
    let model = read(&drawing).unwrap_or_default();
    assert_eq!(model.subcircuits.len(), 1);
    assert_eq!(model.subcircuits[0].name, "sub1");
    assert!(
        model
            .find(&made[0])
            .and_then(Element::sub_circuit)
            .is_some()
    );
    // the parts list has the block, and a click places a second instance
    let block = studio
        .palette(&drawing, 0)
        .into_iter()
        .find(|group| group.label == "Sub-circuits")
        .and_then(|group| group.parts.into_iter().next())
        .unwrap_or_else(|| panic!("the block isn't listed"));
    assert_eq!(block.tool, "part:subcircuit:sub1");
    assert_eq!(studio.tool_kind(&block.tool), Some(ToolKind::Place));
    let placed = studio
        .gesture(
            &mut drawing,
            &Gesture::Place {
                tool: block.tool.clone(),
                at: Pt::new(80., -40.),
            },
        )
        .unwrap_or_default();
    let model = read(&drawing).unwrap_or_default();
    assert_eq!(
        model
            .elements
            .iter()
            .filter(|el| el.sub_circuit().is_some())
            .count(),
        2
    );
    // and the block it made is a pic in the code, with the new instance next to it
    let code = studio
        .to_code(&drawing, &[], &CodeContext::default())
        .unwrap_or_default();
    assert!(
        code.body.contains("spectrum/subcircuit/sub1"),
        "{}",
        code.body
    );
    assert!(code.body.contains("\\pic (S2) at (20,10)"), "{}", code.body);
    // expanding the placed one puts its part back
    let expanded = studio
        .run(&mut drawing, &placed, "expand")
        .unwrap_or_default();
    assert_eq!(expanded.len(), 1);
    let model = read(&drawing).unwrap_or_default();
    assert_eq!(
        model
            .elements
            .iter()
            .filter(|el| el.sub_circuit().is_some())
            .count(),
        1
    );
}

#[test]
fn the_style_and_the_symbol_sets_are_the_drawing_s() {
    let studio = Circuits::new();
    let mut drawing = empty();
    assert!(studio.set_style(&mut drawing, "preset", &FieldValue::Text("european".into())));
    assert!(studio.set_style(&mut drawing, "logic", &FieldValue::Text("ieee".into())));
    assert!(!studio.set_style(&mut drawing, "logic", &FieldValue::Text("ieee".into())));
    let code = studio
        .to_code(&drawing, &[], &CodeContext::default())
        .unwrap_or_default();
    assert!(code.body.starts_with("\\begin{circuitikz}[european, european inductors, european resistors, european voltages, voltage dir=noold, ieee ports]"));
    assert_eq!(
        studio.version(&drawing),
        3,
        "logic styles are the release candidate's"
    );
    // circuitikz's kinds for every drawing; other packages' symbols only when Settings allows
    let sets = |studio: &Circuits, drawing: &Drawing| -> Vec<Field> {
        studio
            .style_fields(drawing)
            .into_iter()
            .filter(|f| f.fold == Some(SETS_FOLD))
            .collect()
    };
    assert_eq!(sets(&studio, &drawing).len(), 3);
    assert!(!studio.set_style(&mut drawing, "set:spx-fluid", &FieldValue::On(true)));
    let settings = AppSettings {
        composer_mix_sets: true,
        composer_styles_off: vec!["mu".into()],
        ..AppSettings::default()
    };
    studio.use_settings(&settings);
    let sets = sets(&studio, &drawing);
    assert_eq!(sets.len(), 8);
    assert_eq!(sets[0].value, FieldValue::On(true), "a circuit's own kind");
    let groups = |drawing: &Drawing| -> Vec<String> {
        studio
            .palette(drawing, 0)
            .into_iter()
            .map(|g| g.label)
            .collect()
    };
    assert!(
        !groups(&drawing)
            .iter()
            .any(|g| g == "MU Style" || g == "Pipes and fittings")
    );
    assert!(studio.set_style(&mut drawing, "set:spx-fluid", &FieldValue::On(true)));
    assert_eq!(drawing.sets(), ["circuitikz", "spx-fluid"]);
    assert!(groups(&drawing).iter().any(|g| g == "Pipes and fittings"));
    // a set the drawing has parts from stays
    place(&studio, &mut drawing, "part:fluid-pump", (0., 0.));
    assert!(!studio.set_style(&mut drawing, "set:spx-fluid", &FieldValue::On(false)));
    assert!(!studio.set_style(&mut drawing, "set:circuitikz", &FieldValue::On(false)));
    assert_eq!(studio.version(&drawing), 5, "2.5's fluid set");
    let code = studio
        .to_code(&drawing, &[], &CodeContext::default())
        .unwrap_or_default();
    assert!(
        code.body.contains("\\tikzset{spx/fluid/pump/.pic="),
        "{}",
        code.body
    );
    // MU Style's parts are listed again once its switch is back on
    studio.use_settings(&AppSettings::default());
    assert!(groups(&drawing).iter().any(|g| g == "MU Style"));
}

#[test]
fn symbols_are_asked_of_tex_once_a_style() {
    let studio = Circuits::new();
    let mut drawing = empty();
    let sheets = studio.sheets(&drawing);
    assert_eq!(sheets.len(), 1, "circuitikz's whole catalogue");
    assert!(sheets[0].tex.contains("to[R, n=spectrum1]"));
    assert_eq!(studio.sheets(&drawing).len(), 0);
    // an option variant, and another style, are sheets of their own
    let diode = vec![draw(
        &studio,
        &mut drawing,
        "part:diode",
        &[(0., 0.), (8., 0.)],
    )];
    let option = studio
        .inspector(&drawing, &diode)
        .and_then(|i| i.fields.into_iter().find(|f| f.id.starts_with("option:")))
        .map(|f| f.id)
        .unwrap_or_default();
    assert!(studio.set_field(&mut drawing, &diode, &option, &FieldValue::On(true)));
    assert_eq!(studio.sheets(&drawing).len(), 1);
    assert!(studio.set_style(&mut drawing, "preset", &FieldValue::Text("european".into())));
    assert_eq!(studio.sheets(&drawing).len(), 2);
}

#[test]
fn code_typed_by_hand_comes_onto_the_canvas_and_keeps_its_own_lines() {
    let text = "\\documentclass[border=2pt]{standalone}
\\usepackage{circuitikz}
\\begin{document}
\\begin{circuitikz}[american, american inductors, american resistors, american voltages, voltage dir=noold]
\\ctikzset{label/align=smart, diode=empty, bipoles/length=1.4cm}
\\draw (0,0) to[R, l={$R_1$}] (2,0);
\\fill[red] (1,1) circle (2pt);
\\draw (2,0) -- (2,-1);
\\end{circuitikz}
\\end{document}
";
    let mut session = Session::open(
        text,
        DiagramLanguage::Tikz,
        &studios(),
        CodeContext::default(),
    );
    assert!(session.drawable(), "a circuit from elsewhere is adopted");
    assert_eq!(session.raw_lines(), 1);
    assert_eq!(session.scene().items.len(), 2);
    // drawn on, its own line stays where it was
    let made = session.gesture(&Gesture::Draw {
        tool: "wire".into(),
        points: vec![Pt::new(0., 0.), Pt::new(0., 4.)],
    });
    assert!(made.is_some());
    let code = session.code();
    let at = |needle: &str| code.find(needle).unwrap_or(usize::MAX);
    assert!(
        at("to[R, l={$R_1$}]") < at("\\fill[red] (1,1) circle (2pt);"),
        "{code}"
    );
    assert!(
        at("\\fill[red] (1,1) circle (2pt);") < at("\\draw (2,0) -- (2,-1);"),
        "{code}"
    );
    assert!(code.contains("\\draw (0,0) -- (0,-1);"), "{code}");
}

#[test]
fn every_catalogue_word_reads_in_zh_tw() {
    use spectrum_ui::i18n::{Locale, Message};
    let known = |w: &str| w.ends_with('%') || K::ALL.iter().any(|k| k.text(Locale::EnAu) == w);
    let mut words: Vec<&str> = SET_LABELS.iter().map(|(_, label)| *label).collect();
    for part in model::catalogue() {
        words.extend([part.label.as_str(), part.group.as_str()]);
        words.extend(part.options.iter().map(|o| o.label.as_str()));
        for choice in &part.enum_options {
            words.push(&choice.label);
            words.extend(choice.values.iter().map(|v| v.label.as_str()));
        }
        if let Some((liquids, levels)) = crate::draw::sets::fluid_levels(&part.tikz) {
            words.extend(liquids.iter().copied());
            words.extend(levels.iter().map(|l| l.label));
        }
    }
    for word in words {
        assert!(known(word), "{word:?} has no circuits key");
    }
}

#[test]
fn a_block_has_no_pin_inside_its_symbol_and_goes_with_its_last_instance() {
    let studio = Circuits::new();
    let mut drawing = empty();
    let at = Pt::new(0., 0.);
    let place = |drawing: &mut Drawing, tool: &str| {
        let tool = tool.into();
        studio.gesture(drawing, &Gesture::Place { tool, at })
    };
    let nmos = place(&mut drawing, "part:nmos").unwrap_or_default();
    let block = studio.run(&mut drawing, &nmos, "group").unwrap_or_default();
    let model = read(&drawing).unwrap_or_default();
    let shapes = studio.shapes(&style_of(&drawing));
    let pins = shapes.shape("nmos", &[]).pins.len();
    assert_eq!(model.subcircuits[0].pins.len(), pins, "one each");
    // cut, then pasted: the block is gone meanwhile
    let clip = studio.copy(&drawing, &block).unwrap_or_default();
    assert!(studio.remove(&mut drawing, &block));
    assert!(read(&drawing).unwrap_or_default().subcircuits.is_empty());
    // the name is another block's by the paste
    let r = draw(
        &studio,
        &mut drawing,
        "part:resistor",
        &[(20., 0.), (28., 0.)],
    );
    assert!(studio.run(&mut drawing, &[r], "group").is_some());
    let pasted = studio.paste(&mut drawing, &clip);
    let after = read(&drawing).unwrap_or_default();
    assert_eq!(after.subcircuits.len(), 2);
    let sub = after.find(&pasted[0]).and_then(Element::sub_circuit);
    let def = sub.and_then(|s| after.subcircuit(&s.kind));
    assert_eq!(
        def.map(|d| &d.elements),
        Some(&model.subcircuits[0].elements)
    );
}
