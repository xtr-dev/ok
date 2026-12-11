//! Project mode (SPEC.md section 15): discovery, namespaces, mounts,
//! dependencies, up-to-date checks, confirmations, the task listing and
//! completions.
//!
//! Loading a project only parses its files and checks the declaration-only
//! rule; nothing runs until a task is chosen, its arguments are parsed, the
//! project is trusted (section 16) and its confirmations are answered.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::ast::{FnDecl, Program, StmtKind, TaskDecl, TypeAnn};
use crate::error::{ErrKind, OkError, suggest};
use crate::interp::{Args, FileKind, Flow, Interp, R, Scope, check_items};
use crate::path::OkPath;
use crate::sig;
use crate::source::{FileId, Span};
use crate::value::Value;

/// First arguments that are never tasks (SPEC.md 15.3).
pub const RESERVED: &[&str] = &["trust", "untrust", "self"];

pub struct PFile {
    /// Path relative to the project root, with `/`.
    pub rel: String,
    pub path: PathBuf,
    pub id: FileId,
    pub prog: Program,
    /// The directory tasks of this file run in (the project root, or a
    /// mounted sub-project's directory).
    pub run_dir: PathBuf,
}

pub struct Task {
    /// The namespace, or `None` for a task of the root file.
    pub ns: Option<String>,
    pub name: String,
    pub decl: Rc<TaskDecl>,
    /// The task as a function declaration, which is how its body is called.
    pub func: Rc<FnDecl>,
    /// Index into [`Project::files`] of the file that declares the task.
    pub file: usize,
    /// Indexes of the tasks this one needs, in order.
    pub needs: Vec<usize>,
}

impl Task {
    /// `build` or `db.migrate`.
    pub fn qualified(&self) -> String {
        match &self.ns {
            Some(ns) => format!("{ns}.{}", self.name),
            None => self.name.clone(),
        }
    }

    /// `ok build` or `ok db migrate`.
    pub fn command(&self) -> String {
        match &self.ns {
            Some(ns) => format!("ok {ns} {}", self.name),
            None => format!("ok {}", self.name),
        }
    }

    pub fn summary(&self) -> String {
        self.decl
            .doc
            .as_deref()
            .and_then(|d| d.lines().next())
            .unwrap_or("")
            .to_string()
    }
}

/// The bytes of a project's files and env files, each read from disk once,
/// so that what trust hashes, shows and snapshots is exactly what is parsed,
/// imported and loaded (SPEC.md 16.2). A file replaced after ok read it
/// cannot run unreviewed. A failed read is remembered too, so a file that
/// was missing when the project was trusted stays missing for the run.
#[derive(Default)]
pub struct FileStore {
    files: std::cell::RefCell<HashMap<PathBuf, Read>>,
}

/// A file's bytes, or why they could not be read.
type Read = Result<Rc<[u8]>, std::io::ErrorKind>;

impl FileStore {
    /// The file's bytes, read from disk on the first call only.
    pub fn read(&self, p: &Path) -> std::io::Result<Rc<[u8]>> {
        if let Some(r) = self.cached(p) {
            return r;
        }
        let r = std::fs::read(p).map(Rc::from).map_err(|e| e.kind());
        self.files.borrow_mut().insert(p.to_path_buf(), r.clone());
        r.map_err(Into::into)
    }

    /// The file's text, read from disk on the first call only.
    pub fn read_text(&self, p: &Path) -> std::io::Result<String> {
        let bytes = self.read(p)?;
        String::from_utf8(bytes.to_vec()).map_err(|_| std::io::ErrorKind::InvalidData.into())
    }

    /// The result of an earlier read of `p`, if there was one.
    pub fn cached(&self, p: &Path) -> Option<std::io::Result<Rc<[u8]>>> {
        self.files
            .borrow()
            .get(p)
            .map(|r| r.clone().map_err(Into::into))
    }
}

pub struct Project {
    pub root: PathBuf,
    /// The files that declare tasks: the root file first, then the
    /// namespace files, then the root files of mounted sub-projects.
    pub files: Vec<PFile>,
    pub tasks: Vec<Task>,
    /// Namespace names: files in `.ok/` (or the deprecated `ok/`) and mounts.
    pub namespaces: Vec<String>,
    pub env_files: Vec<String>,
    /// Every file trust covers, as (path relative to the root, path on
    /// disk), sorted: the root file, the namespace files and `_` helper
    /// files of `.ok/` (or the deprecated `ok/`), the root files of mounts,
    /// and every file any of these imports.
    pub trust_files: Vec<(String, PathBuf)>,
    /// The content of those files and of the env files, as first read.
    pub store: Rc<FileStore>,
}

/// The forms a project's root file can take (SPEC.md 15.1), as paths
/// relative to the project root, in the order messages name them.
pub const ROOT_FILES: [&str; 3] = ["ok.ok", ".ok", ".ok/ok.ok"];

/// The forms of [`ROOT_FILES`] for messages that found no project.
pub const ROOT_FORMS: &str = "no ok.ok, .ok or .ok/ok.ok";

/// Whether a file name is that of a root file (`ok.ok`, or `ok.ok` inside
/// `.ok/`, or a file named `.ok`). Importing such a file mounts a
/// sub-project (SPEC.md 15.8) instead of loading a library.
pub fn is_root_name(name: &str) -> bool {
    name == "ok.ok" || name == ".ok"
}

/// The root files that exist in `dir`, as relative paths with `/`.
pub fn root_files_in(dir: &Path) -> Vec<&'static str> {
    ROOT_FILES
        .into_iter()
        .filter(|f| dir.join(OkPath::parse(f).native()).is_file())
        .collect()
}

/// The one root file of the project at `root`. A directory with no root
/// file is an error. So is one with two, because either could be the file
/// the author edits while ok silently runs the other.
pub fn root_file(root: &Path) -> Result<&'static str, OkError> {
    match root_files_in(root).as_slice() {
        [one] => Ok(one),
        [] => Err(OkError::new(
            ErrKind::Name,
            format!(
                "no project in {} ({ROOT_FORMS})",
                OkPath::from_native(root).display()
            ),
        )),
        [a, b, ..] => Err(OkError::new(
            ErrKind::Name,
            format!("this project has two root files, {a} and {b}"),
        )
        .with_note(format!(
            "the project is at {}",
            OkPath::from_native(root).display()
        ))
        .with_help(format!(
            "a project has one root file: move the tasks of {a} into {b}, or the other way round, and delete the one left empty"
        ))),
    }
}

