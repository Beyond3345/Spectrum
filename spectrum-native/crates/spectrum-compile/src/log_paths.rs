//! A compile's log with a copy's paths (Jyutping's auto mode, the page colour's, a preview) as the project's.

use std::path::Path;

use regex::{NoExpand, RegexBuilder};

fn slashed(path: &Path) -> Option<String> {
    let s = path.to_str()?;
    Some(if std::path::MAIN_SEPARATOR == '/' {
        s.to_owned()
    } else {
        s.replace(std::path::MAIN_SEPARATOR, "/")
    })
}

// TeX breaks its log lines at this many characters
const WIDTH: usize = 79;

/// The log with a copy's paths (under `from`) as the project's (`to`). TeX breaks its lines at 79
/// characters, which a path can span: such a run of lines is joined, changed and broken again; every other line is
/// left as it is. Windows line ends stay; on Windows the copy's path matches in any case.
pub fn copy_log_paths(log: &str, from: &Path, to: &Path) -> String {
    if log.is_empty() {
        return String::new();
    }
    if log.contains("\r\n") {
        return copy_log_paths(&log.replace("\r\n", "\n"), from, to).replace('\n', "\r\n");
    }
    let (Some(old), Some(now)) = (slashed(from), slashed(to)) else {
        return log.to_owned();
    };
    if old.is_empty() {
        return log.to_owned();
    }
    let Ok(copy_path) = RegexBuilder::new(&regex::escape(&old))
        .case_insensitive(cfg!(windows))
        .build()
    else {
        return log.to_owned();
    };
    // and where TeX cut its start off (<*> ...ab12/jyutping/jyutping-x1Y2z3/main.tex)
    let base = old.rsplit('/').next().unwrap_or(&old);
    let Ok(cut) = RegexBuilder::new(&format!(r"\.\.\.\S*?{}/", regex::escape(base))).build() else {
        return log.to_owned();
    };
    let now_dir = format!("{now}/");

    let mut out: Vec<String> = Vec::new();
    let mut group: Vec<&str> = Vec::new();
    let mut flush = |group: &mut Vec<&str>| {
        let whole = group.concat();
        let changed = copy_path.replace_all(&whole, NoExpand(&now));
        let changed = cut.replace_all(&changed, NoExpand(&now_dir)).into_owned();
        if changed == whole {
            out.extend(group.iter().map(|l| (*l).to_owned()));
        } else {
            let chars: Vec<char> = changed.chars().collect();
            if chars.is_empty() {
                out.push(String::new());
            }
            out.extend(chars.chunks(WIDTH).map(|c| c.iter().collect()));
        }
        group.clear();
    };
    for line in log.split('\n') {
        group.push(line);
        if line.chars().count() != WIDTH {
            flush(&mut group);
        }
    }
    if !group.is_empty() {
        flush(&mut group);
    }
    out.join("\n")
}
