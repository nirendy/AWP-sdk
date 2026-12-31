use super::*;

pub(super) fn schema(kind: SymbolKind) -> (&'static [&'static str], &'static [&'static str]) {
    use SymbolKind::*;
    match kind {
        Module | Policy | Adviser => (&[], &[]),
        Project => (
            &[],
            &[
                "title",
                "description",
                "depends_on",
                "related_to",
                "repositories",
                "loadouts",
                "profiles",
            ],
        ),
        Vision => (
            &["statement"],
            &[
                "from",
                "status",
                "priority",
                "confidence",
                "review_by",
                "review_when",
                "owner",
                "terms",
            ],
        ),
        Decision => (
            &["title"],
            &[
                "area",
                "summary",
                "serves",
                "tensions",
                "upstream",
                "status",
                "priority",
                "confidence",
                "review_by",
                "review_trigger",
                "terms",
            ],
        ),
        SoftwarePatch => (
            &["target_software", "why"],
            &[
                "scope",
                "until",
                "bug_premise",
                "status",
                "priority",
                "confidence",
                "review_by",
            ],
        ),
        Premise => (
            &["statement"],
            &[
                "when_false",
                "status",
                "priority",
                "confidence",
                "review_when",
                "review_by",
                "terms",
                "owner",
            ],
        ),
        Principle => (
            &["rule"],
            &[
                "prefers",
                "over",
                "frame",
                "ref",
                "standalone",
                "status",
                "priority",
                "confidence",
                "review_when",
                "review_by",
                "terms",
            ],
        ),
        Outcome => (&["check", "evidence"], &[]),
        Bundle => (&[], &["use", "prove"]),
        Term => (&["definition"], &["label", "avoid", "related", "imports"]),
        Guard => (
            &["prevents", "mode", "runs_at"],
            &[
                "check",
                "serves",
                "tensions",
                "status",
                "confidence",
                "review_when",
                "review_by",
                "terms",
                "baseline",
                "priority",
            ],
        ),
        Skill => (
            &[],
            &[
                "extends",
                "trigger",
                "terms",
                "title",
                "description",
                "goal",
                "use",
                "drop",
                "prove",
                "phase",
                "route",
                "escalate",
                "attach",
                "note",
                "body",
            ],
        ),
        Workflow => (&["step"], &["title", "goal", "use", "from", "terms"]),
        Loadout => (&[], &["extends", "include", "exclude", "use", "policies"]),
        Profile => (
            &["harness", "include"],
            &["extends", "exclude", "always_on_budget"],
        ),
        Overlay => (
            &["upstream", "pin", "path", "mode", "compiles_to"],
            &["drops"],
        ),
    }
}

impl Parser {
    pub(super) fn names(&mut self, stops: &[&str]) -> Parse<Vec<Token>> {
        let mut names = vec![self.symbol(true)?];
        while self.at(Kind::Word) && !stops.contains(&self.current().text.as_str()) {
            names.push(self.symbol(true)?);
        }
        Ok(names)
    }

    fn identifiers(&mut self, stops: &[&str]) -> Parse<Vec<Token>> {
        let mut found = Vec::new();
        while self.at(Kind::Text)
            || (self.at(Kind::Word) && !stops.contains(&self.current().text.as_str()))
        {
            found.push(if self.at(Kind::Text) {
                self.literal()?
            } else {
                self.symbol(true)?
            });
        }
        if found.is_empty() {
            return self.fail("Expected a symbol or a quoted ID");
        }
        Ok(found)
    }

    fn literals(&mut self) -> Parse<Vec<Token>> {
        let mut strings = vec![self.literal()?];
        while self.at(Kind::Text) {
            strings.push(self.literal()?);
        }
        Ok(strings)
    }