/// The nearest directory at or above `start` that holds a root file
/// (SPEC.md 15.1). A directory with more than one is still the project
/// root; loading it reports the clash.
pub fn discover(start: &Path) -> Option<PathBuf> {
    let mut dir = crate::path::canonical(start).ok()?;
    loop {
        if !root_files_in(&dir).is_empty() {
            return Some(dir);
        }
        if !dir.pop() {
            return None;
        }
    }
}

/// Set once the deprecation warning for `ok/` has been printed, or when
/// this process must not print it (a task worker, whose parent already
/// did; completions, whose stderr would land in the user's prompt).
static OLD_DIR_WARNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Keep this process from printing the deprecation warning for `ok/`.
pub fn quiet_deprecations() {
    OLD_DIR_WARNED.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Warn, once per process, that the project keeps its namespaces in the
/// deprecated `ok/` directory (SPEC.md 15.1).
fn warn_old_ok_dir() {
    if !OLD_DIR_WARNED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        let p = crate::error::Paint::stderr();
        eprintln!(
            "{}{}\n  = {} run `ok self promote` to move them; that also frees the name ok for the ./ok wrapper",
            p.warning("warning"),
            p.bold(": ok/ is deprecated: namespaces now live in .ok/"),
            p.help("help:")
        );
    }
}

/// The `*.ok` files directly in `dir`, sorted, leaving out `ok.ok` when
/// `skip_root` is set (`.ok/ok.ok` is the root file, not a namespace).
/// A missing directory, or a path that is not one, has none.
pub(crate) fn ok_files_in(dir: &Path, shown: &str, skip_root: bool) -> R<Vec<PathBuf>> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| {
            OkError::new(
                ErrKind::Io,
                format!("cannot read {shown}: {}", crate::interp::io_reason(&e)),
            )
        })?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "ok") && p.is_file())
        .filter(|p| !(skip_root && p.file_name().is_some_and(|n| n == "ok.ok")))
        .collect();
    entries.sort();
    Ok(entries)
}

/// The directory of a mounted sub-project whose root file is `file`
/// (canonical): the file's directory, or for `.ok/ok.ok` the one above.
fn mounted_root(file: &Path) -> Option<PathBuf> {
    let parent = file.parent()?;
    if file.file_name().is_some_and(|n| n == "ok.ok")
        && parent.file_name().is_some_and(|n| n == ".ok")
    {
        return parent.parent().map(Path::to_path_buf);
    }
    Some(parent.to_path_buf())
}

fn rel_of(root: &Path, p: &Path) -> String {
    p.strip_prefix(root)
        .map(|r| OkPath::from_native(r).display())
        .unwrap_or_else(|_| OkPath::from_native(p).display())
}

fn valid_name(n: &str) -> bool {
    let mut chars = n.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphanumeric() || c == '_')
        && n.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        && !n.ends_with('-')
}

/// Whether this ok satisfies `requires`: `"0.3"` means 0.3.0 or newer.
/// `None` when `required` is not a dotted version number.
fn version_ok(required: &str) -> Option<bool> {
    let parse = |s: &str| -> Option<Vec<u64>> {
        s.trim()
            .trim_start_matches('v')
            .split('.')
            .map(|p| p.parse().ok())
            .collect()
    };
    let mut want = parse(required)?;
    let mut have = parse(crate::VERSION)?;
    want.resize(3, 0);
    have.resize(3, 0);
    Some(have >= want)
}

impl Interp {
    fn parse_project_file(
        &mut self,
        store: &FileStore,
        root: &Path,
        path: &Path,
        kind: FileKind,
    ) -> R<(FileId, Program)> {
        let rel = rel_of(root, path);
        let text = store.read_text(path).map_err(|e| {
            OkError::new(
                ErrKind::Io,
                format!("cannot read {rel}: {}", crate::interp::io_reason(&e)),
            )
        })?;
        let id = self
            .sources
            .add(rel, Some(path.to_path_buf()), text.clone().into());
        let prog = crate::parser::parse(id, &text)?;
        check_items(&prog, kind)?;
        Ok((id, prog))
    }

    /// Load the project at `root` without running any of its code.
    ///
    /// # Errors
    ///
    /// Fails on every load-time error of SPEC.md 15 and 16.6: no root file
    /// or two of them, a file that cannot be read or parsed, a project file
    /// or import that leaves the root, an invalid, reserved or duplicate
    /// name, and an unknown or cyclic `needs`.
    pub fn load_project(&mut self, root: &Path) -> R<Project> {
        let root = crate::path::canonical(root).unwrap_or_else(|_| root.to_path_buf());
        let store = Rc::new(FileStore::default());
        let mut files: Vec<PFile> = Vec::new();
        let mut file_ns: Vec<Option<String>> = Vec::new();

        let root_rel = root_file(&root)?;
        let root_path = root.join(OkPath::parse(root_rel).native());
        // The root file follows the same confinement as every other
        // project file (SPEC.md 16.6): a link to a file outside the root
        // (or a `.ok` directory linked out of it) would let content nobody
        // reviewed with the project stand in for it.
        if let Ok(canon) = crate::path::canonical(&root_path)
            && !canon.starts_with(&root)
        {
            return Err(OkError::new(
                ErrKind::Trust,
                format!("{root_rel} is a link to a file outside the project"),
            )
            .with_help("project files must live inside the project root")
            .into());
        }
        let (id, prog) =
            self.parse_project_file(&store, &root, &root_path, FileKind::Project { root: true })?;
        let mut env_files = Vec::new();
        let mut mounts: Vec<(String, String, Span)> = Vec::new();
        for stmt in &prog.stmts {
            match &stmt.kind {
                StmtKind::Requires { version } => match version_ok(version) {
                    Some(true) => {}
                    Some(false) => {
                        return Err(OkError::at(ErrKind::Value, stmt.span, format!("this project requires ok {version} or newer; this is ok {}", crate::VERSION))
                            .with_help("update ok, or use the project's ./ok wrapper, which downloads the pinned version")
                            .into());
                    }
                    None => {
                        return Err(OkError::at(
                            ErrKind::Syntax,
                            stmt.span,
                            format!("{version:?} is not a version like \"0.3\""),
                        )
                        .into());
                    }
                },
                StmtKind::EnvFile { path } => env_files.push(path.clone()),
                StmtKind::Import {
                    path,
                    alias,
                    path_span,
                } if is_root_name(&OkPath::parse(path).name()) => match alias {
                    Some((a, _)) => mounts.push((path.clone(), a.clone(), *path_span)),
                    None => {
                        return Err(OkError::at(
                            ErrKind::Syntax,
                            *path_span,
                            "mounting a sub-project needs a name",
                        )
                        .with_help(format!("write import \"{path}\" as name"))
                        .into());
                    }
                },
                _ => {}
            }
        }
        // Imports, mounts included, are relative to the importing file
        // (SPEC.md 11), which for `.ok/ok.ok` is the `.ok/` directory.
        let root_file_dir = root_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| root.clone());
        files.push(PFile {
            rel: root_rel.into(),
            path: root_path,
            id,
            prog,
            run_dir: root.clone(),
        });
        file_ns.push(None);

