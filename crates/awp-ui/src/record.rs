const DEEPEST: usize = 48;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Node {
    Text(String),
    List(Vec<Node>),
    Map(Vec<(String, Node)>),
}

static NOTHING: Node = Node::Text(String::new());

impl Node {
    pub fn parse(source: &str) -> Option<Self> {
        let text = source.trim_start_matches('\u{feff}').trim();
        if text.starts_with(['{', '[']) {
            let mut flow = Flow { rest: text };
            let node = flow.value(0)?;
            flow.skip();
            return flow.rest.is_empty().then_some(node);
        }
        let mut lines: Vec<_> = source.lines().map(Line::new).collect();
        if let Some(first) = lines.iter().position(|line| !line.is_blank())
            && lines[first].text == "---"
        {
            lines.drain(..=first);
        }
        let end = lines
            .iter()
            .position(|line| line.indent == 0 && matches!(line.text, "---" | "..."));
        lines.truncate(end.unwrap_or(lines.len()));
        let mut block = Block { lines, at: 0 };
        let node = block.value(0, 0)?;
        block.next().is_none().then_some(node)
    }

    pub fn get(&self, key: &str) -> &Node {
        self.entries()
            .iter()
            .find(|(name, _)| name == key)
            .map_or(&NOTHING, |(_, node)| node)
    }

    pub fn entries(&self) -> &[(String, Node)] {
        match self {
            Self::Map(entries) => entries,
            _ => &[],
        }
    }

    pub fn items(&self) -> &[Node] {
        match self {
            Self::List(items) => items,
            _ => &[],
        }
    }

    pub fn text(&self) -> &str {
        match self {
            Self::Text(text) => text,
            _ => "",
        }
    }

    pub fn first(&self, keys: &[&str]) -> &str {
        let mut texts = keys.iter().map(|key| self.get(key).text());
        texts.find(|text| !text.is_empty()).unwrap_or_default()
    }

    pub fn texts(&self) -> Vec<&str> {
        match self {
            Self::Text(text) if text.is_empty() => Vec::new(),
            Self::Text(text) => vec![text],
            Self::List(items) => items.iter().flat_map(Self::texts).collect(),
            Self::Map(_) => Vec::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        match self {
            Self::Text(text) => text.is_empty(),
            Self::List(items) => items.is_empty(),
            Self::Map(entries) => entries.is_empty(),
        }
    }

    pub fn named(&self) -> Vec<(&str, &Node)> {
        match self {
            Self::Map(entries) => entries
                .iter()
                .map(|(key, node)| (key.as_str(), node))
                .collect(),
            Self::List(items) => items
                .iter()
                .map(|item| (item.first(&["id", "name", "title", "path"]), item))
                .collect(),
            Self::Text(_) => Vec::new(),
        }
    }
}

struct Flow<'a> {
    rest: &'a str,
}

impl Flow<'_> {
    fn skip(&mut self) {
        loop {
            self.rest = self.rest.trim_start();
            if !self.rest.starts_with('#') {
                return;
            }
            self.rest = self.rest.split_once('\n').map_or("", |(_, rest)| rest);
        }
    }

    fn eat(&mut self, mark: char) -> bool {
        self.skip();
        let rest = self.rest.strip_prefix(mark);
        self.rest = rest.unwrap_or(self.rest);
        rest.is_some()
    }

    fn value(&mut self, depth: usize) -> Option<Node> {
        if depth > DEEPEST {
            return None;
        }
        if self.eat('{') {
            let mut entries = Vec::new();
            while !self.eat('}') {
                let key = self.scalar()?;
                let value = if self.eat(':') {
                    self.value(depth + 1)?
                } else {
                    NOTHING.clone()
                };
                entries.push((key, value));
                if !self.eat(',') && !self.rest.starts_with('}') {
                    return None;
                }
            }
            return Some(Node::Map(entries));
        }
        if self.eat('[') {
            let mut items = Vec::new();
            while !self.eat(']') {
                items.push(self.value(depth + 1)?);
                if !self.eat(',') && !self.rest.starts_with(']') {
                    return None;
                }
            }
            return Some(Node::List(items));
        }
        self.scalar().map(Node::Text)
    }

    fn scalar(&mut self) -> Option<String> {
        self.skip();
        if self.rest.starts_with(['"', '\'']) {
            let (text, rest) = quoted(self.rest)?;
            self.rest = rest;
            return Some(text);
        }
        let mut end = self.rest.len();
        let mut letters = self.rest.char_indices().peekable();
        while let Some((at, letter)) = letters.next() {
            let next = letters.peek().map(|(_, next)| *next);
            let ends_key = letter == ':'
                && next.is_none_or(|next| next.is_whitespace() || ",]}[{\"'".contains(next));
            if ends_key || matches!(letter, ',' | ']' | '}') {
                end = at;
                break;
            }
        }
        let text = self.rest[..end].split_whitespace().collect::<Vec<_>>();
        self.rest = &self.rest[end..];
        Some(plain(&text.join(" ")))
    }
}

