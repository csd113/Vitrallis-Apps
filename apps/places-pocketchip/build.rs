use std::{env, fs, io, path::PathBuf};

fn main() -> io::Result<()> {
    // The terminal lines are derived from the shipped Markdown during compilation.
    // Bundle the full current entry and the next four release headings offline.
    println!("cargo:rerun-if-changed=CHANGELOG.md");
    let markdown = fs::read_to_string("CHANGELOG.md")?;
    let version = env!("CARGO_PKG_VERSION");
    let mut release = 0usize;
    let mut notes = String::new();
    for line in markdown.lines() {
        if let Some(heading) = line.strip_prefix("## ") {
            release = release.saturating_add(1);
            if release > 5 {
                break;
            }
            if release == 1 && heading.split_whitespace().next() != Some(version) {
                return Err(io::Error::other(
                    "CHANGELOG.md does not start with Cargo's package version",
                ));
            }
            if release == 2 {
                notes.push_str("\n### Earlier releases\n");
            }
            notes.push_str("## ");
        } else if release != 1 {
            continue;
        }
        let text = line.strip_prefix("## ").unwrap_or(line);
        notes.push_str(&text.replace('—', "-").replace('’', "'").replace('`', ""));
        notes.push('\n');
    }
    if release == 0 {
        return Err(io::Error::other(
            "CHANGELOG.md must contain a release heading",
        ));
    }
    let out = env::var_os("OUT_DIR").ok_or_else(|| io::Error::other("Cargo OUT_DIR is not set"))?;
    fs::write(PathBuf::from(out).join("release-notes.txt"), notes)
}