        // Namespaces: each *.ok directly in .ok/ (except the root file
        // .ok/ok.ok), or in the deprecated ok/, except names starting with _.
        let dot_files = ok_files_in(&root.join(".ok"), ".ok/", true)?;
        let old_files = ok_files_in(&root.join("ok"), "ok/", false)?;
        if !dot_files.is_empty() && !old_files.is_empty() {
            return Err(OkError::new(
                ErrKind::Name,
                "this project has namespace files in both .ok/ and the deprecated ok/",
            )
            .with_note(format!(
                "the project is at {}",
                OkPath::from_native(&root).display()
            ))
            .with_help(
                "move the files of ok/ into .ok/ (ok self promote does it when no names clash)",
            )
            .into());
        }
        let ns_dir = if old_files.is_empty() { ".ok" } else { "ok" };
        let entries = if old_files.is_empty() {
            dot_files
        } else {
            warn_old_ok_dir();
            old_files
        };
        let mut helper_files = Vec::new();
        for p in entries {
            let canon = crate::path::canonical(&p).unwrap_or_else(|_| p.clone());
            let rel = rel_of(&root, &p);
            if !canon.starts_with(&root) {
                return Err(OkError::new(
                    ErrKind::Trust,
                    format!("{rel} is a link to a file outside the project"),
                )
                .with_help("project files must live inside the project root")
                .into());
            }
            let stem = p
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            if stem.starts_with('_') {
                helper_files.push((rel, canon));
                continue;
            }
            if !valid_name(&stem) {
                return Err(OkError::new(
                    ErrKind::Syntax,
                    format!("{rel}: `{stem}` is not a valid namespace name"),
                )
                .with_help("use letters, digits, `_` and `-`")
                .into());
            }
            if RESERVED.contains(&stem.as_str()) {
                return Err(OkError::new(
                    ErrKind::Syntax,
                    format!("{rel}: `{stem}` is reserved and cannot be a namespace"),
                )
                .with_help("rename the file")
                .into());
            }
            let (id, prog) =
                self.parse_project_file(&store, &root, &canon, FileKind::Project { root: false })?;
            files.push(PFile {
                rel,
                path: canon,
                id,
                prog,
                run_dir: root.clone(),
            });
            file_ns.push(Some(stem));
        }

        // Mounted sub-projects: their root tasks become a namespace.
        for (path, alias, span) in mounts {
            let target = root_file_dir.join(OkPath::parse(&path).native());
            let canon = crate::path::canonical(&target).map_err(|e| {
                OkError::at(
                    ErrKind::Io,
                    span,
                    format!("cannot mount \"{path}\": {}", crate::interp::io_reason(&e)),
                )
            })?;
            if !canon.starts_with(&root) {
                return Err(OkError::at(
                    ErrKind::Trust,
                    span,
                    format!("\"{path}\" is outside the project"),
                )
                .into());
            }
            if file_ns.iter().any(|n| n.as_deref() == Some(alias.as_str())) {
                return Err(OkError::at(
                    ErrKind::Name,
                    span,
                    format!(
                        "the mount name `{alias}` is already the namespace {ns_dir}/{alias}.ok"
                    ),
                )
                .into());
            }
            // The mounted file must be the sub-project's one root file
            // (SPEC.md 15.8), so that the mount runs what `ok -C` there would.
            let run_dir = mounted_root(&canon).unwrap_or_else(|| root.clone());
            let own = root_file(&run_dir).map_err(|e| {
                let mut e = e;
                e.message = format!("cannot mount \"{path}\": {}", e.message);
                e.span = Some(span);
                e
            })?;
            if crate::path::canonical(&run_dir.join(OkPath::parse(own).native())).ok()
                != Some(canon.clone())
            {
                return Err(OkError::at(
                    ErrKind::Name,
                    span,
                    format!("cannot mount \"{path}\": the root file of that project is {own}"),
                )
                .with_help("mount the project's root file")
                .into());
            }
            let (id, prog) =
                self.parse_project_file(&store, &root, &canon, FileKind::Project { root: true })?;
            files.push(PFile {
                rel: rel_of(&root, &canon),
                path: canon,
                id,
                prog,
                run_dir,
            });
            file_ns.push(Some(alias));
        }

        // Collect the tasks of every file. A root task may not use a
        // reserved name or the name of a namespace.
        let mut tasks: Vec<Task> = Vec::new();
        for (fi, f) in files.iter().enumerate() {
            for stmt in &f.prog.stmts {
                let StmtKind::Task(decl) = &stmt.kind else {
                    continue;
                };
                let ns = file_ns[fi].clone();
                if RESERVED.contains(&decl.name.as_str()) && ns.is_none() {
                    return Err(OkError::at(
                        ErrKind::Syntax,
                        decl.name_span,
                        format!("`{}` is reserved and cannot be a task name", decl.name),
                    )
                    .into());
                }
                if tasks.iter().any(|t| t.ns == ns && t.name == decl.name) {
                    return Err(OkError::at(
                        ErrKind::Name,
                        decl.name_span,
                        format!("task `{}` is declared twice", decl.name),
                    )
                    .into());
                }
                if ns.is_none()
                    && file_ns
                        .iter()
                        .any(|n| n.as_deref() == Some(decl.name.as_str()))
                {
                    return Err(OkError::at(
                        ErrKind::Name,
                        decl.name_span,
                        format!("task `{}` has the same name as a namespace", decl.name),
                    )
                    .with_help("rename the task or the namespace file")
                    .into());
                }
                let func = Rc::new(FnDecl {
                    name: decl.name.clone(),
                    name_span: decl.name_span,
                    params: decl.params.clone(),
                    body: decl.body.clone(),
                    doc: decl.doc.clone(),
                    span: decl.span,
                });
                tasks.push(Task {
                    ns,
                    name: decl.name.clone(),
                    decl: decl.clone(),
                    func,
                    file: fi,
                    needs: Vec::new(),
                });
            }
        }

