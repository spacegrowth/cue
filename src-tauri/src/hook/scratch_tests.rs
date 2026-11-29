//! The scratch folder checks' tests (scratch.rs).

use super::*;

fn pad(sid: &str) -> String {
    // SAFETY: getuid has no preconditions and can't fail.
    format!("/private/tmp/claude-{}/-Users-me-app/{sid}/scratchpad", unsafe { libc::getuid() })
}

fn ok(command: &str) -> bool {
    only_writes_in_scratch(command, "/Users/me/app", "s1")
}

#[test]
fn making_copying_unpacking_and_reading_in_its_own_scratch_folder_is_allowed() {
    let p = pad("s1");
    for c in [
        format!("mkdir -p {p}/src"),
        format!("git -C /Users/me/app archive HEAD | tar -x -C {p}/src"),
        format!("git archive --format=tar -o {p}/app.tar HEAD"),
        format!("mkdir -p {p}/b && tar xf {p}/app.tar -C {p}/b"),
        format!("git archive --format=zip -o {p}/app.zip HEAD"),
        format!("git archive -o {p}/app.tar HEAD"),
        format!("cd {p} && unzip -q a.zip"),
        format!("unzip a.zip -d {p}/z"),
        format!("LC_ALL=C grep -c x {p}/f"),
        format!("cp -R /Users/me/app/ui {p}/ui"),
        format!("ls {p}; cat {p}/build.log | grep error"),
        format!("cd {p} && tar czf out.tgz src"),
        format!("mkdir -p /tmp/claude-{}/-Users-me-app/s1/scratchpad/x", unsafe { libc::getuid() }),
    ] {
        assert!(ok(&c), "should run without a prompt: {c}");
    }
}

#[test]
fn deletes_pushes_releases_and_writes_elsewhere_still_prompt() {
    let p = pad("s1");
    let other = pad("s2");
    for c in [
        format!("rm -rf {p}/src"),
        format!("mkdir -p {p}/a && git push origin main"),
        format!("cd {p} && scripts/release.sh 1.0"),
        format!("mkdir -p {other}/x"),
        format!("mkdir -p {p}/../../s2/scratchpad"),
        "mkdir -p /Users/me/app/out".to_string(),
        format!("cp {p}/a /Users/me/app/a"),
        "echo hi > /Users/me/app/x".to_string(),
        format!("cd {p}; cargo build"),
        format!("cd {p} || cargo build"),
        format!("cargo build --manifest-path {p}/Cargo.toml"),
        format!("cd {p} && cargo publish"),
        format!("tar xf {p}/a.tar"),
        format!("tar xPf {p}/a.tar -C {p}"),
        format!("mkdir $HOME/x {p}/y"),
        format!("mkdir $(echo /etc) {p}/y"),
        format!("cd {p} && cargo build & rm -rf /"),
        format!("cd {p} && make; make install"),
        "git archive HEAD -o /Users/me/out.tar".to_string(),
        format!("cd {p} && npm install -g thing"),
        format!("find {p} -delete"),
        format!("sed -i '' s/a/b/ {p}/f"),
        format!("mkdir {p}/{{.,.}}./x"),
        format!("cd {p} && npm run deploy"),
        format!("cd {p} && make install"),
    ] {
        assert!(!ok(&c), "should still prompt: {c}");
    }
    assert!(!only_writes_in_scratch(&format!("mkdir {p}/x"), "/", ""), "no session id: nothing is its own");
}

#[test]
fn a_session_started_in_its_scratch_folder_works_there() {
    let p = pad("s1");
    assert!(only_writes_in_scratch("mkdir out && tar xf a.tar -C out", &format!("{p}/src"), "s1"));
    assert!(!only_writes_in_scratch("mkdir out", "/Users/me/app", "s1"));
}