fn plain(text: &str) -> String {
    match text {
        "null" | "~" => String::new(),
        text => text.to_owned(),
    }
}

fn unit(letters: &mut impl Iterator<Item = (usize, char)>) -> Option<u16> {
    let digits = (0..4).try_fold(0, |code, _| {
        Some(code * 16 + letters.next()?.1.to_digit(16)?)
    });
    u16::try_from(digits?).ok()
}

fn quoted(source: &str) -> Option<(String, &str)> {
    let mark = source.chars().next()?;
    let mut text = String::new();
    let mut letters = source.char_indices().skip(1).peekable();
    while let Some((at, letter)) = letters.next() {
        if letter == mark {
            if mark == '\'' && letters.next_if(|(_, next)| *next == mark).is_some() {
                text.push(mark);
                continue;
            }
            return Some((text, &source[at + 1..]));
        }
        if letter == '\\' && mark == '"' {
            let (_, escaped) = letters.next()?;
            match escaped {
                'n' => text.push('\n'),
                't' => text.push('\t'),
                'r' => {}
                'u' => {
                    let first = unit(&mut letters)?;
                    let mut ahead = letters.clone();
                    let is_next = ahead.next().is_some_and(|(_, next)| next == '\\')
                        && ahead.next().is_some_and(|(_, next)| next == 'u');
                    let second = is_next.then(|| unit(&mut ahead)).flatten();
                    let pair = [first, second.unwrap_or_default()];
                    match char::decode_utf16(pair).next() {
                        Some(Ok(letter)) => {
                            if letter.len_utf16() == 2 {
                                letters = ahead;
                            }
                            text.push(letter);
                        }
                        _ => text.push(char::REPLACEMENT_CHARACTER),
                    }
                }
                '\n' => while letters.next_if(|(_, next)| next.is_whitespace()).is_some() {},
                other => text.push(other),
            }
        } else if letter == '\n' {
            let kept = text.trim_end().len();
            text.truncate(kept);
            text.push(' ');
            while letters.next_if(|(_, next)| next.is_whitespace()).is_some() {}
        } else {
            text.push(letter);
        }
    }
    None
}

#[derive(Clone, Copy)]
struct Line<'a> {
    raw: &'a str,
    indent: usize,
    text: &'a str,
}

impl<'a> Line<'a> {
    fn new(raw: &'a str) -> Self {
        let text = raw.trim_start_matches(' ');
        Self {
            raw,
            indent: raw.len() - text.len(),
            text: text.trim_end(),
        }
    }

    fn is_blank(&self) -> bool {
        self.text.is_empty() || self.text.starts_with('#')
    }
}

fn uncommented(text: &str) -> &str {
    let mut marks = text.match_indices('#').map(|(at, _)| at);
    let cut = marks.find(|&at| at == 0 || text[..at].ends_with([' ', '\t']));
    text[..cut.unwrap_or(text.len())].trim_end()
}

fn keyed(text: &str) -> Option<(String, &str)> {
    if text.starts_with(['"', '\'']) {
        let (key, rest) = quoted(text)?;
        let rest = rest.trim_start().strip_prefix(':')?;
        return Some((key, rest.trim_start()));
    }
    if text.starts_with(['[', '{', '#', '|', '>']) {
        return None;
    }
    let mut marks = text.match_indices(':').map(|(at, _)| at);
    let at = marks.find(|&at| text[at + 1..].is_empty() || text[at + 1..].starts_with(' '))?;
    let key = text[..at].trim_end();
    (!key.contains(" #")).then(|| (key.to_owned(), text[at + 1..].trim_start()))
}

