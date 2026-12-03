//! A shell command as its words and the operators between its parts, read as a shell reads it (#1297): text in
//! quotes is one word, a comment is skipped, a redirect is told from an argument. What Ask me before
//! (desk/one_way.rs) reads a command with, so a commit message or a searched-for pattern that names `rm` or
//! `git push` isn't taken for one.
//!
//! Not a shell: no variables filled in, no wildcards, no here-documents (one_way.rs takes those out first).

/// One word of a command, its quotes taken off.
#[derive(Default)]
pub(crate) struct Word {
    pub(crate) text: String,
    /// Some of it was in quotes.
    pub(crate) quoted: bool,
    /// It began with a quote (so it's no redirect, whatever its first letter).
    pub(crate) lead_quote: bool,
    /// It holds a `$(…)` or backquotes inside double quotes: a command runs in it.
    pub(crate) subst: bool,
}

pub(crate) enum Tok {
    W(Word),
    /// What ends a part: `&&`, `||`, `|`, `&`, `;`, a new line, `(`, `)`, a backquote; "" at the end.
    Op(String),
}

/// `command` as words and the operators between its parts. `quotes`: read them as a shell does (None when one
/// never closes); else every quote mark is just dropped and every word may be a command.
pub(crate) fn tokens(command: &str, quotes: bool) -> Option<Vec<Tok>> {
    let mut r = Reader { cs: command.chars().collect(), i: 0, out: vec![], cur: Word::default(), open: false };
    while r.i < r.cs.len() {
        if !r.step(quotes) {
            return None;
        }
    }
    r.end();
    Some(r.out)
}

struct Reader {
    cs: Vec<char>,
    i: usize,
    out: Vec<Tok>,
    cur: Word,
    /// A word is being read (maybe an empty one: `""`).
    open: bool,
}

impl Reader {
    fn at(&self, k: usize) -> Option<char> {
        self.cs.get(k).copied()
    }

    fn end(&mut self) {
        if self.open {
            self.out.push(Tok::W(std::mem::take(&mut self.cur)));
            self.open = false;
        }
    }

    /// An operator `len` letters long: the word before it is over.
    fn op(&mut self, op: &str, len: usize) {
        self.end();
        self.out.push(Tok::Op(op.to_string()));
        self.i += len;
    }

    fn push(&mut self, c: char) {
        self.cur.text.push(c);
        self.open = true;
        self.i += 1;
    }

    /// The letter at `i` read; false when it opens a quote that never closes.
    fn step(&mut self, quotes: bool) -> bool {
        let c = self.cs[self.i];
        let next = self.at(self.i + 1);
        let prev = self.i.checked_sub(1).and_then(|k| self.at(k));
        match c {
            // The next letter as it is; a line carried on.
            '\\' if quotes => {
                if let Some(n) = next.filter(|n| *n != '\n') {
                    self.cur.text.push(n);
                    self.open = true;
                }
                self.i += 2;
            }
            '\'' | '"' if !quotes => self.i += 1,
            '\'' | '"' => return self.quoted(c),
            ' ' | '\t' | '\r' => {
                self.end();
                self.i += 1;
            }
            // A comment, to the end of its line.
            '#' if quotes && !self.open => {
                while self.at(self.i).is_some_and(|x| x != '\n') {
                    self.i += 1;
                }
            }
            '\n' | ';' | '(' | ')' | '`' => self.op(&c.to_string(), 1),
            '&' if next == Some('&') => self.op("&&", 2),
            // Part of a redirect (`2>&1`, `&>log`, `>|`), not the end of a part.
            '&' if matches!(prev, Some('>' | '<')) || next == Some('>') => self.push(c),
            '|' if prev == Some('>') => self.push(c),
            '|' if next == Some('|') => self.op("||", 2),
            '&' | '|' => self.op(&c.to_string(), 1),
            _ => self.push(c),
        }
        true
    }