#[test]
fn sed_that_writes_a_file_or_runs_a_command_prompts() {
    let p = pad("s1");
    for c in [
        format!("sed -n '/error/p' {p}/build.log"),
        format!("sed 's/a/b/g' {p}/f > {p}/g"),
        format!("sed -e 's/a/b/' -e '/x/d' {p}/f"),
        format!("sed -E '1,5{{s/[0-9]+/n/2;p}}' {p}/f"),
        format!("sed 's|/a|/b|' {p}/f"),
        format!("sed -n '$p' {p}/f"),
    ] {
        assert!(ok(&c), "should run without a prompt: {c}");
    }
    for c in [
        format!("sed 'w /Users/me/app/x' {p}/f"),
        format!("sed -n '1W /Users/me/app/x' {p}/f"),
        format!("sed 's/a/b/w /Users/me/app/x' {p}/f"),
        format!("sed 's/a/b/gw /Users/me/app/x' {p}/f"),
        format!("sed 's/.*/date/e' {p}/f"),
        format!("sed '1e date' {p}/f"),
        format!("sed -e p -e 'w /Users/me/app/x' {p}/f"),
        format!("sed --expression='w /Users/me/app/x' {p}/f"),
        format!("sed -f {p}/script.sed {p}/f"),
        format!("sed 's/[/]/x/w /Users/me/app/x' {p}/f"),
        format!("sed 'b x;w /Users/me/app/x' {p}/f"),
        format!("sed -i '' s/a/b/ {p}/f"),
        format!("sed --in-place s/a/b/ {p}/f"),
    ] {
        assert!(!ok(&c), "should still prompt: {c}");
    }
}

#[test]
fn rsync_with_another_shell_or_a_remote_end_prompts() {
    let p = pad("s1");
    assert!(ok(&format!("rsync -a /Users/me/app/ui/ {p}/ui")));
    assert!(ok(&format!("rsync -av --exclude=target /Users/me/app/ {p}/app")));
    for c in [
        format!("rsync -e 'sh -c date' /Users/me/app/a {p}/a"),
        format!("rsync -avze sh /Users/me/app/a {p}/a"),
        format!("rsync --rsh=sh /Users/me/app/a {p}/a"),
        format!("rsync --rsync-path=/bin/sh /Users/me/app/a {p}/a"),
        format!("rsync --rsync-path /bin/sh /Users/me/app/a {p}/a"),
        format!("rsync -a host:/etc {p}/a"),
        format!("rsync -a --log-file=/Users/me/app/log /Users/me/app/a {p}/a"),
        format!("rsync -a -T /Users/me /Users/me/app/a {p}/a"),
    ] {
        assert!(!ok(&c), "should still prompt: {c}");
    }
}

#[test]
fn git_with_settings_on_its_line_prompts() {
    let p = pad("s1");
    assert!(ok(&format!("git -C /Users/me/app archive -o {p}/a.tar HEAD")));
    for c in [
        format!("git -c core.pager=date archive -o {p}/a.tar HEAD"),
        format!("git -ccore.pager=date archive -o {p}/a.tar HEAD"),
        format!("git -C /Users/me/app -c tar.tgz.command=date archive -o {p}/a.tgz HEAD"),
        format!("git --config-env=core.pager=X archive -o {p}/a.tar HEAD"),
        format!("git --exec-path=/Users/me/bin archive -o {p}/a.tar HEAD"),
    ] {
        assert!(!ok(&c), "should still prompt: {c}");
    }
}

#[test]
fn builds_in_the_scratch_folder_prompt_since_their_recipe_is_whatever_was_written_there() {
    let p = pad("s1");
    for c in [
        format!("cd {p} && make"),
        format!("cd {p} && echo 'all:; touch /tmp/x' > Makefile && make"),
        format!("cd {p}/src && cargo build -q 2>&1 | tail -5"),
        format!("cd {p}/src && cargo test"),
        format!("cd '{p}/src' && npm ci && npm run build > {p}/build.log 2>&1"),
        format!("cd {p} && npm test"),
        format!("cd {p} && go test ./..."),
        format!("cd {p} && swift build"),
        format!("CARGO_TARGET_DIR={p}/t cargo build --manifest-path {p}/Cargo.toml"),
    ] {
        assert!(!ok(&c), "should still prompt: {c}");
    }
    assert!(!only_writes_in_scratch("make", &format!("{p}/src"), "s1"));
}

#[test]
fn settings_tar_options_targets_and_git_formats_that_run_code_or_write_elsewhere_prompt() {
    let p = pad("s1");
    for c in [
        format!("GIT_CONFIG_PARAMETERS=x git archive -o {p}/a.tar HEAD"),
        format!("DYLD_INSERT_LIBRARIES={p}/x.dylib ls {p}"),
        format!("PATH={p} ls"),
        format!("tar --checkpoint=1 --checkpoint-action=exec=id -xf {p}/a.tar -C {p}"),
        format!("tar --to-command=id -xf {p}/a.tar -C {p}"),
        format!("tar -x -F {p}/s.sh -f {p}/a.tar -C {p}"),
        format!("tar xf evil:/a.tar -C {p}"),
        format!("mv --target-directory=/Users/me {p}/a {p}/b"),
        format!("mv -t /Users/me {p}/a {p}/b"),
        format!("cp -t/Users/me {p}/a {p}/b"),
        format!("unzip -d {p} a.zip -d /Users/me"),
        format!("cd {p} && unzip -d/Users/me a.zip"),
        format!("cd {p} && unzip -: a.zip"),
        format!("cd {p} && file -C -m magic"),
        "git -p archive HEAD".to_string(),
        format!("git archive -o {p}/a.tgz HEAD"),
        format!("git archive --format=tgz -o {p}/a.tgz HEAD"),
    ] {
        assert!(!ok(&c), "should still prompt: {c}");
    }
}

