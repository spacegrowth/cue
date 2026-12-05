//! Landing reads the item's answer (#1334, step 2 of docs/reviews/desk-settings-review.md). A file under
//! `desk/hub/landing/` never looks a Desk setting up itself, nor names the main line: the one door to the settings is
//! `desk/hub/answer.rs` (an item's answer saved at its DONE, or the Desk's setting now before an item has one), and the
//! main line's names are asked of the repository (`main_line::main_ref`, from `lands::MAIN_NAMES`). Test code is left
//! out: its repositories are made on a branch called main. Read syntactically, inside macros too. No exceptions.

use crate::parse::attrs::is_test;
use crate::parse::files::RustFile;
use syn::punctuated::Punctuated;
use syn::visit::Visit;

/// The files the rule covers, by their path under `src-tauri/src`.
pub const LANDING: &str = "desk/hub/landing/";

/// The settings' own readers (desk/lands.rs) that only the answer may call.
const LOOKUPS: &[&str] = &["lands_of", "lands_of_way", "lands_known", "app_source_lands", "check_of", "check_of_way", "check_in_way", "check_in", "of_in", "onto_of", "tests_of", "full_run_on", "stored"];

/// The main line by name, as a string of its own.
const MAIN: &[&str] = &["main", "master", "refs/heads/main", "refs/heads/master", "origin/main", "origin/master"];

/// What a landing file does that only the answer may: `file:line what`.
pub fn reads_settings(files: &[RustFile]) -> Vec<String> {
    let mut out = vec![];
    for f in files.iter().filter(|f| f.rel.starts_with(LANDING)) {
        let mut v = Finder { found: vec![] };
        v.visit_file(&f.ast);
        out.extend(v.found.into_iter().map(|(line, what)| format!("{}:{line} {what}", f.rel)));
    }
    out.into_iter()
        .map(|s| format!("landing reads a setting or names main itself at {s}: read the item's answer (desk/hub/answer.rs: Hub::item_landing, item_check, item_onto, item_machine; desk_* before an item has one) and ask the repository for its main line (main_line::main_ref)"))
        .collect()
}

/// What path `segs` reaches that a landing file may not: a settings reader, the settings file, or the Desk's machines.
fn forbidden(segs: &[String]) -> Option<String> {
    let n = segs.len();
    let last = segs.last()?;
    let before = if n >= 2 { segs[n - 2].as_str() } else { "" };
    let bad = (before == "lands" && LOOKUPS.contains(&last.as_str())) || (before == "config" && last == "load") || (before == "machine_pref" && last == "of");
    bad.then(|| format!("{before}::{last}"))
}

struct Finder {
    found: Vec<(usize, String)>,
}

impl Finder {
    fn path(&mut self, p: &syn::Path) {
        let segs: Vec<String> = p.segments.iter().map(|s| s.ident.to_string()).collect();
        if let Some(what) = forbidden(&segs) {
            let line = p.segments.first().map_or(0, |s| s.ident.span().start().line);
            self.found.push((line, what));
        }
    }

    fn use_tree(&mut self, prefix: &mut Vec<String>, t: &syn::UseTree) {
        match t {
            syn::UseTree::Path(p) => {
                prefix.push(p.ident.to_string());
                self.use_tree(prefix, &p.tree);
                prefix.pop();
            }
            syn::UseTree::Name(n) => self.used(prefix, &n.ident),
            syn::UseTree::Rename(r) => self.used(prefix, &r.ident),
            syn::UseTree::Group(g) => g.items.iter().for_each(|i| self.use_tree(prefix, i)),
            syn::UseTree::Glob(_) => {}
        }
    }

    fn used(&mut self, prefix: &[String], name: &syn::Ident) {
        let mut segs = prefix.to_vec();
        segs.push(name.to_string());
        if let Some(what) = forbidden(&segs) {
            self.found.push((name.span().start().line, what));
        }
    }
}

impl<'ast> Visit<'ast> for Finder {
    fn visit_item(&mut self, i: &'ast syn::Item) {
        let attrs = match i {
            syn::Item::Fn(f) => &f.attrs,
            syn::Item::Mod(m) => &m.attrs,
            syn::Item::Impl(m) => &m.attrs,
            syn::Item::Use(u) => &u.attrs,
            syn::Item::Const(c) => &c.attrs,
            syn::Item::Static(s) => &s.attrs,
            _ => return syn::visit::visit_item(self, i),
        };
        if !is_test(attrs) {
            syn::visit::visit_item(self, i);
        }
    }

    fn visit_impl_item_fn(&mut self, f: &'ast syn::ImplItemFn) {
        if !is_test(&f.attrs) {
            syn::visit::visit_impl_item_fn(self, f);
        }
    }

    fn visit_item_use(&mut self, u: &'ast syn::ItemUse) {
        self.use_tree(&mut vec![], &u.tree);
    }

    fn visit_path(&mut self, p: &'ast syn::Path) {
        self.path(p);
        syn::visit::visit_path(self, p);
    }

    fn visit_lit_str(&mut self, s: &'ast syn::LitStr) {
        if MAIN.contains(&s.value().as_str()) {
            self.found.push((s.span().start().line, format!("\"{}\"", s.value())));
        }
    }

    /// A macro's arguments (`format!`, `vec!`, `matches!`…), read as expressions where they are.
    fn visit_macro(&mut self, m: &'ast syn::Macro) {
        if let Ok(args) = m.parse_body_with(Punctuated::<syn::Expr, syn::Token![,]>::parse_terminated) {
            args.iter().for_each(|e| self.visit_expr(e));
        }
        syn::visit::visit_macro(self, m);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(rel: &str, text: &str) -> Vec<String> {
        reads_settings(&[RustFile { rel: rel.into(), lines: 0, ast: syn::parse_file(text).unwrap() }])
    }

    #[test]
    fn a_landing_file_reading_a_setting_or_naming_main_fails() {
        let text = r#"
use crate::desk::lands::{onto_of, Lands};
fn a() { let l = crate::desk::lands::lands_of("p", "f"); }
fn b() { let c = crate::config::load(); let m = crate::desk::machine_pref::of("d"); }
fn c() { git(&["checkout", "main"]); let s = format!("{}", crate::desk::lands::tests_of("p", "", false)); }
fn d() { let ok = crate::desk::hub::answer::desk_lands("p", "f"); let w = "the latest main"; }
#[cfg(test)]
mod tests {
    fn t() { git(&["init", "-b", "main"]); crate::desk::lands::lands_of("p", ""); }
}
"#;
        let got = found("desk/hub/landing/x.rs", text);
        let whats: Vec<&str> = got.iter().map(|s| s.split(" at ").nth(1).unwrap().split(':').next().unwrap()).collect();
        assert_eq!(got.len(), 6, "{got:#?}");
        assert!(whats.iter().all(|w| *w == "desk/hub/landing/x.rs"));
        for what in ["lands::onto_of", "lands::lands_of", "config::load", "machine_pref::of", "\"main\"", "lands::tests_of"] {
            assert!(got.iter().any(|s| s.contains(what)), "{what} in {got:#?}");
        }
        assert!(found("desk/hub/answer.rs", text).is_empty(), "the answer is the door");
    }
}
