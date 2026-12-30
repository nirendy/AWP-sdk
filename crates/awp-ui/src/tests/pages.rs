use super::*;
use crate::page_views::sections;
use crate::record::Node;

fn page(path: &str, kind: DocumentKind, text: &str) -> (WorkspaceSnapshot, FileId) {
    let id = FileId::new(path);
    let snapshot = WorkspaceSnapshot {
        files: vec![SourceFile::local(
            id.clone(),
            path,
            text.replace('·', " ").as_str(),
            1,
        )],
        documents: vec![RuleDocument {
            id: id.clone(),
            title: "Shown".into(),
            scope: Scope::Global,
            kind,
            relative_path: path.into(),
            token_count: 9,
        }],
        ..Default::default()
    };
    (snapshot, id)
}

fn texts(path: &str, kind: DocumentKind, text: &str) -> Vec<String> {
    let (snapshot, id) = page(path, kind, text);
    Stage::new().texts(|ui, theme| document_page(ui, &snapshot, &id, theme))
}

fn expect(texts: &[String], wanted: &[&str]) {
    for wanted in wanted {
        assert!(texts.iter().any(|text| text == wanted), "{wanted}{texts:?}");
    }
}

#[test]
fn records_read_block_flow_and_folded_values() {
    let text = [
        "---",
        "#·lead",
        "a:·'it''s'·#·tail",
        "b:",
        "-·x:·1",
        "··y:·[p,·\"q/r\",",
        "····s]",
        "-·>",
        "··one",
        "··two",
        "c:·{d:·null,·e:·https://example.org/a#b}",
        "f:·|",
        "··#·kept",
        "···deep",
        "",
    ]
    .join("\n");
    let node = Node::parse(&text.replace('·', " ")).unwrap();
    assert_eq!(node.get("a").text(), "it's");
    let items = node.get("b").items();
    assert_eq!(items[0].get("y").texts(), ["p", "q/r", "s"]);
    assert_eq!(items[1].text(), ["one", "two"].join(" "));
    assert!(node.get("c").get("d").is_empty());
    assert_eq!(node.get("c").get("e").text(), "https://example.org/a#b");
    assert_eq!(node.get("f").text(), "#·kept\n·deep".replace('·', " "));
    let json = Node::parse(r#"{"a":[1,{"b":"\u00e9\n"}],"c":true}"#).unwrap();
    assert_eq!(json.get("a").items()[1].get("b").text(), "é\n");
    let json = Node::parse(r#"["\ud83d\ude00!","\ud83d-","\ud83d\u0041","\ude00"]"#).unwrap();
    assert_eq!(json.texts(), ["😀!", "\u{fffd}-", "\u{fffd}A", "\u{fffd}"]);
    for broken in ["{\"a\":", "a: [1, 2", "a: \"open", "[1] tail"] {
        assert_eq!(Node::parse(broken), None, "{broken}");
    }
    assert_eq!(Node::parse(&"[".repeat(5000)), None);
}

#[test]
fn a_rule_page_shows_its_front_matter_as_facts_and_its_outline() {
    let text = [
        "---",
        "owner:·binder",
        "tags:·[voice]",
        "serves:·[premise/low]",
        "---",
        "Lead",
        "",
        "##·Words",
        "Use·them.",
        "```",
        "##·inside",
        "```",
        "",
        "##·Length",
        "Short.",
        "",
    ]
    .join("\n")
    .replace("premise/", "premise:");
    let (mut snapshot, id) = page("standing/tone.md", DocumentKind::StandingRule, &text);
    let low = entity(PremiseId::canonical(&module(), "Low"));
    snapshot.symbols.push(SymbolInfo {
        id: low.clone(),
        symbol: "low".into(),
        module: module(),
        kind: SymbolKind::Premise,
        scope: Scope::Global,
        display_name: None,
        summary: String::new(),
        span: Some(span(0, 1)),
    });
    let show = |ui: &mut Ui, theme: &Theme| document_page(ui, &snapshot, &id, theme);
    let shown = Stage::new().texts(show);
    expect(&shown, &["owner", "binder", "voice", tr_views!(outline)]);
    assert_eq!(shown.iter().filter(|text| *text == "Length").count(), 2);
    assert!(!shown.iter().any(|text| text.contains("---")), "{shown:?}");
    let event = Stage::new().press(("low", 1), show);
    assert_eq!(event, Some(UiEvent::Select(low)));
    let event = Stage::new().press((tr_remote!(open_source), 1), show);
    assert!(matches!(event, Some(UiEvent::Reveal(span)) if span.file == id));
    let names: Vec<_> = sections("a\n## b\n~~~\n## c\n~~~\n## d\n")
        .into_iter()
        .map(|(title, _)| title)
        .collect();
    assert_eq!(names, ["", "b", "d"]);
}

#[test]
fn checks_rubrics_and_retired_skills_open_as_cards() {
    let checks =
        r#"{"checks":{"thread":[{"path":"a.md","contains":["linen"],"excludes":["glue"]}]}}"#;
    let shown = texts("patches/checks.json", DocumentKind::Verification, checks);
    expect(
        &shown,
        &[
            "thread",
            "a.md",
            tr_views!(must_contain),
            "linen",
            tr_views!(must_exclude),
            "glue",
        ],
    );
    let rubric = "criteria:\n-·id:·spine\n··name:·Strong\n··applies_to:·[album]\n··levels:·[weak,·flat]\n··reasons:·[loose]\n";
    let shown = texts("rubrics/q.yaml", DocumentKind::Rubric, rubric);
    expect(
        &shown,
        &[
            "Strong", "spine", "album", "1", "weak", "2", "flat", "loose",
        ],
    );
    let retired = "meta:·{owner:·binder}\nskills:\n··glue:·{decision:·retire,·intent:·Hold,·why:·Cracks,·need_lives_in:·sew}\n··stamp:·{decision:·keep}\n";
    let shown = texts("retired-skills.yaml", DocumentKind::RetiredSkills, retired);
    expect(
        &shown,
        &["glue", "Hold", "Cracks", "sew", "retire", "keep", "stamp"],
    );
}

#[test]
fn every_catalog_file_opens_on_its_own_layout() {
    let kind = DocumentKind::CatalogManifest;
    let policy = r#"{"profiles":[{"id":"daily","members":[{"ref":"binding","kind":"loadout"}]}],
        "hostGlobalProject":{"hosts":{"desk":{"members":[{"ref":"covers"}]}}},"mode":"strict"}"#;
    let shown = texts("policy.json", kind, policy);
    expect(
        &shown,
        &[
            tr!(profiles),
            "daily",
            "binding",
            "desk",
            "covers",
            "strict",
        ],
    );
    let hosts = r#"[{"id":"desk","label":"Front","harnesses":["writer"]}]"#;
    let shown = texts("fleet-hosts.json", kind, hosts);
    expect(&shown, &[tr_views!(hosts), "Front", "writer"]);
    let seats = r#"{"defaultLoadouts":["binding"],"advisers":[{"id":"a","name":"Ann","loadouts":["covers"]}]}"#;
    let shown = texts("advisers.json", kind, seats);
    expect(&shown, &["Ann", "covers", "binding"]);
    let registries = r#"{"registries":[{"id":"main","type":"git","url":"u","enabled":false}]}"#;
    let shown = texts("registries.json", kind, registries);
    expect(&shown, &["main", "git", tr_views!(disabled)]);
    let other = r#"{"limit":4,"shelves":[{"id":"top","items":[{"name":"glue"}]}]}"#;
    let shown = texts("other.json", kind, other);
    expect(&shown, &["limit", "4", "shelves", "top", "glue"]);
    let shown = texts("broken.json", kind, "{\"a\":");
    expect(&shown, &[tr_views!(not_readable), tr_remote!(open_source)]);
    assert!(
        !shown.iter().any(|text| text.contains("{\"a\"")),
        "{shown:?}"
    );
}

#[test]
fn an_unclosed_front_matter_keeps_its_page_readable() {
    let text = "---\nowner:·binder\n\nKept";
    let shown = texts("standing/open.md", DocumentKind::StandingRule, text);
    assert!(shown.iter().any(|text| text.contains("Kept")), "{shown:?}");
    let body = crate::workflow_text::body;
    assert_eq!(body("---\na"), "---\na");
    assert_eq!(body("---\na\n---"), "");
    assert_eq!(body("---\na\n---\nb"), "b");
}

#[test]
fn each_coverage_file_lists_only_its_own_upstreams() {
    let kind = DocumentKind::SkillCoverage;
    let (mut snapshot, first) = page("one/skill-coverage.json", kind, "{}");
    let (other, second) = page("two/skill-coverage.json", kind, "{}");
    let (bare, third) = page("three/skill-coverage.json", kind, "{\"spare\":\"kept\"}");
    for extra in [other, bare] {
        snapshot.files.extend(extra.files);
        snapshot.documents.extend(extra.documents);
    }
    for (file, name) in [(&first, "needles"), (&second, "threads")] {
        snapshot.skill_coverage.push(SkillCoverageRecord {
            file: Some(file.clone()),
            tracked: vec![TrackedUpstream {
                loadout: name.into(),
                url: name.into(),
                pin: "v1".into(),
                root: name.into(),
            }],
            ignored: vec![],
        });
    }
    for (file, is_first, is_second) in [
        (&first, true, false),
        (&second, false, true),
        (&third, false, false),
    ] {
        let shown = Stage::new().texts(|ui, theme| document_page(ui, &snapshot, file, theme));
        let has = |name: &str| shown.iter().any(|text| text == name);
        assert_eq!((has("needles"), has("threads")), (is_first, is_second));
    }
}

#[test]
fn a_scope_badge_opens_its_scope() {
    let (snapshot, id) = page("standing/tone.md", DocumentKind::StandingRule, "Text");
    let event = Stage::new().press((tr_remote!(scope_global), 1), |ui, theme| {
        document_page(ui, &snapshot, &id, theme)
    });
    assert_eq!(event, Some(UiEvent::OpenScope(Scope::Global)));
}
