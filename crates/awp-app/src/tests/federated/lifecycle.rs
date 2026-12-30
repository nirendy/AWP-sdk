use super::*;
use crate::scope::Relation;

#[test]
fn a_partial_save_survives_an_older_refresh() {
    let (scratch, mut stage) = opened();
    stage.act(Action::Refresh);
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let added = "notes/own/added.awp";
    session(&mut stage.app.studio).edit(&FileId::new(added), spaced("module·added\n"));
    let draft = stage.append(LOCAL, "");
    fs::write(scratch.0.join(LOCAL), spaced("module·outside\n")).unwrap();
    stage.act(Action::SaveAll);
    assert_eq!(
        stage.app.studio.notice,
        Some(Notice::Conflict(ids(&[LOCAL])))
    );
    assert_eq!(scratch.read(added), spaced("module·added\n"));
    stage.settle();
    assert_eq!(stage.content(added), spaced("module·added\n"));
    assert_eq!(stage.content(LOCAL), draft);
    assert_eq!(stage.dirty(), ids(&[LOCAL]));
}

#[test]
fn a_proposal_outlives_other_changes_until_it_is_dismissed() {
    let (scratch, mut stage) = opened();
    let text = stage.append(SKIM, "Notes");
    stage.prepare(Action::SaveAll);
    stage.confirm_publish();
    stage.settle_publish();
    stage.act(Action::Publish(PublishAction::Close));
    stage.settle();
    assert_eq!(stage.content(SKIM), text);

    let changed = [skill("skim").as_str(), "Elsewhere\n"].concat();
    push(&scratch.0, &changed);
    stage.act(Action::Refresh);
    stage.settle();
    assert_eq!(stage.content(SKIM), changed);
    let proposals = session(&mut stage.app.studio).proposals();
    assert_eq!(proposals.len(), 1);
    assert_eq!(proposals[0].submitted_content, text);
    assert!(stage.dirty().is_empty());

    stage.app.studio.tab = CenterTab::Source;
    stage.show(SKIM);
    stage.press_text(tr_remote!(dismiss_proposal));
    assert!(session(&mut stage.app.studio).proposals().is_empty());
    assert_eq!(stage.content(SKIM), changed);
}

#[test]
fn a_dismissed_proposal_shows_the_source_again() {
    let (_scratch, mut stage) = opened();
    let upstream = stage.content(SKIM).to_owned();
    stage.append(SKIM, "Notes");
    stage.prepare(Action::SaveAll);
    stage.confirm_publish();
    stage.settle_publish();
    stage.act(Action::Publish(PublishAction::Close));
    stage.settle();
    let proposal = session(&mut stage.app.studio).proposals()[0].clone();
    stage.act(Action::DropProposal(proposal));
    assert_eq!(stage.content(SKIM), upstream);
    assert!(stage.dirty().is_empty());
}

#[test]
fn a_closed_preview_never_reopens_the_window() {
    let (_scratch, mut stage) = opened();
    stage.append(TONE, "Edited");
    stage.act(Action::SaveAll);
    assert!(stage.app.studio.publish.preparing);
    stage.act(Action::Publish(PublishAction::Close));
    for _ in 0..20 {
        stage.frame(Vec::new());
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(!stage.app.studio.publish.open);
    assert!(stage.previews().is_empty());
}

#[test]
fn every_federated_item_renders_in_every_tab_and_scope() {
    let (_scratch, mut stage) = opened();
    let snapshot = &session(&mut stage.app.studio).snapshot;
    let symbols = snapshot.symbols.iter();
    let symbols = symbols.map(|symbol| UiEvent::Select(symbol.id.clone()));
    let documents = snapshot.documents.iter();
    let documents = documents.map(|document| UiEvent::OpenDocument(document.id.clone()));
    let mut actions: Vec<_> = symbols.chain(documents).map(Action::Ui).collect();
    let owners = [
        Scope::Global,
        Scope::Project(snapshot.projects[0].id.clone()),
        Scope::Adviser(snapshot.advisers[0].id.clone()),
        Scope::Loadout(snapshot.loadouts[0].id.clone()),
    ];
    let views = owners.map(|scope| Filter::owned_by(scope, snapshot));
    let received = views.iter();
    let received = received.map(|view| view.related(Relation::Receives, snapshot));
    let received: Vec<_> = received.collect();
    let views = views.into_iter().chain(received).chain([Filter::default()]);
    for filter in views {
        stage.act(Action::Filter(filter));
        for section in Section::all() {
            stage.act(Action::Section(section));
            stage.frame(Vec::new());
        }
    }
    actions.push(Action::Section(Section::Tenets));
    for action in actions {
        stage.act(action);
        for tab in CenterTab::ALL {
            stage.app.studio.tab = tab;
            stage.frame(Vec::new());
        }
    }
}