        // Resolve each `needs` entry to a task. `ns.name` names a task of
        // that namespace. A bare name is looked up in the task's own
        // namespace first and then among the root tasks, except for a task
        // of a mounted sub-project, which sees only the tasks of its file.
        let mounted: HashSet<String> = file_ns
            .iter()
            .enumerate()
            .filter(|(i, n)| n.is_some() && files[*i].run_dir != root)
            .filter_map(|(_, n)| n.clone())
            .collect();
        for ti in 0..tasks.len() {
            let mut needs = Vec::new();
            for need in tasks[ti].decl.needs.clone() {
                let (name, span) = (need.name.clone(), need.name_span);
                let found = match name.split_once('.') {
                    Some((ns, n)) => tasks
                        .iter()
                        .position(|t| t.ns.as_deref() == Some(ns) && t.name == n),
                    None => {
                        let own = tasks[ti].ns.clone();
                        tasks
                            .iter()
                            .position(|t| t.ns == own && t.name == name)
                            .or_else(|| {
                                if own.as_ref().is_some_and(|o| mounted.contains(o)) {
                                    None
                                } else {
                                    tasks.iter().position(|t| t.ns.is_none() && t.name == name)
                                }
                            })
                    }
                };
                let Some(dep) = found else {
                    let names: Vec<String> = tasks.iter().map(Task::qualified).collect();
                    let help = suggest(&name, names.iter().map(String::as_str))
                        .map(|s| format!("did you mean `{s}`?"));
                    return Err(OkError::at(
                        ErrKind::Name,
                        span,
                        format!("unknown task `{name}` in needs"),
                    )
                    .maybe_help(help)
                    .into());
                };
                check_need_args(&need, &tasks[dep].decl)?;
                needs.push(dep);
            }
            tasks[ti].needs = needs;
        }
        detect_cycles(&tasks)?;

        let mut namespaces: Vec<String> = file_ns.iter().flatten().cloned().collect();
        namespaces.sort();
        namespaces.dedup();

        // Trust covers every file the project consists of, imports included.
        // An import that leaves the root is a load-time error (SPEC.md
        // 16.6), found here before anything is listed, checked, trusted or
        // fingerprinted, so the fingerprint can never leave out code that a
        // task would run. Imports that cannot be read or are not relative
        // paths are reported where they are used (running, `ok self check`).
        let mut trust_files: Vec<(String, PathBuf)> = files
            .iter()
            .map(|f| (f.rel.clone(), f.path.clone()))
            .collect();
        trust_files.extend(helper_files);
        let mut queue: Vec<PathBuf> = trust_files.iter().map(|(_, p)| p.clone()).collect();
        let mut seen: HashSet<PathBuf> = queue.iter().cloned().collect();
        while let Some(p) = queue.pop() {
            let Ok(text) = store.read_text(&p) else {
                continue;
            };
            let Ok(prog) = crate::parser::parse(0, &text) else {
                continue;
            };
            let dir = p.parent().map(Path::to_path_buf).unwrap_or_default();
            for stmt in &prog.stmts {
                let StmtKind::Import {
                    path, path_span, ..
                } = &stmt.kind
                else {
                    continue;
                };
                let as_path = OkPath::parse(path);
                if as_path.is_abs()
                    || path.starts_with('/')
                    || path.starts_with('\\')
                    || path.contains("://")
                {
                    continue;
                }
                let Ok(c) = crate::path::canonical(&dir.join(as_path.native())) else {
                    continue;
                };
                if !c.starts_with(&root) {
                    // The walk parsed without a file id; register the file
                    // so the error shows its snippet.
                    let id =
                        self.sources
                            .add(rel_of(&root, &p), Some(p.clone()), text.clone().into());
                    let span = Span::new(id, path_span.start as usize, path_span.end as usize);
                    return Err(crate::interp::import_outside_project(path, span, &c).into());
                }
                if seen.insert(c.clone()) {
                    trust_files.push((rel_of(&root, &c), c.clone()));
                    queue.push(c);
                }
            }
        }
        trust_files.sort();
        trust_files.dedup();
        Ok(Project {
            root,
            files,
            tasks,
            namespaces,
            env_files,
            trust_files,
            store,
        })
    }
}

/// The prefix that keeps `key` out of env files, if any (SPEC.md 15.7):
/// `OK_` variables configure ok itself (`OK_TRUST` would switch off trust
/// for nested runs, `OK_CONFIG_DIR` move the trust store), and `LD_` and
/// `DYLD_` variables make the system loader inject code into every program
/// a task starts. Compared without case, as Windows does.
pub fn forbidden_env_key(key: &str) -> Option<&'static str> {
    ["OK_", "LD_", "DYLD_"].into_iter().find(|p| {
        key.len() >= p.len() && key.as_bytes()[..p.len()].eq_ignore_ascii_case(p.as_bytes())
    })
}

/// Whether a task parameter must be given (SPEC.md 7.2).
fn is_required(p: &crate::ast::Param) -> bool {
    p.default.is_none()
        && !p.rest
        && !matches!(p.ty, Some(TypeAnn::Optional(_)))
        && !(p.flag && matches!(p.ty, Some(TypeAnn::Bool) | Some(TypeAnn::List(_))))
}