    pub(super) fn fields(&mut self, kind: SymbolKind, fields: &mut Fields) -> Parse<()> {
        let (required, optional) = schema(kind);
        let stops = [required, optional].concat();
        while !self.at(Kind::Close) {
            if self.at(Kind::End) {
                return self.fail("Expected '}'");
            }
            let key = self.current().text.as_str();
            if !self.at(Kind::Word) || !stops.contains(&key) {
                return self.fail(format!("Unexpected field {key:?} in {kind}"));
            }
            if fields.values.contains_key(key)
                && !matches!(
                    key,
                    "use"
                        | "drop"
                        | "prove"
                        | "from"
                        | "serves"
                        | "tensions"
                        | "include"
                        | "exclude"
                        | "avoid"
                        | "harness"
                        | "escalate"
                        | "attach"
                        | "phase"
                        | "route"
                        | "note"
                        | "step"
                        | "drops"
                )
            {
                return self.fail(format!("Repeated field {key}"));
            }
            let key = self.bump();
            let mut values = Vec::new();
            match key.text.as_str() {
                "use" | "drop" | "prove" | "from" | "serves" | "tensions" | "include" => {
                    values = self.names(&stops)?;
                }
                "depends_on" | "related_to" | "loadouts" | "profiles" | "repositories"
                | "policies" => {
                    if self.at(Kind::Colon) {
                        self.bump();
                    }
                    if self.at(Kind::ListOpen) {
                        self.bump();
                        while !self.at(Kind::ListClose) {
                            values.push(if self.at(Kind::Text) {
                                self.literal()?
                            } else {
                                self.symbol(true)?
                            });
                        }
                        self.bump();
                    } else if self.at(Kind::Text) {
                        values = self.literals()?;
                    } else {
                        values = self.names(&stops)?;
                    }
                }
                "exclude" => values = self.identifiers(&stops)?,
                "compiles_to" | "bug_premise" | "extends" => values.push(self.symbol(true)?),
                "related" | "imports" | "terms" => values = self.names(&stops)?,
                "upstream" if kind == SymbolKind::Decision => values = self.names(&stops)?,
                "review_by" => {
                    let date = if self.at(Kind::Word) {
                        self.bump()
                    } else {
                        self.literal()?
                    };
                    if !valid_review_date(&date.text) {
                        return self.fail("Expected a calendar date in YYYY-MM-DD format");
                    }
                    values.push(date);
                }
                "scope" => {
                    fields.patch_scope = Some(if self.eat("global") {
                        SoftwarePatchScope::Global
                    } else if self.eat("repo") {
                        SoftwarePatchScope::Repo {
                            repo: self.literal()?.text,
                        }
                    } else if self.eat("project") {
                        let Ok(project) = self.literal()?.text.parse() else {
                            return self.fail("Expected a canonical project ID");
                        };
                        SoftwarePatchScope::Project { project }
                    } else {
                        return self.fail("Expected global, project or repo");
                    });
                }
                "harness" | "avoid" | "attach" | "escalate" => values = self.literals()?,
                "always_on_budget" => fields.budget = Some(self.number()?),
                "standalone" => {
                    if fields.grounding.is_some() {
                        return self.fail("A standalone principle cannot have a from clause");
                    }
                }
                "priority" | "confidence" => {
                    let Ok(value) = u8::try_from(self.number()?) else {
                        return self.fail("Expected a value from 0 to 255");
                    };
                    if key.text == "priority" {
                        fields.priority = Some(value);
                    } else if !valid_confidence(value) {
                        return self.fail("Expected a confidence from 0 to 100");
                    } else {
                        fields.confidence = Some(value);
                    }
                }
                "status" => {
                    let status = choice(&self.current().text);
                    if !self.at(Kind::Word)
                        || matches!(status, None | Some(PremiseStatus::Unspecified))
                        || (status == Some(PremiseStatus::Falsified) && kind != SymbolKind::Premise)
                    {
                        return self.fail("Expected a valid approval status");
                    }
                    fields.status = status;
                    self.bump();
                }
                "frame" => {
                    fields.frame = Some(if self.eat("positive") {
                        FramingMode::PositiveOnly
                    } else if self.eat("balanced") {
                        FramingMode::Balanced
                    } else {
                        return self.fail("Expected positive or balanced");
                    });
                }
                "evidence" => fields.evidence = Some(self.enumeration("an evidence kind")?),
                "mode" if kind == SymbolKind::Guard => {
                    fields.guard_mode = Some(self.enumeration("a guard mode")?);
                }
                "mode" => {
                    fields.overlay_mode = Some(self.enumeration("as_is, patched or tenet_overlay")?)
                }
                "phase" => fields
                    .phases
                    .push(self.phase(&key.span, &mut fields.prose)?),
                "route" => fields
                    .routes
                    .push(self.route(&key.span, &mut fields.prose)?),
                "note" => fields.notes.push(self.note(&key.span, &mut fields.prose)?),
                "step" => fields.steps.push(self.step(&key.span, &mut fields.prose)?),
                "drops" => {
                    let item = self.literal()?.text;
                    if !self.eat("because") {
                        return self.fail("Expected because before the reason for the drop");
                    }
                    let reason = self.literal()?.text;
                    fields.drops.push(IntentionalDrop {
                        item,
                        reason,
                        span: through(&key.span, &self.previous),
                    });
                }
                _ => values.push(self.literal()?),
            }
            if matches!(
                key.text.as_str(),
                "rule"
                    | "prefers"
                    | "title"
                    | "description"
                    | "goal"
                    | "trigger"
                    | "body"
                    | "escalate"
            ) {
                fields
                    .prose
                    .extend(values.iter().map(|token| token.span.clone()));
            }
            fields.values.entry(key.text).or_default().extend(values);
        }
        if fields.frame != Some(FramingMode::PositiveOnly)
            && let Some(over) = fields.list("over").first()
        {
            fields.prose.push(over.span.clone());
        }
        if fields.values.contains_key("extends") {
            return Ok(());
        }
        if kind == SymbolKind::Loadout
            && fields.list("include").is_empty()
            && fields.list("policies").is_empty()
        {
            return self.fail("Missing include or policies in loadout");
        }
        for &key in required {
            if !fields.values.contains_key(key) {
                return self.fail(format!("Missing {key} in {kind}"));
            }
        }
        Ok(())
    }