    /// A stretch in quotes `q`, from its opening mark at `i` to past its closing one; false when it never closes.
    fn quoted(&mut self, q: char) -> bool {
        self.cur.lead_quote |= !self.open;
        self.cur.quoted = true;
        self.open = true;
        self.i += 1;
        loop {
            let Some(x) = self.at(self.i) else { return false };
            if x == q {
                self.i += 1;
                return true;
            }
            let next = self.at(self.i + 1);
            // In double quotes a backslash only counts before these.
            if let Some(n) = next.filter(|n| x == '\\' && q == '"' && matches!(n, '"' | '\\' | '$' | '`' | '\n')) {
                if n != '\n' {
                    self.cur.text.push(n);
                }
                self.i += 2;
                continue;
            }
            self.cur.subst |= q == '"' && (x == '`' || (x == '$' && next == Some('(')));
            self.cur.text.push(x);
            self.i += 1;
        }
    }
}

/// A part's words without its redirects (`2>&1`, `> out.log`, `< in`), and the files it writes anew (`> file`,
/// `>| file`; not `>> file`, which keeps what was there). `texts`: each word as it's read (a variable filled in).
pub(crate) fn without_redirects<'a>(words: &[Word], texts: &[&'a str]) -> (Vec<&'a str>, Vec<&'a str>) {
    let (mut rest, mut wrote) = (vec![], vec![]);
    let mut i = 0;
    while i < texts.len() {
        let t = texts[i];
        let r = if words[i].lead_quote { None } else { redirect(t) };
        match r {
            None => rest.push(t),
            Some((anew, target)) => {
                // Its file is the next word when none is joined on.
                let target = if target.is_empty() {
                    i += 1;
                    texts.get(i).copied().unwrap_or("")
                } else {
                    target
                };
                if anew && !target.is_empty() && !target.starts_with('&') {
                    wrote.push(target);
                }
            }
        }
        i += 1;
    }
    (rest, wrote)
}

/// A redirect word: whether it writes its file anew, and the file when joined on (`>out.log`; "" when it's the
/// next word).
fn redirect(word: &str) -> Option<(bool, &str)> {
    let r = word.trim_start_matches(|c: char| c.is_ascii_digit());
    let r = r.strip_prefix('&').filter(|x| x.starts_with('>')).unwrap_or(r);
    if let Some(rest) = r.strip_prefix(">>") {
        return Some((false, rest));
    }
    if let Some(rest) = r.strip_prefix(">|") {
        return Some((true, rest));
    }
    if let Some(rest) = r.strip_prefix('>') {
        return Some((true, rest));
    }
    // A here-document's word or a here-string stays joined on; a file read is the next word.
    r.strip_prefix('<').map(|rest| (false, rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(command: &str) -> Vec<String> {
        tokens(command, true).unwrap().into_iter().map(|t| match t { Tok::W(w) => w.text, Tok::Op(o) => format!("<{o}>") }).collect()
    }

    #[test]
    fn quotes_keep_their_text_as_one_word_and_operators_end_a_part() {
        assert_eq!(read("git commit -m \"a; b && c\" && ls|wc"), ["git", "commit", "-m", "a; b && c", "<&&>", "ls", "<|>", "wc"]);
        assert_eq!(read("echo 'it''s' \"x \\\"y\\\"\" a\\ b"), ["echo", "its", "x \"y\"", "a b"]);
        assert_eq!(read("a 2>&1 >| f &> g; b # not c; d\ne"), ["a", "2>&1", ">|", "f", "&>", "g", "<;>", "b", "<\n>", "e"]);
        assert!(tokens("echo 'never closed", true).is_none());
        assert!(tokens("echo 'never closed", false).is_some());
    }

    #[test]
    fn redirects_are_left_out_and_files_written_anew_are_named() {
        let toks = tokens("npm ci > log.txt 2>&1 >> more.txt < in.txt \">not\" 2>/dev/null", true).unwrap();
        let words: Vec<Word> = toks.into_iter().filter_map(|t| match t { Tok::W(w) => Some(w), Tok::Op(_) => None }).collect();
        let texts: Vec<&str> = words.iter().map(|w| w.text.as_str()).collect();
        let (rest, wrote) = without_redirects(&words, &texts);
        assert_eq!(rest, ["npm", "ci", ">not"]);
        assert_eq!(wrote, ["log.txt", "/dev/null"]);
    }
}