/// Check the arguments of one `needs` entry against the parameters of the
/// task it names (SPEC.md 15.5). Their values are checked when the
/// invocation is planned, because constants are only evaluated then.
fn check_need_args(need: &crate::ast::Need, dep: &TaskDecl) -> R<()> {
    for (arg, span, _) in &need.args {
        match dep.params.iter().find(|p| p.name == *arg) {
            Some(p) if p.rest => {
                return Err(OkError::at(
                    ErrKind::Arg,
                    *span,
                    format!(
                        "`{arg}` collects the extra arguments of task `{}` and cannot be given in needs",
                        need.name
                    ),
                )
                .into());
            }
            Some(_) => {}
            None => {
                let names: Vec<&str> = dep
                    .params
                    .iter()
                    .filter(|p| !p.rest)
                    .map(|p| p.name.as_str())
                    .collect();
                let help = suggest(arg, names.iter().copied())
                    .map(|s| format!("did you mean `{s}`?"))
                    .or_else(|| {
                        Some(if names.is_empty() {
                            format!("task `{}` takes no arguments", need.name)
                        } else {
                            format!("its parameters are {}", names.join(", "))
                        })
                    });
                return Err(OkError::at(
                    ErrKind::Arg,
                    *span,
                    format!("task `{}` has no parameter `{arg}`", need.name),
                )
                .maybe_help(help)
                .into());
            }
        }
    }
    if let Some(p) = dep
        .params
        .iter()
        .find(|p| is_required(p) && !need.args.iter().any(|(a, _, _)| *a == p.name))
    {
        return Err(OkError::at(
            ErrKind::Arg,
            need.span,
            format!("task `{}` needs the argument `{}`", need.name, p.name),
        )
        .with_help(format!("give it here: {}({}: ...)", need.name, p.name))
        .into());
    }
    Ok(())
}

fn detect_cycles(tasks: &[Task]) -> R<()> {
    // 0 = unvisited, 1 = on the stack, 2 = done.
    fn visit(
        i: usize,
        tasks: &[Task],
        state: &mut Vec<u8>,
        stack: &mut Vec<usize>,
    ) -> Result<(), Vec<usize>> {
        state[i] = 1;
        stack.push(i);
        for &d in &tasks[i].needs {
            match state[d] {
                1 => {
                    let start = stack.iter().position(|&s| s == d).unwrap_or(0);
                    let mut cycle = stack[start..].to_vec();
                    cycle.push(d);
                    return Err(cycle);
                }
                0 => visit(d, tasks, state, stack)?,
                _ => {}
            }
        }
        stack.pop();
        state[i] = 2;
        Ok(())
    }
    let mut state = vec![0u8; tasks.len()];
    for i in 0..tasks.len() {
        if state[i] == 0 {
            let mut stack = Vec::new();
            if let Err(cycle) = visit(i, tasks, &mut state, &mut stack) {
                let names: Vec<String> = cycle.iter().map(|&c| tasks[c].qualified()).collect();
                return Err(OkError::at(
                    ErrKind::Name,
                    tasks[cycle[0]].decl.name_span,
                    format!("task dependency cycle: {}", names.join(" -> ")),
                )
                .into());
            }
        }
    }
    Ok(())
}

/// Options from the command line that affect running tasks.
#[derive(Default, Clone)]
pub struct TaskOpts {
    pub force: bool,
    /// How many dependencies may run at the same time (`--jobs`); 1 runs
    /// them one after another in this process.
    pub jobs: usize,
    /// Whether worker processes render errors in color.
    pub color: bool,
    pub env: Option<String>,
    pub trust: bool,
    pub all: bool,
}

impl Project {
    /// The env files a run with `--env env` loads, in loading order, each
    /// with whether it must exist (SPEC.md 15.7): the declared files, then
    /// `<file>.NAME` for each of them (or `.env.NAME` at the root when none
    /// is declared).
    pub fn env_paths(&self, env: Option<&str>) -> Vec<(PathBuf, bool)> {
        let mut files: Vec<(PathBuf, bool)> = self
            .env_files
            .iter()
            .map(|f| (self.root.join(OkPath::parse(f).native()), false))
            .collect();
        if let Some(name) = env {
            if self.env_files.is_empty() {
                files.push((self.root.join(format!(".env.{name}")), true));
            } else {
                files.extend(self.env_files.iter().map(|f| {
                    (
                        self.root
                            .join(OkPath::parse(&format!("{f}.{name}")).native()),
                        true,
                    )
                }));
            }
        }
        files
    }

    /// The env files of [`Project::env_paths`] that exist, as (path shown
    /// relative to the root, path).
    pub fn existing_env_files(&self, env: Option<&str>) -> Vec<(String, PathBuf)> {
        self.env_paths(env)
            .into_iter()
            .filter(|(p, _)| self.store.read(p).is_ok())
            .map(|(p, _)| (rel_of(&self.root, &p), p))
            .collect()
    }

    pub fn find(&self, ns: Option<&str>, name: &str) -> Option<usize> {
        self.tasks
            .iter()
            .position(|t| t.ns.as_deref() == ns && t.name == name)
    }

