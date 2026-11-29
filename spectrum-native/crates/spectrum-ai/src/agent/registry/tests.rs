use super::*;

#[test]
fn each_tool_of_the_registry_has_the_one_shape_a_schema_a_model_can_read_and_an_input_check() {
    let all = agent_tools();
    let names: Vec<&str> = all.iter().map(|t| t.name).collect();
    assert_eq!(
        names,
        [
            "web_search",
            "read_file",
            "list_files",
            "edit_file",
            "propose_patch",
            "apply_patch",
            "delete_file",
            "read_skill_file",
            "read_source",
            "record_claim",
            "ask_user",
            "propose_plan",
            "step_done",
            "suggest_memory",
            "compile",
            "view_pdf_page",
            "preview_figure",
            "get_log",
            "project_map",
            "bib_entries",
            "bib_search",
            "search_text",
            "literature_search",
            "fetch_bibtex",
            "check_references",
            "list_todos",
            "suggest_todo",
            "load_skill",
        ]
    );
    for tool in &all {
        let schema = tool.parameters();
        assert_eq!(schema["type"], "object", "{}", tool.name);
        assert!(
            schema["properties"].is_object() && schema["required"].is_array(),
            "{}",
            tool.name
        );
        assert!(
            tool.description.len() > 20 && !tool.description.contains("{MAX"),
            "{}",
            tool.name
        );
        assert!(HOST_TOOLS.contains(&tool.name) || !tool.description.is_empty());
    }
    assert_eq!(shared_tools().len(), 14);
    let read = all.iter().find(|t| t.name == "read_file").unwrap();
    assert!(
        read.description
            .contains("Returns 20000 characters, or limit (up to 60000)")
    );
    assert_eq!(
        read.parameters(),
        json!({ "type": "object", "required": ["path"], "properties": {
            "path": { "type": "string" }, "offset": { "type": "integer", "minimum": 0 },
            "line": { "type": "integer", "minimum": 0 }, "limit": { "type": "integer", "minimum": 0 } } })
    );
    let plan = all.iter().find(|t| t.name == "propose_plan").unwrap();
    assert_eq!(
        plan.parameters()["properties"]["steps"],
        json!({ "type": "array", "minItems": 1, "maxItems": 12, "items": { "type": "string", "minLength": 1, "maxLength": 300 } })
    );
    let compile = all.iter().find(|t| t.name == "compile").unwrap();
    assert_eq!(
        compile.parameters()["properties"]["engine"]["enum"],
        json!(ENGINES)
    );
    assert!(!compile.read_only && read.read_only);
}

#[test]
fn an_input_is_checked_against_its_fields_in_words_a_model_can_act_on() {
    let all = agent_tools();
    let tool = |name: &str| all.iter().find(|t| t.name == name).unwrap();
    let read = tool("read_file");
    assert_eq!(
        read.checked_input(&json!({ "path": "a.tex", "line": "12", "extra": 1 }))
            .unwrap(),
        json!({ "path": "a.tex", "line": 12 })
    );
    assert_eq!(
        read.checked_input(&json!({ "line": -1 })).unwrap_err(),
        "Invalid input for read_file: path: required; line: give a whole number of 0 or more"
    );
    assert_eq!(
        read.checked_input(&json!([1])).unwrap_err(),
        "Invalid input for read_file: give an object."
    );
    assert!(
        read.checked_input(&json!({ "path": 3 }))
            .unwrap_err()
            .contains("path: give text")
    );
    assert_eq!(
        tool("get_log").checked_input(&Value::Null).unwrap(),
        json!({})
    );
    let ask = tool("ask_user");
    assert_eq!(
        ask.checked_input(&json!({ "question": "  Which?  ", "options": [" a "] }))
            .unwrap(),
        json!({ "question": "Which?", "options": ["a"] })
    );
    assert!(ask.checked_input(&json!({ "question": " " })).is_err());
    assert!(
        ask.checked_input(
            &json!({ "question": "q", "options": ["1", "2", "3", "4", "5", "6", "7"] })
        )
        .unwrap_err()
        .contains("options: give 0 to 6 items")
    );
    assert!(
        tool("propose_plan")
            .checked_input(&json!({ "steps": [] }))
            .is_err()
    );
    assert!(
        tool("suggest_memory")
            .checked_input(&json!({ "text": "two\nlines" }))
            .unwrap_err()
            .contains("one line")
    );
    assert!(
        tool("suggest_memory")
            .checked_input(&json!({ "text": "x".repeat(301) }))
            .is_err()
    );
    assert!(
        tool("compile")
            .checked_input(&json!({ "engine": "troff" }))
            .unwrap_err()
            .contains("engine: give one of auto, pdflatex")
    );
    assert!(
        tool("view_pdf_page")
            .checked_input(&json!({ "page": 10000 }))
            .is_err()
    );
    assert_eq!(
        tool("fetch_bibtex")
            .checked_input(&json!({ "id": "10.1/x", "year": 2020 }))
            .unwrap()["year"],
        2020
    );
    assert!(
        tool("record_claim")
            .checked_input(&json!({ "file": "a.tex", "line": 0, "claim": "c", "rating": "maybe" }))
            .is_err()
    );
    let todo = tool("suggest_todo")
        .checked_input(
            &json!({ "text": "t", "link": { "file": "a.tex", "line": 3, "other": true } }),
        )
        .unwrap();
    assert_eq!(todo["link"], json!({ "file": "a.tex", "line": 3 }));
}
