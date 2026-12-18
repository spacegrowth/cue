//! A folder a test makes for itself in the temp folder is its own (#1720). The tests run side by side in one process,
//! so `temp_dir().join(format!("cue-x-{}", std::process::id()))` names the same folder in every test that writes it,
//! and one test's clean-up deletes the other's files while it runs: the machine hook watcher test lost its ~/.cue to
//! two tests that had taken its name, and failed now and then in full runs. Read in `#[test]` functions only (the
//! process's own folders, its home, are made outside them and shared on purpose). No exceptions.

use crate::parse::files::RustFile;
use std::collections::{BTreeMap, BTreeSet};
use syn::punctuated::Punctuated;
use syn::visit::Visit;

/// Every temp folder name more than one test makes, with where each makes it.
pub fn shared_test_dirs(files: &[RustFile]) -> Vec<String> {
    // name → the tests (file, function) that make it, and where.
    let mut seen: BTreeMap<String, (BTreeSet<(String, String)>, Vec<String>)> = BTreeMap::new();
    for f in files {
        let mut v = Finder { test: None, found: vec![] };
        v.visit_file(&f.ast);
        for (test, line, name) in v.found {
            let e = seen.entry(name).or_default();
            e.0.insert((f.rel.clone(), test));
            e.1.push(format!("{}:{line}", f.rel));
        }
    }
    seen.into_iter()
        .filter(|(_, (tests, _))| tests.len() > 1)
        .map(|(name, (_, at))| format!("tests share the temp folder \"{name}\" ({}): give each test a name of its own, or one test's clean-up deletes the other's files while it runs", at.join(", ")))
        .collect()
}

struct Finder {
    /// The `#[test]` function being read.
    test: Option<String>,
    found: Vec<(String, usize, String)>,
}

/// The name in `temp_dir().join(format!("<name>", ..))`, if `c` is that.
fn temp_dir_name(c: &syn::ExprMethodCall) -> Option<String> {
    if c.method != "join" {
        return None;
    }
    let syn::Expr::Call(call) = &*c.receiver else { return None };
    let syn::Expr::Path(p) = &*call.func else { return None };
    if p.path.segments.last()?.ident != "temp_dir" {
        return None;
    }
    let syn::Expr::Macro(m) = c.args.first()? else { return None };
    if m.mac.path.segments.last()?.ident != "format" {
        return None;
    }
    let args = m.mac.parse_body_with(Punctuated::<syn::Expr, syn::Token![,]>::parse_terminated).ok()?;
    match args.first()? {
        syn::Expr::Lit(syn::ExprLit { lit: syn::Lit::Str(s), .. }) => Some(s.value()),
        _ => None,
    }
}

impl<'ast> Visit<'ast> for Finder {
    fn visit_item_fn(&mut self, f: &'ast syn::ItemFn) {
        let was = self.test.take();
        if f.attrs.iter().any(|a| a.path().is_ident("test")) {
            self.test = Some(f.sig.ident.to_string());
        }
        syn::visit::visit_item_fn(self, f);
        self.test = was;
    }

    fn visit_expr_method_call(&mut self, c: &'ast syn::ExprMethodCall) {
        if let (Some(test), Some(name)) = (&self.test, temp_dir_name(c)) {
            self.found.push((test.clone(), c.method.span().start().line, name));
        }
        syn::visit::visit_expr_method_call(self, c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(rel: &str, text: &str) -> RustFile {
        RustFile { rel: rel.into(), lines: 0, ast: syn::parse_file(text).unwrap() }
    }

    #[test]
    fn two_tests_making_one_temp_folder_fail_and_one_test_or_the_process_home_does_not() {
        let a = file("a.rs", r#"
#[test]
fn one() { let d = std::env::temp_dir().join(format!("cue-watch-{}", std::process::id())); let again = std::env::temp_dir().join(format!("cue-watch-{}", std::process::id())); }
#[test]
fn mine() { let d = std::env::temp_dir().join(format!("cue-mine-{}", std::process::id())); }
fn home() -> PathBuf { std::env::temp_dir().join(format!("cue-test-home-{}", std::process::id())) }
"#);
        let b = file("b.rs", r#"
#[cfg(test)]
mod tests {
    #[test]
    fn two() { let dir = std::env::temp_dir().join(format!("cue-watch-{}", std::process::id())); }
}
extern "C" fn sandbox() { let h = std::env::temp_dir().join(format!("cue-test-home-{}", std::process::id())); }
"#);
        let got = shared_test_dirs(&[a, b]);
        assert_eq!(got.len(), 1, "{got:#?}");
        assert!(got[0].starts_with("tests share the temp folder \"cue-watch-{}\" (a.rs:3, a.rs:3, b.rs:5)"), "{got:#?}");
    }
}