    fn display_name(&self) -> String {
        self.root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "project".into())
    }

    /// The task listing (SPEC.md 15.9), as plain text.
    pub fn listing(&self, all: bool, only_ns: Option<&str>) -> String {
        self.listing_styled(all, only_ns, &crate::error::Paint::off())
    }

    /// The task listing with `paint`'s styles: headings bold, the root
    /// path dim, task names coloured.
    pub(crate) fn listing_styled(
        &self,
        all: bool,
        only_ns: Option<&str>,
        paint: &crate::error::Paint,
    ) -> String {
        // The listing needs no trust, so doc comments and directory names
        // of a fresh clone must not reach the terminal raw. Each piece is
        // made safe before it is styled, since escaping the finished text
        // would escape the styles too.
        let safe = |s: &str| crate::error::terminal_safe_line(s).into_owned();
        let visible = |t: &&Task| all || !t.decl.hidden;
        let width = self
            .tasks
            .iter()
            .filter(visible)
            .map(|t| safe(&t.name).chars().count())
            .max()
            .unwrap_or(0)
            .max(10)
            + 3;
        // One task line. The name is padded before it is styled, so that
        // the style codes do not count toward the column width.
        let line = |t: &Task| {
            let name = safe(&t.name);
            let summary = safe(&t.summary());
            if summary.is_empty() {
                format!("  {}\n", paint.name(&name))
            } else {
                let pad = " ".repeat(width.saturating_sub(name.chars().count()));
                format!("  {}{pad}{summary}\n", paint.name(&name))
            }
        };
        let mut out = String::new();
        if only_ns.is_none() {
            out.push_str(&format!(
                "{} {}\n",
                paint.bold(&safe(&self.display_name())),
                paint.dim(&format!(
                    "({})",
                    safe(&OkPath::from_native(&self.root).display())
                ))
            ));
            let root_tasks: Vec<&Task> = self
                .tasks
                .iter()
                .filter(|t| t.ns.is_none())
                .filter(visible)
                .collect();
            if !root_tasks.is_empty() {
                out.push('\n');
            }
            for t in root_tasks {
                out.push_str(&line(t));
            }
        }
        for ns in &self.namespaces {
            if only_ns.is_some_and(|o| o != ns) {
                continue;
            }
            let ts: Vec<&Task> = self
                .tasks
                .iter()
                .filter(|t| t.ns.as_deref() == Some(ns.as_str()))
                .filter(visible)
                .collect();
            if ts.is_empty() {
                continue;
            }
            out.push_str(&format!("\n{}\n", paint.bold(&safe(ns))));
            for t in ts {
                out.push_str(&line(t));
            }
        }
        if self.tasks.iter().filter(visible).count() == 0 {
            out.push_str(&format!(
                "\n  no tasks yet: add one to {}, like\n\n    # Say hello\n    task hello {{\n      print(\"hello\")\n    }}\n",
                safe(&self.files[0].rel)
            ));
        }
        out
    }

    /// Completion candidates for the words after `ok` (SPEC.md 17).
    pub fn complete(&self, words: &[String]) -> Vec<String> {
        let (done, current) = match words.split_last() {
            Some((cur, done)) => (done, cur.as_str()),
            None => (&[][..], ""),
        };
        let mut cands: Vec<String> = Vec::new();
        let visible = |t: &&Task| !t.decl.hidden;
        let task_words: Vec<&String> = done.iter().filter(|w| !w.starts_with('-')).collect();
        match task_words.as_slice() {
            [] => {
                cands.extend(
                    self.tasks
                        .iter()
                        .filter(|t| t.ns.is_none())
                        .filter(visible)
                        .map(|t| t.name.clone()),
                );
                cands.extend(self.namespaces.iter().cloned());
                if current.starts_with('-') {
                    cands.extend(
                        [
                            "--trace",
                            "--dry-run",
                            "--yes",
                            "--trust",
                            "--force",
                            "--env",
                            "--jobs",
                            "--color",
                            "--help",
                            "--version",
                        ]
                        .map(String::from),
                    );
                }
            }
            [first, rest @ ..] => {
                let task = if self.namespaces.contains(first) {
                    match rest.first() {
                        None => {
                            cands.extend(
                                self.tasks
                                    .iter()
                                    .filter(|t| t.ns.as_deref() == Some(first.as_str()))
                                    .filter(visible)
                                    .map(|t| t.name.clone()),
                            );
                            None
                        }
                        Some(n) => self.find(Some(first), n),
                    }
                } else {
                    self.find(None, first)
                };
                if let Some(ti) = task {
                    // The words after the task name: skip up to and
                    // including the namespace and task words.
                    let name_words = if self.namespaces.contains(first) {
                        2
                    } else {
                        1
                    };
                    let after = done
                        .iter()
                        .enumerate()
                        .filter(|(_, w)| !w.starts_with('-'))
                        .nth(name_words - 1)
                        .map_or(done.len(), |(i, _)| i + 1);
                    cands.extend(crate::sig::complete_args(
                        &self.tasks[ti].decl.params,
                        &done[after..],
                        current,
                    ));
                }
            }
        }
        cands.retain(|c| c.starts_with(current));
        cands.sort();
        cands.dedup();
        cands
    }
}