/// A real scratch folder for session `sid`, with a link `out` in it to a folder outside it; removed when dropped.
struct RealPad {
    top: std::path::PathBuf,
    pad: String,
    sid: String,
}

impl RealPad {
    fn new(tag: &str) -> Self {
        // SAFETY: getuid has no preconditions and can't fail.
        let uid = unsafe { libc::getuid() };
        let top = std::path::PathBuf::from(format!("/tmp/claude-{uid}/-cue-scratch-test-{}-{tag}", std::process::id()));
        let sid = format!("s-{tag}");
        let pad = format!("{}/{sid}/scratchpad", top.display());
        std::fs::create_dir_all(format!("{pad}/dir/inner")).unwrap();
        std::fs::create_dir_all(top.join("elsewhere")).unwrap();
        std::os::unix::fs::symlink(top.join("elsewhere"), format!("{pad}/out")).unwrap();
        std::os::unix::fs::symlink(top.join("elsewhere"), format!("{pad}/dir/name")).unwrap();
        std::fs::write(format!("{pad}/f"), "x").unwrap();
        RealPad { top, pad, sid }
    }

    fn ok(&self, command: &str) -> bool {
        only_writes_in_scratch(command, "/Users/me/app", &self.sid)
    }
}

impl Drop for RealPad {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.top);
    }
}

#[test]
fn a_place_reached_through_a_link_prompts() {
    let r = RealPad::new("links");
    let p = &r.pad;
    for c in [
        format!("mkdir -p {p}/new/x"),
        format!("cp /Users/me/app/a {p}/dir/a"),
        format!("cd {p} && touch dir/new"),
        format!("echo hi > {p}/dir/inner/log"),
    ] {
        assert!(r.ok(&c), "should run without a prompt: {c}");
    }
    for c in [
        format!("mkdir -p {p}/out/x"),
        format!("cp /Users/me/app/a {p}/out"),
        format!("cp /Users/me/app/a {p}/out/a"),
        format!("echo hi > {p}/out/a"),
        format!("cd {p} && touch out"),
        format!("cd {p}/out && cargo build"),
        format!("cd {p} && echo hi > ./out/a"),
        format!("mv {p}/f {p}/out"),
        // A copy into a folder that holds a link by the source's name: the copy would go through it.
        format!("cp /Users/me/app/name {p}/dir"),
        format!("cp -R /Users/me/app/ui/ {p}/dir"),
        format!("tar xf {p}/a.tar -C {p}/out"),
        format!("git archive -o {p}/out/a.tar HEAD"),
    ] {
        assert!(!r.ok(&c), "should still prompt: {c}");
    }
    // The session's cwd through a link isn't its scratch folder.
    assert!(!only_writes_in_scratch("mkdir x", &format!("{p}/out"), &r.sid));
}

#[test]
fn writing_after_a_part_that_may_make_links_prompts() {
    let p = pad("s1");
    for c in [
        format!("tar xf {p}/a.tar -C {p}/b && cp /Users/me/app/a {p}/b/x/a"),
        format!("tar xf {p}/a.tar -C {p}/b && echo hi > {p}/b/x/a"),
        format!("cp -R /Users/me/app/ui {p}/ui && mkdir -p {p}/ui/x"),
        format!("cp -R /Users/me/app/ui {p}/ui; cd {p}/ui && touch a"),
        format!("cp /Users/me/app/a {p}/b/x | tar xf - -C {p}/b"),
        format!("tar xf {p}/a.tar -C {p}/b && cd {p}/b && cargo build"),
    ] {
        assert!(!ok(&c), "should still prompt: {c}");
    }
    // Reading after an unpack is fine, and so is an unpack piped in.
    assert!(ok(&format!("tar xf {p}/a.tar -C {p}/b && ls {p}/b")));
    assert!(ok(&format!("git -C /Users/me/app archive HEAD | tar -x -C {p}/src")));
}
