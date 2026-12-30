use awp_core::*;
use awp_workspace::{ReceiverTokenImpact, compare_delivery, preview_publish_impact, reanalyze};
use std::collections::BTreeMap;

const DESK: &str = r#"module press
project Desk { profiles "Everyday" }
"#;
const BOOK: &str = r#"module book
skill Draft : prompt { trigger "Check a draft." body "List the claims." }
loadout Review { include Draft }
"#;
const TEAM: &str = r#"module press.team
profile Everyday { harness "a" include book.Review }
"#;

fn read(files: &[(&str, &str)]) -> WorkspaceSnapshot {
    let files = files.iter();
    let files = files.map(|&(path, text)| SourceFile::local(FileId::new(path), path, text, 1));
    reanalyze(&WorkspaceSnapshot {
        files: files.collect(),
        ..Default::default()
    })
}

fn team() -> WorkspaceSnapshot {
    let snapshot = read(&[("desk.awp", DESK), ("book.awp", BOOK), ("team.awp", TEAM)]);
    assert_eq!(snapshot.stats.error_count, 0, "{:?}", snapshot.diagnostics);
    snapshot
}

fn drafted(file: &str, text: &str) -> Vec<ReceiverTokenImpact> {
    let drafts = BTreeMap::from([(FileId::new(file), text.to_owned())]);
    preview_publish_impact(&team(), &drafts)
}

fn sizes(impacts: &[ReceiverTokenImpact], receiver: &str) -> (DeliveredTokens, DeliveredTokens) {
    let mut found = impacts.iter();
    let found = found.find(|item| item.receiver.id().ends_with(receiver));
    let found = found.unwrap_or_else(|| panic!("{receiver} {impacts:?}"));
    (found.before, found.after)
}

#[test]
fn a_removed_profile_is_absent_and_the_project_that_needs_it_is_unresolved() {
    let impacts = drafted("team.awp", "module press.team\n");
    let (before, after) = sizes(&impacts, "profile:everyday");
    assert!(matches!(before, DeliveredTokens::Known(1..)));
    assert_eq!(after, DeliveredTokens::Absent);
    let (before, after) = sizes(&impacts, "project:desk");
    assert!(matches!(before, DeliveredTokens::Known(1..)));
    assert_eq!(after, DeliveredTokens::Unresolved);
    assert!(impacts.iter().all(|item| !item.over_budget));
}

#[test]
fn a_draft_that_cannot_be_read_leaves_every_receiver_it_feeds_unresolved() {
    let broken = BOOK.replace("loadout Review {", "loadout Review {{");
    let after = read(&[
        ("desk.awp", DESK),
        ("book.awp", &broken),
        ("team.awp", TEAM),
    ]);
    let impacts = compare_delivery(&team(), &after);
    for receiver in ["loadout:review", "profile:everyday"] {
        let (before, after) = sizes(&impacts, receiver);
        assert!(matches!(before, DeliveredTokens::Known(1..)), "{receiver}");
        assert_eq!(after, DeliveredTokens::Unresolved, "{receiver}");
    }
    let repaired = compare_delivery(&after, &team());
    let (before, after) = sizes(&repaired, "loadout:review");
    assert_eq!(before, DeliveredTokens::Unresolved);
    assert!(matches!(after, DeliveredTokens::Known(1..)));
}