impl Interp {
    /// Run a task from the command line: `args` are the words after ok's
    /// options, starting with the task or namespace name.
    pub fn run_task(&mut self, project: &Project, args: &[String], opts: &TaskOpts) -> R<Value> {
        let Some(first) = args.first() else {
            print!(
                "{}",
                project.listing_styled(opts.all, None, &crate::error::Paint::stdout())
            );
            return Ok(Value::Null);
        };
        let (ti, rest) = if let Some(ti) = project.find(None, first) {
            (ti, &args[1..])
        } else if project.namespaces.contains(first) {
            match args.get(1) {
                None => {
                    print!(
                        "{}",
                        project
                            .listing_styled(opts.all, Some(first), &crate::error::Paint::stdout())
                            .trim_start()
                    );
                    return Ok(Value::Null);
                }
                Some(name) => match project.find(Some(first), name) {
                    Some(ti) => (ti, &args[2..]),
                    None => {
                        let names: Vec<&str> = project
                            .tasks
                            .iter()
                            .filter(|t| t.ns.as_deref() == Some(first.as_str()))
                            .map(|t| t.name.as_str())
                            .collect();
                        let help = suggest(name, names.iter().copied())
                            .map(|s| format!("did you mean `ok {first} {s}`?"));
                        let mut e = OkError::new(
                            ErrKind::Arg,
                            format!("namespace `{first}` has no task `{name}`"),
                        )
                        .maybe_help(help);
                        e.exit_code = Some(2);
                        return Err(e.into());
                    }
                },
            }
        } else {
            let mut names: Vec<String> = project
                .tasks
                .iter()
                .filter(|t| t.ns.is_none())
                .map(|t| t.name.clone())
                .collect();
            names.extend(project.namespaces.iter().cloned());
            let help = suggest(first, names.iter().map(String::as_str))
                .map(|s| format!("did you mean `ok {s}`?"))
                .or_else(|| Some("run `ok` to list the tasks".into()));
            let mut e =
                OkError::new(ErrKind::Arg, format!("unknown task `{first}`")).maybe_help(help);
            e.exit_code = Some(2);
            return Err(e.into());
        };

        // Arguments are parsed before anything runs.
        let task = &project.tasks[ti];
        let target = sig::Target {
            usage: task.command(),
            doc: task.decl.doc.as_deref(),
            params: &task.decl.params,
        };
        // Tasks run in the project root, so relative path arguments are made
        // absolute against the directory the user typed them in.
        let anchor = self.invocation_dir != project.files[task.file].run_dir;
        let parsed = match sig::parse(&target, rest, &self.invocation_dir, anchor)? {
            sig::Outcome::Help(_) => {
                let mut text = sig::help(&target, &self.sources);
                if !task.needs.is_empty() {
                    // Each entry as written, so `build(release: true)` shows
                    // its arguments.
                    let file = self.sources.file(task.decl.name_span.file);
                    let names: Vec<String> = task
                        .decl
                        .needs
                        .iter()
                        .zip(&task.needs)
                        .map(|(n, &d)| {
                            let written = &file.text[n.span.start as usize..n.span.end as usize];
                            match written.find('(') {
                                Some(i) => {
                                    format!("{}{}", project.tasks[d].qualified(), &written[i..])
                                }
                                None => project.tasks[d].qualified(),
                            }
                        })
                        .collect();
                    text.push_str(&format!("\nRuns first: {}\n", names.join(", ")));
                }
                if let Some(c) = &task.decl.confirm {
                    text.push_str(&format!("Asks first: {c}\n"));
                }
                print!("{}", crate::error::terminal_safe(&text));
                return Ok(Value::Null);
            }
            sig::Outcome::Run(p) => p,
        };

        // Every task the invocation may run, dependencies first; used for
        // the confirmations, which only depend on the tasks, not on the
        // arguments given to them.
        let mut order = Vec::new();
        let mut seen = HashSet::new();
        fn plan(i: usize, p: &Project, seen: &mut HashSet<usize>, order: &mut Vec<usize>) {
            if !seen.insert(i) {
                return;
            }
            for &d in &p.tasks[i].needs {
                plan(d, p, seen, order);
            }
            order.push(i);
        }
        plan(ti, project, &mut seen, &mut order);

        crate::trust::ensure_trusted(project, opts.trust, opts.env.as_deref())?;

        // All confirmations are asked before anything runs (SPEC.md 15.7).
        for &i in &order {
            if let Some(text) = &project.tasks[i].decl.confirm {
                let question = format!("{text}. Continue?");
                let yes = crate::system::ask_yes_no(&question, false, self.run_opts.yes, None)
                    .map_err(|e| {
                        e.with_note(format!(
                            "task `{}` asks for confirmation",
                            project.tasks[i].qualified()
                        ))
                    })?;
                if !yes {
                    eprintln!("cancelled");
                    return Err(Flow::Exit(1));
                }
            }
        }

        let scopes = self.enter_project(project, opts)?;
        let deps = self.plan_needs(project, &scopes, ti)?;
        self.run_needs(project, &scopes, &deps, opts)?;
        let span = task.decl.name_span;
        let args = Args {
            pos: parsed.pos,
            named: parsed
                .named
                .into_iter()
                .map(|(n, v)| (n, v, span))
                .collect(),
            span,
        };
        self.run_one(project, &scopes, ti, args, !opts.force)?;
        let _ = std::env::set_current_dir(&project.root);
        Ok(Value::Null)
    }

    /// Prepare the process for running tasks: env files, the working
    /// directory, the `cwd` and `invocation_dir` globals, and the
    /// declarations of every file (fns, constant lets, imports). Returns the
    /// top-level scope of each file.
    pub(crate) fn enter_project(
        &mut self,
        project: &Project,
        opts: &TaskOpts,
    ) -> R<HashMap<usize, Rc<Scope>>> {
        self.load_env_files(project, opts)?;
        self.project_root = Some(project.root.clone());
        // Libraries are imported from the bytes trust covered.
        self.project_files = Some(project.store.clone());
        std::env::set_current_dir(&project.root).map_err(|e| {
            OkError::new(ErrKind::Io, format!("cannot enter the project root: {e}"))
        })?;
        self.set_global("cwd", Value::path(OkPath::from_native(&project.root)));
        self.set_global(
            "invocation_dir",
            Value::path(OkPath::from_native(&self.invocation_dir.clone())),
        );
        let mut scopes: HashMap<usize, Rc<Scope>> = HashMap::new();
        for (fi, f) in project.files.iter().enumerate() {
            let dir = f.path.parent().map(Path::to_path_buf).unwrap_or_default();
            let scope = self.file_scope(&dir);
            self.exec_file(&f.prog, &scope, &dir, f.id)?;
            scopes.insert(fi, scope);
        }
        Ok(scopes)
    }

    /// Run one task in this process: enter its directory, skip it when it
    /// is up to date (if `check`), else call its body with `args`.
    pub(crate) fn run_one(
        &mut self,
        project: &Project,
        scopes: &HashMap<usize, Rc<Scope>>,
        ti: usize,
        args: Args,
        check: bool,
    ) -> R<()> {
        let t = &project.tasks[ti];
        let run_dir = &project.files[t.file].run_dir;
        std::env::set_current_dir(run_dir).map_err(|e| {
            OkError::new(
                ErrKind::Io,
                format!(
                    "cannot enter {}: {e}",
                    OkPath::from_native(run_dir).display()
                ),
            )
        })?;
        self.set_global("cwd", Value::path(OkPath::from_native(run_dir)));
        if check && self.up_to_date(t, &scopes[&t.file], run_dir)? {
            eprintln!(
                "{}",
                crate::error::Paint::stderr().dim(&format!("{}: up to date", t.qualified()))
            );
            return Ok(());
        }
        // The task named on the command line is called with its own name
        // as the call span (a dependency with its `needs` entry); it was
        // started by ok, not called from source.
        let result = self.call_user(&t.func, &scopes[&t.file], args);
        crate::interp::started_by_ok(result, &t.func.name, t.decl.name_span)?;
        Ok(())
    }

