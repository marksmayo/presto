//! Reads the YAML of flow files and `config.yaml`. What it takes and what it makes of it is
//! libyaml's and serde_yaml's, which it replaced (both no longer maintained, and ~60 KB of the
//! binary): the scanner keeps libyaml's rules, and the tests check it against serde_yaml.
//! Left out: `%TAG`, and `%41` in a tag.

use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    /// A number as it prints: `0x10` is `16`, `1.50` is `1.5`.
    Number(String),
    String(String),
    Sequence(Vec<Value>),
    Mapping(Mapping),
    /// `!thing` before a value.
    Tagged(String, Box<Value>),
}

/// A map's entries in the order they were written.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mapping(pub Vec<(Value, Value)>);

/// What is wrong, and where (both from 1).
#[derive(Debug)]
pub struct Error {
    pub msg: String,
    pub line: usize,
    pub column: usize,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{} at line {} column {}", self.msg, self.line, self.column)
    }
}

impl std::error::Error for Error {}

impl Mapping {
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.0.iter().find(|(k, _)| matches!(k, Value::String(k) if k == key)).map(|(_, v)| v)
    }
}

impl<'a> IntoIterator for &'a Mapping {
    type Item = &'a (Value, Value);
    type IntoIter = std::slice::Iter<'a, (Value, Value)>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl Value {
    fn untagged(&self) -> &Value {
        match self {
            Value::Tagged(_, v) => v.untagged(),
            v => v,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self.untagged() {
            Value::String(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self.untagged() {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_sequence(&self) -> Option<&[Value]> {
        match self.untagged() {
            Value::Sequence(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_mapping(&self) -> Option<&Mapping> {
        match self.untagged() {
            Value::Mapping(m) => Some(m),
            _ => None,
        }
    }

    /// What a map has under `key`; nothing for what is not a map.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.as_mapping()?.get(key)
    }
}

/// How deep lists and maps go into each other, and how many values aliases may add up to (a few
/// lines of aliases of aliases make billions).
const MAX_DEPTH: usize = 128;
const MAX_COPIED: usize = 1_000_000;

/// Every document of `text`; an empty text is one empty document.
pub fn parse(text: &str) -> Result<Vec<Value>, Error> {
    let chars: Vec<char> = text.chars().collect();
    let located = |(at, msg): (usize, String)| {
        let before = &chars[..at.min(chars.len())];
        let line = before.iter().filter(|c| **c == '\n').count() + 1;
        Error { msg, line, column: before.iter().rev().take_while(|c| **c != '\n').count() + 1 }
    };
    if let Some(at) = chars.iter().position(|c| !matches!(c, '\t' | '\n' | '\r' | ' '..='~' | '\u{85}' | '\u{a0}'..='\u{fffd}' | '\u{10000}'..)) {
        return Err(located((at, "control characters are not allowed".into())));
    }
    let mut scanner = Scanner { text: &chars, at: 0, line: 0, column: 0, tokens: Vec::new(), keys: vec![None], indent: -1, indents: Vec::new(), key_allowed: true };
    let bad = loop {
        match scanner.fetch() {
            Ok(true) => {}
            Ok(false) => break None,
            Err(e) => break Some(e),
        }
    };
    // What is wrong before where the scanner stopped is told first.
    if let Some((at, msg)) = bad {
        scanner.tokens.push((at, Token::Bad(msg)));
    }
    Parser { tokens: scanner.tokens.into_iter().peekable(), anchors: Vec::new(), depth: 0, copied: 0 }.documents().map_err(located)
}

/// What `!!` stands for before a type's name.
const TYPES: &str = "tag:yaml.org,2002:";

/// Where (a character's index) and what.
type Bad = (usize, String);

fn bad<T>(at: usize, msg: &str) -> Result<T, Bad> {
    Err((at, msg.to_string()))
}

#[derive(PartialEq)]
enum Token {
    Directive,
    DocStart,
    DocEnd,
    End,
    BlockSeq,
    BlockMap,
    BlockEnd,
    FlowSeq,
    FlowSeqEnd,
    FlowMap,
    FlowMapEnd,
    FlowEntry,
    BlockEntry,
    Key,
    Value,
    Anchor(String),
    Alias(String),
    Tag(String),
    Scalar { text: String, plain: bool },
    Bad(String),
}

/// Where a key without a `?` may have started: a `:` later on its line makes it one.
#[derive(Clone, Copy)]
struct SimpleKey {
    /// It must be one: it starts where the map's keys do.
    required: bool,
    token: usize,
    at: usize,
    line: usize,
    column: isize,
}

struct Scanner<'a> {
    text: &'a [char],
    at: usize,
    line: usize,
    column: isize,
    tokens: Vec<(usize, Token)>,
    /// One for the block and one for each flow collection it is in.
    keys: Vec<Option<SimpleKey>>,
    indent: isize,
    indents: Vec<isize>,
    key_allowed: bool,
}

fn is_break(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

fn is_blank(c: char) -> bool {
    c == ' ' || c == '\t'
}

/// A line's end or the text's (`\0`, which no text has).
fn is_breakz(c: char) -> bool {
    is_break(c) || c == '\0'
}

fn is_blankz(c: char) -> bool {
    is_blank(c) || is_breakz(c)
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-'
}

/// Adds what a break and the empty lines after it fold to: a space for one line's end, the empty
/// lines' breaks for more.
fn fold(text: &mut String, first: &mut String, rest: &mut String) {
    if !first.starts_with('\n') {
        text.push_str(first);
    } else if rest.is_empty() {
        text.push(' ');
    }
    text.push_str(rest);
    first.clear();
    rest.clear();
}

impl Scanner<'_> {
    fn peek(&self, ahead: usize) -> char {
        self.text.get(self.at + ahead).copied().unwrap_or('\0')
    }

    fn skip(&mut self, n: usize) {
        self.at += n;
        self.column += n as isize;
    }

    fn take(&mut self) -> char {
        let c = self.peek(0);
        self.skip(1);
        c
    }

    /// Past a line's end (`\r\n` is one), which reads as `\n`; Unicode's own separators as they are.
    fn take_break(&mut self) -> char {
        let c = self.peek(0);
        self.at += if c == '\r' && self.peek(1) == '\n' { 2 } else { 1 };
        self.line += 1;
        self.column = 0;
        if matches!(c, '\u{2028}' | '\u{2029}') { c } else { '\n' }
    }

    fn in_flow(&self) -> bool {
        self.keys.len() > 1
    }

    fn push(&mut self, token: Token) {
        self.tokens.push((self.at, token));
    }

    /// `---` or `...` on its own at a line's start.
    fn document_mark(&self) -> Option<Token> {
        let c = self.peek(0);
        if self.column != 0 || self.peek(1) != c || self.peek(2) != c || !is_blankz(self.peek(3)) {
            return None;
        }
        match c {
            '-' => Some(Token::DocStart),
            '.' => Some(Token::DocEnd),
            _ => None,
        }
    }

    fn skip_line(&mut self) {
        while !is_breakz(self.peek(0)) {
            self.skip(1);
        }
    }

    fn skip_blank(&mut self) {
        loop {
            // A byte order mark (files put together may have one further on).
            if self.column == 0 && self.peek(0) == '\u{feff}' {
                self.skip(1);
            }
            while self.peek(0) == ' ' || (self.peek(0) == '\t' && (self.in_flow() || !self.key_allowed)) {
                self.skip(1);
            }
            if self.peek(0) == '#' {
                self.skip_line();
            }
            if !is_break(self.peek(0)) {
                return;
            }
            self.take_break();
            self.key_allowed |= !self.in_flow();
        }
    }

    /// The next token, and those that come with it: false once the text has ended.
    fn fetch(&mut self) -> Result<bool, Bad> {
        self.skip_blank();
        // A key is on one line, and short.
        for i in 0..self.keys.len() {
            if self.keys[i].is_some_and(|k| k.line < self.line || k.at + 1024 < self.at) {
                self.drop_key(i)?;
            }
        }
        self.unroll(self.column);
        let (c, next) = (self.peek(0), self.peek(1));
        let last = self.keys.len() - 1;
        if c == '\0' || (c == '%' && self.column == 0) {
            self.unroll(-1);
            self.drop_key(last)?;
            self.key_allowed = false;
            if c == '\0' {
                self.push(Token::End);
                return Ok(false);
            }
            let (from, at) = (self.at + 1, self.at);
            self.skip_line();
            let line: String = self.text[from..self.at].iter().collect();
            let line = line.split(" #").next().unwrap_or_default();
            if !matches!(line.split_whitespace().collect::<Vec<_>>()[..], ["YAML", "1.1" | "1.2"]) {
                return bad(at, "only a `%YAML 1.2` directive is supported");
            }
            self.tokens.push((at, Token::Directive));
            return Ok(true);
        }
        if let Some(mark) = self.document_mark() {
            self.unroll(-1);
            self.drop_key(last)?;
            self.key_allowed = false;
            self.push(mark);
            self.skip(3);
            return Ok(true);
        }
        match c {
            '[' | '{' => {
                self.save_key()?;
                self.keys.push(None);
                self.key_allowed = true;
                self.push(if c == '[' { Token::FlowSeq } else { Token::FlowMap });
                self.skip(1);
            }
            ']' | '}' => {
                self.drop_key(last)?;
                if self.in_flow() {
                    self.keys.pop();
                }
                self.key_allowed = false;
                self.push(if c == ']' { Token::FlowSeqEnd } else { Token::FlowMapEnd });
                self.skip(1);
            }
            ',' => {
                self.drop_key(last)?;
                self.key_allowed = true;
                self.push(Token::FlowEntry);
                self.skip(1);
            }
            '-' if is_blankz(next) => {
                self.start_block(Token::BlockSeq, "block sequence entries are not allowed in this context")?;
                self.drop_key(last)?;
                self.key_allowed = true;
                self.push(Token::BlockEntry);
                self.skip(1);
            }
            '?' if self.in_flow() || is_blankz(next) => {
                self.start_block(Token::BlockMap, "mapping keys are not allowed in this context")?;
                self.drop_key(last)?;
                self.key_allowed = !self.in_flow();
                self.push(Token::Key);
                self.skip(1);
            }
            ':' if self.in_flow() || is_blankz(next) => {
                if let Some(key) = self.keys[last].take() {
                    self.tokens.insert(key.token, (key.at, Token::Key));
                    self.roll(key.column, key.token, key.at, Token::BlockMap);
                    self.key_allowed = false;
                } else {
                    self.start_block(Token::BlockMap, "mapping values are not allowed in this context")?;
                    self.key_allowed = !self.in_flow();
                }
                self.push(Token::Value);
                self.skip(1);
            }
            '*' | '&' => {
                self.save_key()?;
                self.key_allowed = false;
                let at = self.at;
                self.skip(1);
                let name = self.word();
                if name.is_empty() || !(is_blankz(self.peek(0)) || "?:,]}%@`".contains(self.peek(0))) {
                    return bad(at, "an anchor's name is letters, digits, `-` and `_`");
                }
                self.tokens.push((at, if c == '*' { Token::Alias(name) } else { Token::Anchor(name) }));
            }
            '!' => {
                self.save_key()?;
                self.key_allowed = false;
                self.tag()?;
            }
            '|' | '>' if !self.in_flow() => {
                self.drop_key(last)?;
                self.key_allowed = true;
                self.block_scalar(c == '|')?;
            }
            '\'' | '"' => {
                self.save_key()?;
                self.key_allowed = false;
                self.quoted(c)?;
            }
            '\t' | '#' | '|' | '>' | '%' | '@' | '`' => return bad(self.at, "found character that cannot start any token"),
            _ => self.plain()?,
        }
        Ok(true)
    }

    /// Gives up on a key that may have started: an error where one had to be.
    fn drop_key(&mut self, i: usize) -> Result<(), Bad> {
        match self.keys[i].take() {
            Some(k) if k.required => {
                // Told where it starts, not as a value that is out of place there.
                self.tokens.truncate(k.token);
                bad(k.at, "could not find expected ':'")
            }
            _ => Ok(()),
        }
    }

    /// What starts here may turn out to be a key.
    fn save_key(&mut self) -> Result<(), Bad> {
        if self.key_allowed {
            let last = self.keys.len() - 1;
            self.drop_key(last)?;
            let required = !self.in_flow() && self.indent == self.column;
            self.keys[last] = Some(SimpleKey { required, token: self.tokens.len(), at: self.at, line: self.line, column: self.column });
        }
        Ok(())
    }

    /// Opens a block list or map at `column`, unless one is open there.
    fn roll(&mut self, column: isize, token: usize, at: usize, kind: Token) {
        if !self.in_flow() && self.indent < column {
            self.indents.push(self.indent);
            self.indent = column;
            self.tokens.insert(token, (at, kind));
        }
    }

    fn start_block(&mut self, kind: Token, not_here: &str) -> Result<(), Bad> {
        if !self.in_flow() && !self.key_allowed {
            return bad(self.at, not_here);
        }
        self.roll(self.column, self.tokens.len(), self.at, kind);
        Ok(())
    }

    /// Closes the blocks further in than `column`.
    fn unroll(&mut self, column: isize) {
        while !self.in_flow() && self.indent > column {
            self.push(Token::BlockEnd);
            self.indent = self.indents.pop().unwrap_or(-1);
        }
    }

    fn word(&mut self) -> String {
        let mut word = String::new();
        while is_word(self.peek(0)) {
            word.push(self.take());
        }
        word
    }

    /// `!!str` and the like, also written out (`!<tag:yaml.org,2002:str>`), or one's own (`!thing`).
    fn tag(&mut self) -> Result<(), Bad> {
        let at = self.at;
        let mut tag = String::new();
        while !is_blankz(self.peek(0)) && !(self.in_flow() && self.peek(0) == ',' && !tag.starts_with("!<")) {
            tag.push(self.take());
        }
        // In full: what `!!` stands for, `!<...>`'s own text, or as it is.
        let (full, name, more) = if let Some(n) = tag.strip_prefix("!!") {
            (format!("{TYPES}{n}"), n, "")
        } else if let Some(n) = tag.strip_prefix("!<").and_then(|t| t.strip_suffix('>')) {
            (n.to_string(), n, ",[]")
        } else {
            (tag.clone(), &tag[1..], "")
        };
        let handle = tag != "!" && !tag.starts_with("!!") && name.trim_start_matches(is_word).starts_with('!') && more.is_empty();
        if (name.is_empty() && tag != "!") || handle || !name.chars().all(|c| is_word(c) || ";/?:@&=+$.!~*'()".contains(c) || more.contains(c)) {
            return bad(at, &format!("the tag `{tag}` is not one that can be read"));
        }
        self.tokens.push((at, Token::Tag(full)));
        Ok(())
    }

    /// The empty lines of a block scalar, and its indent when it is not known yet (0).
    fn block_breaks(&mut self, indent: &mut isize, breaks: &mut String) -> Result<(), Bad> {
        let mut widest = 0;
        loop {
            let short = |s: &Self| *indent == 0 || s.column < *indent;
            while short(self) && self.peek(0) == ' ' {
                self.skip(1);
            }
            widest = widest.max(self.column);
            if short(self) && self.peek(0) == '\t' {
                return bad(self.at, "found a tab character where an indentation space is expected");
            }
            if !is_break(self.peek(0)) {
                break;
            }
            breaks.push(self.take_break());
        }
        if *indent == 0 {
            *indent = widest.max(self.indent + 1).max(1);
        }
        Ok(())
    }

    fn block_scalar(&mut self, literal: bool) -> Result<(), Bad> {
        let start = self.at;
        self.skip(1);
        // `+` keeps the line ends after the text, `-` drops them all; a digit is the indent. In
        // either order.
        let (mut chomp, mut indent) = (None, 0);
        for _ in 0..2 {
            match self.peek(0) {
                c @ ('+' | '-') if chomp.is_none() => chomp = Some(c),
                '0' if indent == 0 => return bad(start, "found an indentation indicator equal to 0"),
                c @ '1'..='9' if indent == 0 => indent = c as isize - '0' as isize + self.indent.max(0),
                _ => break,
            }
            self.skip(1);
        }
        while is_blank(self.peek(0)) {
            self.skip(1);
        }
        if self.peek(0) == '#' {
            self.skip_line();
        }
        if !is_breakz(self.peek(0)) {
            return bad(start, "did not find expected comment or line break");
        }
        if self.peek(0) != '\0' {
            self.take_break();
        }
        let (mut text, mut first, mut rest) = (String::new(), String::new(), String::new());
        self.block_breaks(&mut indent, &mut rest)?;
        let mut was_blank = false;
        while self.column == indent && self.peek(0) != '\0' {
            let blank = is_blank(self.peek(0));
            if literal || was_blank || blank || first.is_empty() {
                // Lines that start with a space, and a literal's, are kept apart.
                text.push_str(&first);
                text.push_str(&rest);
                first.clear();
                rest.clear();
            } else {
                fold(&mut text, &mut first, &mut rest);
            }
            was_blank = blank;
            while !is_breakz(self.peek(0)) {
                text.push(self.take());
            }
            if self.peek(0) != '\0' {
                first.push(self.take_break());
            }
            self.block_breaks(&mut indent, &mut rest)?;
        }
        if chomp != Some('-') {
            text.push_str(&first);
        }
        if chomp == Some('+') {
            text.push_str(&rest);
        }
        self.tokens.push((start, Token::Scalar { text, plain: false }));
        Ok(())
    }

    /// The spaces and line ends between two words: the spaces as they are, unless a line ended
    /// among them (`broke`).
    fn gap(&mut self, spaces: &mut String, first: &mut String, rest: &mut String, broke: &mut bool) {
        while is_blank(self.peek(0)) || is_break(self.peek(0)) {
            if is_break(self.peek(0)) {
                spaces.clear();
                let c = self.take_break();
                if *broke { rest.push(c) } else { first.push(c) }
                *broke = true;
            } else if *broke {
                self.skip(1);
            } else {
                spaces.push(self.take());
            }
        }
    }

    fn quoted(&mut self, quote: char) -> Result<(), Bad> {
        let start = self.at;
        self.skip(1);
        let (mut text, mut spaces, mut first, mut rest) = (String::new(), String::new(), String::new(), String::new());
        loop {
            if self.document_mark().is_some() {
                return bad(start, "found unexpected document indicator in quoted text");
            }
            if self.peek(0) == '\0' {
                return bad(start, "a quote is not closed");
            }
            let mut broke = false;
            while !is_blankz(self.peek(0)) {
                let (c, next) = (self.peek(0), self.peek(1));
                if c == '\'' && quote == c && next == c {
                    text.push(c);
                    self.skip(2);
                } else if c == quote {
                    break;
                } else if c == '\\' && quote == '"' {
                    self.skip(1);
                    if is_break(next) {
                        self.take_break();
                        broke = true;
                        break;
                    }
                    text.push(self.escape(start)?);
                } else {
                    text.push(self.take());
                }
            }
            if self.peek(0) == quote {
                break;
            }
            self.gap(&mut spaces, &mut first, &mut rest, &mut broke);
            if broke {
                // Nothing for a line's end that a `\` took.
                fold(&mut text, &mut first, &mut rest);
            }
            text.push_str(&spaces);
            spaces.clear();
        }
        self.skip(1);
        self.tokens.push((start, Token::Scalar { text, plain: false }));
        Ok(())
    }

    /// What follows a `\` in double quotes.
    fn escape(&mut self, start: usize) -> Result<char, Bad> {
        let digits = match self.take() {
            '0' => return Ok('\0'),
            'a' => return Ok('\x07'),
            'b' => return Ok('\x08'),
            't' | '\t' => return Ok('\t'),
            'n' => return Ok('\n'),
            'v' => return Ok('\x0b'),
            'f' => return Ok('\x0c'),
            'r' => return Ok('\r'),
            'e' => return Ok('\x1b'),
            c @ (' ' | '"' | '/' | '\\') => return Ok(c),
            'N' => return Ok('\u{85}'),
            '_' => return Ok('\u{a0}'),
            'L' => return Ok('\u{2028}'),
            'P' => return Ok('\u{2029}'),
            'x' => 2,
            'u' => 4,
            'U' => 8,
            _ => return bad(self.at - 2, "found unknown escape character (in double quotes a backslash is written `\\\\`)"),
        };
        let mut code = 0u32;
        for _ in 0..digits {
            let Some(d) = self.peek(0).to_digit(16) else {
                return bad(start, "did not find expected hexadecimal number");
            };
            code = code << 4 | d;
            self.skip(1);
        }
        char::from_u32(code).map_or_else(|| bad(start, "found invalid Unicode character escape code"), Ok)
    }

    fn plain(&mut self) -> Result<(), Bad> {
        self.save_key()?;
        self.key_allowed = false;
        let start = self.at;
        let (mut text, mut spaces, mut first, mut rest) = (String::new(), String::new(), String::new(), String::new());
        let mut broke = false;
        while self.document_mark().is_none() && self.peek(0) != '#' {
            while !is_blankz(self.peek(0)) {
                let (c, next) = (self.peek(0), self.peek(1));
                if self.in_flow() && c == ':' && matches!(next, ',' | '?' | '[' | ']' | '{' | '}') {
                    return bad(self.at, "found unexpected ':'");
                }
                if (c == ':' && is_blankz(next)) || (self.in_flow() && matches!(c, ',' | '[' | ']' | '{' | '}')) {
                    break;
                }
                if broke {
                    fold(&mut text, &mut first, &mut rest);
                    broke = false;
                }
                text.push_str(&spaces);
                spaces.clear();
                text.push(self.take());
            }
            if !is_blank(self.peek(0)) && !is_break(self.peek(0)) {
                break;
            }
            let from = self.at;
            self.gap(&mut spaces, &mut first, &mut rest, &mut broke);
            if self.tab_in_indent(from) {
                return bad(from, "found a tab character that violates indentation");
            }
            if !self.in_flow() && self.column <= self.indent {
                break;
            }
        }
        self.key_allowed |= broke;
        self.tokens.push((start, Token::Scalar { text, plain: true }));
        Ok(())
    }

    /// Whether a line begun since `from` has a tab where the block's indent should be.
    fn tab_in_indent(&self, from: usize) -> bool {
        let mut column = None;
        for c in &self.text[from..self.at] {
            match column {
                _ if is_break(*c) => column = Some(0),
                Some(n) if *c == '\t' && n <= self.indent => return true,
                _ => column = column.map(|n| n + 1),
            }
        }
        false
    }
}

struct Parser {
    tokens: std::iter::Peekable<std::vec::IntoIter<(usize, Token)>>,
    /// By name, the last of a name counting; none while its own value is being read.
    anchors: Vec<(String, Option<Value>)>,
    depth: usize,
    copied: usize,
}

/// How deep `v` goes, and how many values it is.
fn measure(v: &Value) -> (usize, usize) {
    let add = |(depth, size): (usize, usize), v: &Value| {
        let (d, s) = measure(v);
        (depth.max(d + 1), size + s)
    };
    match v {
        Value::Sequence(items) => items.iter().fold((1, 1), add),
        Value::Tagged(_, v) => measure(v),
        Value::Mapping(Mapping(m)) => m.iter().fold((1, 1), |sum, (k, v)| add(add(sum, k), v)),
        _ => (0, 1),
    }
}

impl Parser {
    fn peek(&mut self) -> &Token {
        self.tokens.peek().map_or(&Token::End, |(_, t)| t)
    }

    fn next(&mut self) -> (usize, Token) {
        self.tokens.next().unwrap_or((usize::MAX, Token::End))
    }

    /// Takes the next token if it is `t`.
    fn took(&mut self, t: Token) -> bool {
        self.tokens.next_if(|(_, next)| *next == t).is_some()
    }

    /// The next token is not the one that had to be: what the scanner found wrong, if it did.
    fn wrong<T>(&mut self, msg: &str) -> Result<T, Bad> {
        match self.next() {
            (at, Token::Bad(found)) => Err((at, found)),
            (at, _) => bad(at, msg),
        }
    }

    fn documents(mut self) -> Result<Vec<Value>, Bad> {
        let mut docs = Vec::new();
        loop {
            while !docs.is_empty() && self.took(Token::DocEnd) {}
            if *self.peek() == Token::End {
                break;
            }
            // The first needs no `---`.
            let marked = !docs.is_empty() || matches!(self.peek(), Token::Directive | Token::DocStart);
            if marked {
                self.took(Token::Directive);
                if !self.took(Token::DocStart) {
                    return self.wrong("did not find expected <document start>");
                }
            }
            let empty = marked && matches!(self.peek(), Token::Directive | Token::DocStart | Token::DocEnd | Token::End);
            self.anchors.clear();
            docs.push(if empty { Value::Null } else { self.node(true, false)? });
            self.took(Token::DocEnd);
        }
        if docs.is_empty() {
            docs.push(Value::Null);
        }
        Ok(docs)
    }

    /// One value. `block`: a block list or map may start here; `indentless`: also a list whose
    /// dashes are where the map's keys are.
    fn node(&mut self, block: bool, indentless: bool) -> Result<Value, Bad> {
        let (mut anchor, mut tag) = (None, None);
        loop {
            match self.peek() {
                Token::Anchor(_) if anchor.is_none() => {
                    if let (_, Token::Anchor(name)) = self.next() {
                        anchor = Some(self.anchors.len());
                        self.anchors.push((name, None));
                    }
                }
                Token::Tag(_) if tag.is_none() => {
                    if let (at, Token::Tag(name)) = self.next() {
                        tag = Some((at, name));
                    }
                }
                _ => break,
            }
        }
        // One's own is kept beside the value, which is read as if it had none.
        let own = tag.take_if(|(_, t)| t.starts_with('!')).map(|(_, t)| if t == "!" { t } else { t[1..].to_string() });
        self.depth += 1;
        let v = match self.peek() {
            Token::Alias(_) if anchor.is_none() && tag.is_none() && own.is_none() => self.alias()?,
            Token::BlockEntry if indentless => self.list(Token::End)?,
            Token::BlockSeq if block => {
                self.next();
                self.list(Token::BlockEnd)?
            }
            Token::BlockMap if block => self.block_map()?,
            Token::FlowSeq => self.flow_list()?,
            Token::FlowMap => self.flow_map()?,
            Token::Scalar { .. } => match self.next() {
                (at, Token::Scalar { text, plain }) => resolve(text, plain, tag.map(|(_, t)| t)).map_err(|e| (at, e))?,
                _ => Value::Null,
            },
            _ if anchor.is_some() || tag.is_some() || own.is_some() => {
                let at = tag.as_ref().map_or(0, |(at, _)| *at);
                resolve(String::new(), true, tag.map(|(_, t)| t)).map_err(|e| (at, e))?
            }
            _ => return self.wrong("did not find expected node content"),
        };
        self.depth -= 1;
        let v = own.into_iter().fold(v, |v, t| Value::Tagged(t, Box::new(v)));
        if let Some(i) = anchor {
            self.anchors[i].1 = Some(v.clone());
        }
        Ok(v)
    }

    fn alias(&mut self) -> Result<Value, Bad> {
        let (at, Token::Alias(name)) = self.next() else { return Ok(Value::Null) };
        let Some(v) = self.anchors.iter().rev().find(|(n, _)| *n == name).and_then(|(_, v)| v.as_ref()) else {
            return bad(at, "unknown anchor");
        };
        let (depth, size) = measure(v);
        self.copied += size;
        if self.copied > MAX_COPIED || self.depth - 1 + depth > MAX_DEPTH {
            return bad(at, "aliases repeat too much");
        }
        Ok(v.clone())
    }

    /// One more list or map inside the others.
    fn check_depth(&mut self) -> Result<(), Bad> {
        if self.depth > MAX_DEPTH {
            return self.wrong("lists and maps go too deep into each other");
        }
        Ok(())
    }

    /// A value, or nothing where `ends` of it come at once.
    fn value_or_null(&mut self, block: bool, indentless: bool, ends: &[Token]) -> Result<Value, Bad> {
        if ends.contains(self.peek()) {
            Ok(Value::Null)
        } else {
            self.node(block, indentless)
        }
    }

    /// A block list: `end` closes it, or (`Token::End`) whatever is not a dash does.
    fn list(&mut self, end: Token) -> Result<Value, Bad> {
        self.check_depth()?;
        let own = end == Token::BlockEnd;
        let mut items = Vec::new();
        while self.took(Token::BlockEntry) {
            let ends: &[Token] = if own { &[Token::BlockEntry, Token::BlockEnd] } else { &[Token::BlockEntry, Token::Key, Token::Value, Token::BlockEnd] };
            items.push(self.value_or_null(true, false, ends)?);
        }
        if own && !self.took(end) {
            return self.wrong("did not find expected '-' indicator");
        }
        Ok(Value::Sequence(items))
    }

    fn insert(&mut self, map: &mut Mapping, at: usize, k: Value, v: Value) -> Result<(), Bad> {
        if map.0.iter().any(|(had, _)| *had == k) {
            return bad(at, &match crate::flow::scalar(&k) {
                Some(k) => format!("the key `{k}` is there twice"),
                None => "a key is there twice".into(),
            });
        }
        map.0.push((k, v));
        Ok(())
    }

    fn block_map(&mut self) -> Result<Value, Bad> {
        const ENDS: &[Token] = &[Token::Key, Token::Value, Token::BlockEnd];
        self.check_depth()?;
        self.next();
        let mut map = Mapping::default();
        while !self.took(Token::BlockEnd) {
            if *self.peek() != Token::Key {
                return self.wrong("did not find expected key");
            }
            let (at, _) = self.next();
            let k = self.value_or_null(true, true, ENDS)?;
            let v = if self.took(Token::Value) { self.value_or_null(true, true, ENDS)? } else { Value::Null };
            self.insert(&mut map, at, k, v)?;
        }
        Ok(Value::Mapping(map))
    }

    /// Past a `,` between two entries; whether `end` closes the collection.
    fn flow_ends(&mut self, first: bool, end: Token, msg: &str) -> Result<bool, Bad> {
        if *self.peek() != end && !first && !self.took(Token::FlowEntry) {
            return self.wrong(msg);
        }
        Ok(self.took(end))
    }

    fn flow_value(&mut self, end: Token) -> Result<Value, Bad> {
        if self.took(Token::Value) {
            return self.value_or_null(false, false, &[Token::FlowEntry, end]);
        }
        Ok(Value::Null)
    }

    fn flow_list(&mut self) -> Result<Value, Bad> {
        self.check_depth()?;
        self.next();
        let mut items = Vec::new();
        while !self.flow_ends(items.is_empty(), Token::FlowSeqEnd, "did not find expected ',' or ']'")? {
            items.push(if self.took(Token::Key) {
                // `[a: 1]`: a map of one.
                self.depth += 1;
                self.check_depth()?;
                let k = self.value_or_null(false, false, &[Token::Value, Token::FlowEntry, Token::FlowSeqEnd])?;
                let v = self.flow_value(Token::FlowSeqEnd)?;
                self.depth -= 1;
                Value::Mapping(Mapping(vec![(k, v)]))
            } else {
                self.node(false, false)?
            });
        }
        Ok(Value::Sequence(items))
    }

    fn flow_map(&mut self) -> Result<Value, Bad> {
        self.check_depth()?;
        self.next();
        let mut map = Mapping::default();
        while !self.flow_ends(map.0.is_empty(), Token::FlowMapEnd, "did not find expected ',' or '}'")? {
            let at = self.tokens.peek().map_or(usize::MAX, |(at, _)| *at);
            let (k, v) = if self.took(Token::Key) {
                let k = self.value_or_null(false, false, &[Token::Value, Token::FlowEntry, Token::FlowMapEnd])?;
                (k, self.flow_value(Token::FlowMapEnd)?)
            } else {
                (self.node(false, false)?, Value::Null)
            };
            self.insert(&mut map, at, k, v)?;
        }
        Ok(Value::Mapping(map))
    }
}

/// What a scalar's text is: quoted text is text, plain text may be a number, `true` or nothing.
fn resolve(text: String, plain: bool, tag: Option<String>) -> Result<Value, String> {
    let null = || matches!(text.as_str(), "null" | "Null" | "NULL" | "~").then_some(Value::Null);
    let boolean = || match text.as_str() {
        "true" | "True" | "TRUE" => Some(Value::Bool(true)),
        "false" | "False" | "FALSE" => Some(Value::Bool(false)),
        _ => None,
    };
    let int = || whole(&text).map(Value::Number);
    let float = || decimal(&text).map(Value::Number);
    let wrong = |kind: &str| format!("`{text}` is not {kind}");
    let found = match tag.as_deref().map(|t| t.strip_prefix(TYPES).unwrap_or_default()) {
        None if plain && text.is_empty() => Some(Value::Null),
        // Zeros before digits (`007`) are text.
        None if plain => null().or_else(boolean).or_else(int).or_else(|| if zeros_first(&text) { None } else { float() }),
        Some("null") => Some(null().ok_or_else(|| wrong("null"))?),
        Some("bool") => Some(boolean().ok_or_else(|| wrong("a boolean"))?),
        Some("int") => Some(int().ok_or_else(|| wrong("a whole number"))?),
        Some("float") => Some(float().ok_or_else(|| wrong("a number"))?),
        _ => None,
    };
    Ok(found.unwrap_or(Value::String(text)))
}

fn zeros_first(s: &str) -> bool {
    let s = s.strip_prefix(['-', '+']).unwrap_or(s);
    s.len() > 1 && s.starts_with('0') && s.bytes().all(|b| b.is_ascii_digit())
}

/// A whole number, also in hex (`0x`), octal (`0o`) or binary (`0b`), in decimal.
fn whole(s: &str) -> Option<String> {
    let (minus, digits) = match s.strip_prefix('-') {
        Some(d) => ("-", d),
        None => ("", s.strip_prefix('+').unwrap_or(s)),
    };
    let radix = |p: &str, r: u32| digits.strip_prefix(p).filter(|d| !d.starts_with(['+', '-'])).and_then(|d| u64::from_str_radix(d, r).ok());
    if let Some(n) = radix("0x", 16).or_else(|| radix("0o", 8)).or_else(|| radix("0b", 2)) {
        return Some(format!("{}{n}", if n == 0 { "" } else { minus }));
    }
    if zeros_first(s) || digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    // As long as it likes: it is text to whoever reads it.
    Some(format!("{}{digits}", if digits == "0" { "" } else { minus }))
}

/// A number with a point or an exponent, as short as it can be written and with a point.
fn decimal(s: &str) -> Option<String> {
    let digits = s.strip_prefix('+').unwrap_or(s);
    match digits {
        ".inf" | ".Inf" | ".INF" => return Some(".inf".into()),
        _ if matches!(s, "-.inf" | "-.Inf" | "-.INF") => return Some("-.inf".into()),
        _ if matches!(s, ".nan" | ".NaN" | ".NAN") => return Some(".nan".into()),
        _ if digits.len() < s.len() && digits.starts_with(['+', '-']) => return None,
        _ => {}
    }
    let n: f64 = digits.parse().ok().filter(|n: &f64| n.is_finite())?;
    let size = n.abs();
    if size != 0.0 && !(1e-5..1e16).contains(&size) {
        return Some(format!("{n:e}"));
    }
    let printed = n.to_string();
    Some(if printed.contains('.') { printed } else { printed + ".0" })
}