fn item(text: &str) -> Option<&str> {
    let rest = text.strip_prefix('-')?;
    (rest.is_empty() || rest.starts_with(' ')).then_some(rest)
}

struct Block<'a> {
    lines: Vec<Line<'a>>,
    at: usize,
}

impl<'a> Block<'a> {
    fn next(&mut self) -> Option<Line<'a>> {
        while self.lines.get(self.at)?.is_blank() {
            self.at += 1;
        }
        self.lines.get(self.at).copied()
    }

    fn value(&mut self, least: usize, depth: usize) -> Option<Node> {
        if depth > DEEPEST {
            return None;
        }
        let Some(line) = self.next().filter(|line| line.indent >= least) else {
            return Some(NOTHING.clone());
        };
        if item(line.text).is_some() {
            return self.list(line.indent, depth);
        }
        if keyed(line.text).is_some() {
            return self.map(line.indent, depth);
        }
        self.at += 1;
        self.scalar(line.text, least)
    }

    fn list(&mut self, indent: usize, depth: usize) -> Option<Node> {
        let mut items = Vec::new();
        while let Some(line) = self.next().filter(|line| line.indent == indent) {
            let Some(rest) = item(line.text) else { break };
            let text = rest.trim_start();
            if uncommented(text).is_empty() {
                self.at += 1;
                items.push(self.value(indent + 1, depth + 1)?);
            } else if item(text).is_some() || keyed(text).is_some() {
                let shift = line.text.len() - text.len();
                self.lines[self.at] = Line {
                    raw: line.raw,
                    indent: indent + shift,
                    text,
                };
                items.push(self.value(indent + 1, depth + 1)?);
            } else {
                self.at += 1;
                items.push(self.scalar(text, indent + 1)?);
            }
        }
        Some(Node::List(items))
    }

    fn map(&mut self, indent: usize, depth: usize) -> Option<Node> {
        let mut entries = Vec::new();
        while let Some(line) = self.next().filter(|line| line.indent == indent) {
            if item(line.text).is_some() {
                break;
            }
            let (key, rest) = keyed(line.text)?;
            self.at += 1;
            let node = if uncommented(rest).is_empty() {
                let is_list = |line: &Line<'_>| line.indent == indent && item(line.text).is_some();
                let least = indent + usize::from(!self.next().as_ref().is_some_and(is_list));
                self.value(least, depth + 1)?
            } else {
                self.scalar(rest, indent + 1)?
            };
            entries.push((key, node));
        }
        Some(Node::Map(entries))
    }

    fn scalar(&mut self, first: &str, least: usize) -> Option<Node> {
        if first.starts_with(['|', '>']) {
            return Some(Node::Text(self.literal(first.starts_with('>'), least)));
        }
        if !first.starts_with(['[', '{', '"', '\'']) {
            let mut words = vec![uncommented(first)];
            while let Some(line) = self.next().filter(|line| line.indent >= least) {
                words.push(uncommented(line.text));
                self.at += 1;
            }
            return Some(Node::Text(plain(&words.join(" "))));
        }
        let mut text = first.to_owned();
        loop {
            let mut flow = Flow { rest: &text };
            if let Some(node) = flow.value(0) {
                flow.skip();
                return flow.rest.is_empty().then_some(node);
            }
            let line = self.lines.get(self.at)?;
            self.at += 1;
            text.push('\n');
            text.push_str(line.text);
        }
    }

    fn literal(&mut self, is_folded: bool, least: usize) -> String {
        let mut lines: Vec<&str> = Vec::new();
        let mut margin = None;
        while let Some(line) = self.lines.get(self.at) {
            if line.text.is_empty() {
                lines.push("");
            } else if line.indent >= least {
                let margin = *margin.get_or_insert(line.indent);
                lines.push(line.raw.get(margin..).unwrap_or(line.text));
            } else {
                break;
            }
            self.at += 1;
        }
        let text = lines.join("\n");
        let text = text.trim_end();
        if !is_folded {
            return text.to_owned();
        }
        let parts = text.split("\n\n").map(|part| part.replace('\n', " "));
        parts.collect::<Vec<_>>().join("\n")
    }
}