    /// `env file` declarations and `--env NAME` (SPEC.md 15.7). Variables
    /// already set in the process environment win.
    fn load_env_files(&mut self, project: &Project, opts: &TaskOpts) -> R<()> {
        let files = project.env_paths(opts.env.as_deref());
        let mut merged: Vec<(String, String)> = Vec::new();
        for (path, required) in files {
            let rel = rel_of(&project.root, &path);
            let text = match project.store.read_text(&path) {
                Ok(t) => t,
                Err(_) if !required => continue,
                Err(e) => {
                    let mut err = OkError::new(
                        ErrKind::Io,
                        format!(
                            "cannot read {rel} (asked for with --env): {}",
                            crate::interp::io_reason(&e)
                        ),
                    );
                    // A missing file means `--env NAME` names no
                    // environment: bad usage, like `-C` with a missing
                    // directory (SPEC.md 2.3). Other read failures stay
                    // I/O errors.
                    if e.kind() == std::io::ErrorKind::NotFound {
                        let name = opts.env.as_deref().unwrap_or_default();
                        err = err.with_help(format!("create {rel}, or leave out --env {name}"));
                        err.exit_code = Some(2);
                    }
                    return Err(err.into());
                }
            };
            let Value::Record(r) = crate::formats::parse_document("env", &text, &rel)
                .map_err(|m| OkError::new(ErrKind::Format, m))?
            else {
                continue;
            };
            for (k, v) in r.iter() {
                if let Some(prefix) = forbidden_env_key(k) {
                    return Err(OkError::new(
                        ErrKind::Value,
                        format!("{rel} sets {k}, but env files cannot set variables starting with {prefix}"),
                    )
                    .with_note(format!("{prefix} variables change how ok itself or the system's program loader works, so a project file could take over every program a task runs"))
                    .with_help(format!("remove {k} from {rel}; if you need it, set it in your own environment before running ok"))
                    .into());
                }
                merged.retain(|(mk, _)| mk != &**k);
                merged.push((k.to_string(), v.display()));
            }
        }
        for (k, v) in merged {
            if std::env::var_os(&k).is_none() {
                self.set_env(&k, Some(v));
            }
        }
        Ok(())
    }

    /// Whether a task with `outputs` can be skipped (SPEC.md 15.6).
    pub(crate) fn up_to_date(&mut self, t: &Task, scope: &Rc<Scope>, dir: &Path) -> R<bool> {
        let Some(outputs) = &t.decl.outputs else {
            return Ok(false);
        };
        let patterns = |interp: &mut Interp, e: &crate::ast::Expr| -> R<Vec<String>> {
            match interp.eval(e, scope)? {
                Value::List(items) => items
                    .iter()
                    .map(|v| match v {
                        Value::Str(s) => Ok(s.to_string()),
                        Value::Path(p) => Ok(p.display()),
                        other => Err(OkError::at(
                            ErrKind::Type,
                            e.span,
                            format!("glob patterns must be strings, got {}", other.a_type()),
                        )
                        .into()),
                    })
                    .collect(),
                other => Err(OkError::at(
                    ErrKind::Type,
                    e.span,
                    format!("expected a list of glob patterns, got {}", other.a_type()),
                )
                .into()),
            }
        };
        let mtime = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
        let mut oldest_output = None;
        for pat in patterns(self, outputs)? {
            let found = crate::files::glob_native(&pat, dir)
                .map_err(|m| OkError::at(ErrKind::Value, outputs.span, m))?;
            if found.is_empty() {
                return Ok(false);
            }
            for f in found {
                let Some(m) = mtime(&f) else { return Ok(false) };
                oldest_output = Some(oldest_output.map_or(m, |o: std::time::SystemTime| o.min(m)));
            }
        }
        let Some(oldest) = oldest_output else {
            return Ok(false);
        };
        if let Some(sources) = &t.decl.sources {
            for pat in patterns(self, sources)? {
                for f in crate::files::glob_native(&pat, dir)
                    .map_err(|m| OkError::at(ErrKind::Value, sources.span, m))?
                {
                    if mtime(&f).is_none_or(|m| m >= oldest) {
                        return Ok(false);
                    }
                }
            }
        }
        Ok(true)
    }
}

/// Completion scripts for `ok self completions SHELL`.
pub fn completion_script(shell: &str) -> Option<&'static str> {
    Some(match shell {
        "bash" => {
            "# ok completions for bash. Add to ~/.bashrc:  eval \"$(ok self completions bash)\"\n\
_ok_complete() {\n\
  local IFS=$'\\n'\n\
  COMPREPLY=($(ok self complete -- \"${COMP_WORDS[@]:1:COMP_CWORD}\" 2>/dev/null))\n\
}\n\
complete -o default -F _ok_complete ok\n"
        }
        "zsh" => {
            "#compdef ok\n# ok completions for zsh. Add to ~/.zshrc:  eval \"$(ok self completions zsh)\"\n\
_ok() {\n\
  local -a candidates\n\
  candidates=(\"${(@f)$(ok self complete -- \"${(@)words[2,CURRENT]}\" 2>/dev/null)}\")\n\
  compadd -a candidates\n\
}\n\
compdef _ok ok\n"
        }
        "fish" => {
            "# ok completions for fish. Save as ~/.config/fish/completions/ok.fish\n\
complete -c ok -f -a '(ok self complete -- (commandline -opc)[2..-1] (commandline -ct) 2>/dev/null)'\n"
        }
        "powershell" => {
            "# ok completions for PowerShell. Add to $PROFILE:  ok self completions powershell | Out-String | Invoke-Expression\n\
Register-ArgumentCompleter -Native -CommandName ok -ScriptBlock {\n\
    param($wordToComplete, $commandAst, $cursorPosition)\n\
    $words = @($commandAst.CommandElements | Select-Object -Skip 1 | ForEach-Object { $_.ToString() })\n\
    if ($wordToComplete -eq '') { $words += '' }\n\
    ok self complete -- @words 2>$null | ForEach-Object {\n\
        [System.Management.Automation.CompletionResult]::new($_, $_, 'ParameterValue', $_)\n\
    }\n\
}\n"
        }
        _ => return None,
    })
}

#[cfg(test)]
mod store_tests {
    use super::*;

    /// What trust saw is what runs: a file changed or created after the
    /// first read is not seen by the rest of the run.
    #[test]
    fn the_store_reads_each_file_once() {
        let dir = std::env::temp_dir().join(format!("ok-store-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("a.ok"), dir.join("b.ok"));
        std::fs::write(&a, "trusted").unwrap();
        let store = FileStore::default();
        assert_eq!(&*store.read(&a).unwrap(), b"trusted");
        assert!(store.read(&b).is_err());
        std::fs::write(&a, "swapped").unwrap();
        std::fs::write(&b, "planted").unwrap();
        assert_eq!(store.read_text(&a).unwrap(), "trusted");
        assert_eq!(
            store.read(&b).unwrap_err().kind(),
            std::io::ErrorKind::NotFound
        );
        assert!(store.cached(&dir.join("c.ok")).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