    fn prose(&mut self, spans: &mut Vec<Span>) -> Parse<String> {
        let token = self.literal()?;
        spans.push(token.span);
        Ok(token.text)
    }

    fn phase(&mut self, start: &Span, spans: &mut Vec<Span>) -> Parse<Phase> {
        let order = self.number()?;
        let symbol = self.symbol(false)?.text;
        self.take(Kind::Open, "'{'")?;
        let instruction = self.prose(spans)?;
        let exit_gate = self.eat("exit").then(|| self.prose(spans)).transpose()?;
        let end = self.take(Kind::Close, "'}'")?;
        Ok(Phase {
            order,
            symbol,
            instruction,
            exit_gate,
            span: through(start, &end.span),
        })
    }

    fn route(&mut self, start: &Span, spans: &mut Vec<Span>) -> Parse<PendingRoute> {
        let when = self.prose(spans)?;
        self.take(Kind::Arrow, "'->'")?;
        let action = self.enumeration("invoke, consult or tell_user")?;
        let target = self.symbol(true)?;
        let span = through(start, &target.span);
        Ok(PendingRoute {
            when,
            action,
            target,
            span,
        })
    }

    fn note(&mut self, start: &Span, spans: &mut Vec<Span>) -> Parse<SkillNote> {
        let title = self.prose(spans)?;
        self.take(Kind::Open, "'{'")?;
        let mut lines = vec![self.prose(spans)?];
        while self.at(Kind::Text) {
            lines.push(self.prose(spans)?);
        }
        let end = self.take(Kind::Close, "'}'")?;
        Ok(SkillNote {
            title,
            lines,
            span: through(start, &end.span),
        })
    }

    fn step(&mut self, start: &Span, spans: &mut Vec<Span>) -> Parse<PendingStep> {
        let order = self.number()?;
        let symbol = self.symbol(false)?.text;
        self.take(Kind::Open, "'{'")?;
        let mut title = None;
        let mut skill = None;
        let mut manual_gate = false;
        let mut next = Vec::new();
        while !self.at(Kind::Close) {
            if title.is_none() && self.eat("title") {
                title = Some(self.prose(spans)?);
            } else if skill.is_none() && self.eat("skill") {
                skill = Some(self.symbol(true)?);
            } else if !manual_gate && self.eat("manual") {
                manual_gate = true;
            } else if self.eat("next") {
                next.extend(self.names(&["title", "skill", "manual", "next"])?);
            } else {
                return self.fail("Expected title, skill, manual, next or '}'");
            }
        }
        let Some(title) = title else {
            return self.fail("Missing step title");
        };
        let end = self.bump();
        let step = WorkflowStep {
            note: None,
            tenets: vec![],
            entry: Default::default(),
            loadout: Default::default(),
            triggers: Default::default(),
            overlay: None,
            skill_ref: Default::default(),
            order,
            symbol,
            title,
            skill: None,
            manual_gate,
            next: next.iter().map(|name| name.text.clone()).collect(),
            span: through(start, &end.span),
        };
        Ok(PendingStep { step, skill, next })
    }
}
