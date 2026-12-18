# Decisions

A dated log of design decisions that the project brief left open
(the brief was `PROMPT.md`, removed before the first public release; it is
in the git history). One paragraph each, with the reason. Newest entries go at the bottom of
their date. When a decision is reversed, add a new entry that says so; do not
edit the old one.

## 2026-11-24 (M0)

**Repository: one published package with a library and a thin binary.** The
crate `ok-lang` contains `src/lib.rs` (the language) and `src/main.rs` (the
`ok` binary, a few lines). A separate binary crate would force publishing two
crates to crates.io for no gain. Test-only helpers (fixture commands, the
fuzz targets) get their own unpublished crates when they arrive.

**Toolchain pinned to Rust 1.90.0, edition 2024.** `rust-toolchain.toml` pins
the version used locally and in CI so that clippy and rustfmt agree
everywhere. It is bumped deliberately, in its own commit.

**Licence tooling: cargo-deny and cargo-about.** cargo-deny rejects copyleft
licences (MPL included, since it is file-level copyleft) and unknown
sources; cargo-about generates `THIRD_PARTY.md` from a template. CI fails if
`THIRD_PARTY.md` is out of date.

**`and`, `or`, `not` instead of `&&`, `||`, `!`.** Words read correctly for
people who do not know C-family syntax, and `!` is already used by `run!`.
The lexer recognises `&&`, `||` and `!x` and suggests the words.

**No truthiness.** Conditions must be `bool`. Python and JavaScript disagree
about whether `[]` is false, so any truthiness rule misleads half the
readers. The error message suggests the explicit test.

**`/` on two ints gives a float; no integer-division operator.** `7 / 2 ==
3.5` is what most readers expect. `//` would read as a comment to JavaScript
users, so floor division is spelled `floor(a / b)`.

**Value semantics for lists and records.** Assigning or passing a list never
creates shared mutable state; `var` bindings can be updated element-wise,
which rebinds to a modified copy (copy-on-write in the implementation). This
removes aliasing bugs from scripts, the place they hurt most.

**Method syntax is uniform function call syntax.** `x.f(a)` calls a record's
function field `f` if there is one, else `f(x, a)`. The brief uses both
styles (`trim`, `.contains(...)`, `.abs()`), and UFCS makes them the same
thing, so there is one set of functions to learn.

**Implicit closures cover whole expressions.** `.age >= 18 and .active` is one
closure, bounded by the nearest argument. This is what the brief's
`where .contains("ERROR")` suggests a reader expects, and extends it to
comparisons without new syntax.

**Juxtaposed calls only in pipeline stages.** `| where .active` and `| take
5` read naturally; allowing `print "x"` everywhere would make `f (x)` and
`f(x)` mean different things across the language. Restricting it to stages
keeps it unambiguous.

**Arrow closures (`x => expr`) plus `fn(x) { }`.** Arrows are the short form
for pipelines; `fn` is the block form. The arrow body stops at `|` so that
`| map x => x * 2 | sum` groups as it reads.

**Pipe has the lowest precedence.** `let n = xs | count` works without
parentheses. Comparing a pipeline result needs parentheses, and the error for
`xs | count > 3` says so.

**`??` and `?` for nulls and failures; no optional chaining.** `x? ?? d` covers
the common cases with two small rules. `?.` would add a third rule for
readers to learn.

**Triple-quoted strings with dedent.** Bash scripts use heredocs for
multi-line text; rewriting them needs a readable equivalent. The dedent rule
is the one Swift and Java text blocks use.

**Format specs in interpolation (`{x:>8}`).** Report-style scripts align
columns constantly. Python's mini-language subset is widely known, and
`{fmt(x, ">8")}` with nested quotes is harder to read.

**A `time` value kind.** The brief lists the value kinds; `time` is added
because `now()`, `stat().modified` and backup rotation need instants that
subtract to durations (`now() - f.modified > 30d`). Representing times as
integers would make that arithmetic error-prone. Flagged for review in the M0
report.

**Command capture is decided by syntactic position.** A `run` whose value is
unused (an expression statement) streams live; anywhere else it captures.
This is the brief's rule ("with `let r =` they are captured") made precise,
and it does not depend on runtime behaviour. A `run` as the last statement of
a function body is still live, so `fn build() { run cargo build }` shows
cargo's output.

**Captured output has trailing newlines stripped.** `(run git rev-parse
HEAD).out` is used directly as a value far more often than byte-exact output
is needed; `bytes: true` gives the raw bytes.

**Command options use `with {...}` in command mode and named arguments in the
function form.** A trailing `{...}` would collide with `{}` interpolation.
`with` is only special when followed by `{`, so `run echo with care` still
passes `with` as an argument.

**Redirect targets are one command-mode word.** `> build.log`, `> "a b.txt"`
and `> {out_dir / "dump.sql"}` all work. Treating the target as a general
expression would make `> build.log` an undefined-variable error, and would
make `run a < "in" | lines` ambiguous.

**No stderr redirection operators in v1.** Capturing (`let r = run ...`) and
`run!` cover the usual `2>/dev/null` and `2>&1` uses; adding `2>` would bring
in more shell syntax. Logged in IDEAS.md.

**Shell habits are errors with fixes.** `&&`, `;`, `FOO=1 cmd`, `$(...)` and
unquoted `(` in commands are rejected with an explanation, rather than being
passed as literal arguments that silently do the wrong thing.

**`.bat`/`.cmd` files are started through CreateProcess with Rust's hardened
batch quoting.** Windows cannot start a batch file without the batch
interpreter; that is the OS loading a script, not ok building a shell command
line. Arguments that cannot be quoted safely for a batch file are refused.

**`--dry-run` also skips mutating file and network operations.** A dry run
that skips `run` but still executes `remove(dist)` would be dangerous. Reads
still happen so the script can make decisions.

**Paths display with `/` everywhere and convert to native form at the
boundary.** Golden tests and logs are identical across OSes. `\` is a
separator only on Windows, so Unix file names containing `\` stay
representable. `..` is resolved lexically after a normal component, because
readers expect `a/b/../c` to be `a/c`.

**`path / absolute` gives the absolute path.** Same as Python's pathlib and
Rust's `Path::join`; it lets `cwd / user_input` accept absolute input.

**`remove` succeeds on missing paths and refuses dangerous roots.** It
behaves like `rm -rf` (returning whether anything was removed), but never
removes `/`, the home directory or the project root.

**`copy(src, dst)` never means "copy into".** The destination is always the
exact path. `cp`'s "into a directory if it exists" rule makes scripts behave
differently on the second run.

**`hash` rejects plain strings.** `hash("file.txt")` could mean the file or
the text; requiring `path()` or `bytes()` removes the guess.

**`fetch` raises on HTTP status 400 and above by default.** Consistent with
`run` failing on a nonzero exit. `check: false` returns the response instead.

**Lazy values memoise on second use.** Streaming is guaranteed for a pipeline
that consumes a `read` directly; a lazy value bound to a variable and used
twice is buffered so both uses see the same data. Re-reading the file would
make values change under the script.

**`read` of `.txt` gives text; `lines` streams it.** The brief's `read("log.txt")
| lines` keeps working and `read("notes.txt")` gives the whole text, as
readers expect. The `lines` format is available explicitly.

**`group` returns a record keyed by `str(key)`.** Records print, serialise and
iterate naturally (`for level, items in groups`). Integer keys become strings,
which is the JSON behaviour.

**`uniq` does not require sorted input.** It keeps first occurrences, which is
what people usually mean; Unix `uniq`'s adjacency rule is a frequent bug.

**`first`/`last`/`min`/`max` of an empty list are `null`.** Combined with `??`
this reads well (`xs | max ?? 0`); indexing stays strict.

**YAML: 1.2 core schema; library chosen in M2.** `serde_yaml` is archived, so
M2 picks a maintained permissively licensed parser (candidates:
`yaml-rust2`, `saphyr`).

**CSV writing takes the header from the first record.** Collecting the union
of keys would force materialising a lazy list; extra keys in later records are
errors so data is never silently dropped.

**`.env` files have no variable expansion.** Implementations disagree about
`${X}` syntax and escaping; not expanding is predictable.

**Libraries are declaration-only.** Any imported file may contain only `fn`,
constant `let` and `import`. Importing never runs code, in scripts or
projects, so import order cannot matter.

**Flag parameters are keyword-only.** `--name` parameters are passed as named
arguments in code and as `--name` on the command line, so a signature reads
the same in both places. `--dry-run` binds `dry_run`.

**No short flags in v1.** Declaring them needs extra syntax; logged in
IDEAS.md.

**`requires "0.3"` is a minimum version.** Caret semantics would make a
project refuse to run on 0.4, which surprises readers of the line.

**`env file` only in the root `ok.ok`, missing file ignored.** `.env` files
are usually untracked, so a fresh clone must still work. Process environment
wins over file values (the dotenv convention). `--env NAME` files must exist
because the user asked for them explicitly.

**`needs` resolves names in the same namespace first, then the root.**
Namespaced tasks usually depend on siblings. Dependencies run sequentially,
depth first, in listed order; parallelism is in IDEAS.md.

**All confirmations are asked before anything runs.** A dependency chain
should not do half its work and then ask.

**Up-to-date checks use modification times only in v1.** The brief makes a
content-hash mode optional; mtimes match Make and need no state file.

**Mounted sub-projects expose only their root tasks.** Keeps the one-level
namespace rule of v1; mounted tasks run in the sub-project's directory
because that is where their author expects them to run.

**Trust is content-addressed and recorded per root.** A fingerprint that was
trusted anywhere is trusted; the per-root snapshot exists to show a diff when
the content changes. Moving a project to a new directory therefore does not
re-prompt if its content is unchanged, and any change does.

**`--trust`/`OK_TRUST=1` do not record trust.** CI runs should not grow a
trust store; trust is recorded only by an explicit `ok trust` or the `t`
answer.

**Exit code 2 for usage errors, 1 for everything else ok raises.** Child
command failures keep the child's code, timeouts use 124 like `timeout(1)`.

**Release artefacts are raw binaries plus `SHA256SUMS`.** The bootstrap
wrappers then need no archive tool; `THIRD_PARTY.md` and the licence files are
attached next to the binaries. The release workflow only creates a draft.

## 2026-11-24 (M0 review)

**The published package is named `okrun`.** Requested by Bas; the name is free
on crates.io. The library is `okrun`, the binary stays `ok`. This replaces the
`ok-lang` name used earlier today.

**Toolchain pinned to Rust 1.100.0.** Bumped from 1.90.0 to the current
stable release, which also lets the current cargo-deny run locally.

**A `quiet` option silences a command.** Requested in review: a `run` statement
streams its output live, and some commands (downloads, `cargo fetch`, `npm ci`)
are only noise. `with {quiet: true}` captures and discards stdout and stderr,
but a failure still reports the stderr tail, so silencing never hides why
something broke.

## 2026-11-24 (M1)

**Interpreter layout: one module per stage.** `lexer` (including command
mode), `parser`, `ast`, `interp` (evaluator and module loading), `value`,
`path`, `format` (format specs), `builtins`, `error`, `source`, `cli`. Nested
syntax (interpolations, command words) is lexed into nested token lists so
the parser never re-scans text.

**The interpreter runs on a thread with a 256 MiB stack, and calls nest at
most 2000 deep.** Default main-thread stacks differ per OS (1 MiB on Windows,
8 MiB on Linux), so without this the same script could overflow on one OS and
not another. The stack is reserved virtual memory, not allocated up front.
The parser limits expression nesting to 150 and the lexer interpolation
nesting to 32, so no input can crash them.

**Errors are not boxed in `Result`s.** Clippy's `result_large_err` is allowed
crate-wide: errors are the cold path, and boxing them everywhere would add
noise across the interpreter for no measurable gain.

**Records compare equal regardless of key order.** Two records with the same
keys and values describe the same data; insertion order matters for display
and serialisation, not identity.

**`round` rounds halves away from zero.** It is what most people learned at
school and what Rust, JavaScript's `Math.round` for positives, and spreadsheets
do; Python's banker's rounding surprises readers.

**Printing to a closed stdout ends the script quietly with exit code 0.** A
script piped into `head` should stop, not report an error the user caused on
purpose.

**Until M2, `range` builds a list and refuses more than ten million
numbers.** Lazy ranges belong with the lazy lists of M2; the cap keeps a typo
from exhausting memory in the meantime.

**Until M4, `main` runs only when it needs no arguments.** Command-line
parsing from the signature is M4's job; a script whose `main` needs arguments
reports that the feature is not implemented yet instead of guessing.

**Unimplemented features are reported, never silently skipped.** `run`,
project tasks, trust and most `ok self` commands parse, and evaluating them
gives "not implemented yet (milestone Mx)".

**Fuzzing: a cargo-fuzz crate outside the workspace plus an in-tree random
test.** cargo-fuzz needs nightly, so `fuzz/` is excluded from the workspace
and runs in its own CI job. Its dependency `libfuzzer-sys` is MIT/Apache-2.0
and NCSA (permissive); it is never linked into the shipped binary. A
deterministic random-input test in `tests/no_panic.rs` runs in every build.

**Help for names from other languages.** Unknown functions such as `length`,
`push` or `toUpperCase` get a pointer to the ok equivalent, in addition to the
edit-distance suggestions.

**GitHub Actions only run when started by hand, for now.** Requested by Bas
during M1: checks run locally instead. The workflows stay in the repository
with a `workflow_dispatch` trigger so they can be run on demand or switched
back on by restoring their triggers. The cost is that macOS and Windows
behaviour is not verified while CI is off.

## 2026-11-24 (M2)

**Format crates: serde_json, csv, toml and yaml-rust2.** All MIT/Apache-2.0
(csv is also Unlicense), well maintained, and pure Rust. serde_json and toml
use their `preserve_order` features so records keep the document's key order.
yaml-rust2 replaces the archived serde_yaml and implements the YAML 1.2 core
schema (`yes` and `no` stay strings). `.env` parsing is hand-written; no crate
matched the no-expansion rule.

**Lazy values are materialised when bound, stored or passed to a
non-streaming function, instead of being memoised on second use.** The M0
spec said a lazy value used twice keeps what was read so far. Materialising
at the boundary gives the same results with a much simpler rule ("a pipeline
streams; a variable holds the whole thing"), and it means laziness can never
leak into code that does not expect it. SPEC.md 13.2 now says so.

**A juxtaposed pipeline stage takes exactly one argument.** With
comma-separated juxtaposed arguments, `print(xs | count, ys | count)` parsed
as `count(xs, ys | count)`; readers expect two arguments to `print`. Stages
needing more arguments use parentheses, as all M0 examples already did.

**`write` refuses a likely argument swap.** `write("out.txt", "hello")` would
silently create a file named `hello`. When the value is a short string with
a known data-file extension and the path has none, `write` stops with a hint.
A real need to write such a string to an extension-less file can pass the
format explicitly or use a path value: `write("out.txt", path("hello"),
"text")` still triggers it, so the check is narrow by design and logged as a
known corner.

**YAML merge keys are applied.** `<<: *defaults` is technically YAML 1.1,
but CI and compose files rely on it everywhere; reading them without merging
would give surprising records.

**JSON integers beyond 64 bits become floats.** Matches SPEC.md 13.3; such
values (IDs from other systems) print without an exponent, as Rust formats
them, which keeps them readable.

**A `{` inside a double-quoted string gets a dedicated hint.** JSON written
in double quotes is the most common way to trip over interpolation, so the
error says to escape the brace or use a single-quoted string.

## 2026-11-25 (M3)

**Commands use `std::process` directly; program lookup is ok's own.** Rust's
`Command` does not search `PATHEXT` on Windows, so ok resolves the program
itself (PATH, then PATHEXT on Windows; never the current directory; on Unix
only executable files) and passes the full path. Batch files are then run by
the standard library, whose argument quoting for `.bat`/`.cmd` was hardened
for CVE-2024-24576 and refuses arguments it cannot pass safely.

**Exit codes 127 and 126 for "not found" and "cannot start".** The same
codes shells use, so a CI log reads the same as before the switch to ok.

**`env.set` keeps an overlay instead of changing the process environment.**
`std::env::set_var` is `unsafe` in Rust 2024 because it races with other
threads, and the workspace forbids `unsafe`. The overlay is consulted by
`env.NAME` and applied to every child, which is all a script can observe.

**`run a | run b` connects the pipes directly.** The stdout of `a` becomes
the stdin of `b` without passing through ok; other values piped into a
command are written to its stdin from a helper thread.

**A pipeline that stops reading kills the command.** `run yes | take 3`
would otherwise block forever. The command's exit status is then ignored
(SPEC.md 9.5).

**Network: ureq with rustls (ring) and the platform certificate verifier.**
No OpenSSL, so the binary stays static; certificates come from the OS store,
as users expect from curl. `rustls-platform-verifier` brings in
`webpki-root-certs` (CDLA-Permissive-2.0, a permissive data licence for the
Mozilla root list), which was added to the cargo-deny allow list.

**Archives: zip (deflate only), tar and flate2, all pure Rust.** Optional zip
codecs (bzip2, zstd, AES) are off to keep the binary small and the licences
simple. Extraction checks every member path and link target itself instead
of trusting the crates.

**Times: jiff.** It reads the system time zone on every OS without extra
crates and formats with strftime patterns. Golden tests set `TZ=UTC`.

**Hashing: RustCrypto sha2, sha1 and md-5; regexes: regex; globs: globset
with ok's own directory walk.** The walk starts at the pattern's literal
prefix, stops at the pattern's depth when there is no `**`, and prunes
excluded directories.

**Dot-files in `glob`: one rule for all levels.** They are included when the
pattern has any component starting with `.` or with `hidden: true`. Matching
per component, as the M0 spec put it, would be slower and harder to explain.

**`ok-fixture`: a test-only program instead of system tools.** Tests of
`run` call `ok-fixture echo|args|cat|exit|lines|forever|env|pwd|...`, which
behaves identically on every OS. It lives in its own unpublished crate.

## 2026-11-25 (M4)

**Arguments are parsed before any code runs.** A script with `main` gets its
command line checked against the signature first, so a typo in a flag exits
with code 2 before the top-level statements have done anything.

**`--help` intercepts only before `--`.** `ok tool.ok -- --help` passes
`--help` to the script as a positional value.

**Relative `path` arguments resolve against `invocation_dir`.** In script
mode that is the working directory, so the value stays relative and prints
as typed; in project mode, where tasks run in the project root, the path is
made absolute so it still means what the user typed.

**`list[T]` flags default to `[]`.** A repeatable flag that is never given is
an empty list, not a missing-argument error.

**`--flag=value` and `--flag value` are both accepted; switches accept
`--flag`, `--no-flag` and `--flag=true|false`.**

## 2026-11-25 (M5)

**Tasks run with the process working directory set to the project root.**
Changing ok's own working directory (rather than only passing `cwd` to
commands) makes every relative path in a task, from `read` to `glob` to
`run`, mean the same thing. Mounted sub-project tasks switch to their
directory for their duration.

**A task's declarations load before its dependencies run, but only after
trust and confirmations.** Order: parse everything, pick the task, parse its
arguments, check trust, ask confirmations, load env files, evaluate
declarations, run the plan. Nothing a project contains runs before the user
approved it.

**`ok NAMESPACE` alone lists the namespace.** It is the natural "what can I
run here" question and costs nothing.

**`ok self fmt` changes whitespace only.** A formatter that rebuilds code from
the syntax tree would need comment preservation everywhere; one that only
re-indents cannot change a program's meaning. Every example is kept in this
format by a test.

**`ok self check` checks structure, not undefined names.** A sound name
check needs the full scope rules (hoisting, imports, implicit closures, match
bindings) and false positives would erode trust in it; it is left for a
later version and logged in IDEAS.md.

**The version moved to 0.1.0 during M5.** Project files say `requires
"0.1"`, which a 0.0.0 binary refuses; the version is the one being built.

## 2026-11-25 (M6)

**The trust store is JSON plus snapshot directories.** `trust.json` lists
entries (root, mode, fingerprint, time); `snapshots/<fingerprint>/` holds the
trusted files for diffs. Both are plain files a user can inspect or delete.

**The diff is computed in ok, not by a crate.** Project files are small, and
a longest-common-subsequence line diff with three lines of context is about
fifty lines of code; it avoids a dependency for one prompt.

**`OK_CONFIG_DIR` overrides the store location.** Tests need an isolated
store, and users with unusual setups can point it elsewhere.

**An empty answer to the trust prompt means no.** Pressing Enter must never
run someone else's code.

## 2026-11-25 (M7)

**`ok self init` pins checksums from the release's `SHA256SUMS`.** A binary
cannot contain its own checksum, so `init` downloads the list published next
to the binaries (or reads it with `--checksums FILE`) and writes the hashes
into the wrappers. The wrappers verify before running and never run a
mismatching file.

**`ok.cmd` delegates to `ok.ps1`.** All logic lives in one PowerShell file;
the `.cmd` file only exists so that `ok.cmd build` works from cmd.exe.

**The examples run in the test suite with fake tools.** `ok-fixture` copied
as `git`, `docker`, `psql`, ... logs each call and answers from per-case
rules, which shows exactly which commands an example runs and makes the
output identical on every OS. Examples that call fixed internet hosts are
parsed but not run.

**`v0.1.0` is tagged locally only.** Pushing a tag starts the release
workflow once CI is on again, and publishing is Bas's call.

## 2026-11-25 (after v0.1.0)

**`fetch` and the archive functions stay built in; ok does not delegate them
to `curl`, `wget`, `zip` or `tar`.** Bas weighed the cost of keeping that code
tested and secure against delegating to system tools. Delegating would make
scripts depend on what each host has installed: Windows and many Linux
systems have no `zip`/`unzip`, and GNU tar, bsdtar and different `curl`
versions behave differently. Error reporting, the archive path checks and
`--dry-run` would also be lost. Scripts that prefer the system tool can
still use `run curl ...` or `run tar ...`. The price is that the network and
archive dependencies need watching: a security advisory for rustls, ureq,
zip, tar or flate2 means a patched ok release (see CLAUDE.md, Security
upkeep).

**CI runs automatically again.** Bas switched the push and pull-request
triggers back on, so every push to `main` is checked on Linux, macOS and
Windows. The release workflow still runs only when started by hand.

**The licence is MIT OR Apache-2.0 instead of CC0 1.0.** Bas chose it before
the first release. It is the usual licence of Rust crates, is OSI-approved,
and, unlike CC0, does not exclude patent rights (Apache-2.0 grants them
explicitly), which some companies and distributions require. The texts are
`LICENSE-MIT` and `LICENSE-APACHE`; `PROMPT.md` still mentions CC0 as the
original brief. Dependencies under CC0 stay allowed in `deny.toml`.

**`PROMPT.md` is removed from the repository.** Bas removed the original
brief before making the repository public: its setup notes were out of date
(crate name, licence), and everything that still matters is in `SPEC.md`,
`DECISIONS.md` and `CLAUDE.md`. It stays readable in the git history.

**A landing page and one-line install scripts on GitHub Pages.** `site/`
holds a static page and `install.sh` / `install.ps1`, served from
https://xtr-dev.github.io/ok/. Like the bootstrap wrappers, the install
scripts are a place where shell is acceptable: they only download the
latest release binary, check it against that release's `SHA256SUMS`, and
put it on the PATH. The Pages workflow runs both scripts on Linux, macOS and
Windows before publishing, so a broken script never goes live.

## 2026-11-26 (M9)

**stderr redirects are `2>`, `2>>` and `2>&1`, recognised only as a word
start.** These are the forms people already type, so they read without
explanation; the M0 decision to leave them out is reversed now that the
owner approved them. Only an unquoted `2` directly followed by `>` at the
start of a word is a stream number, so `run echo 2 > x` keeps passing the
argument `2` and `x2>y` passes `x2`. Other shell descriptor forms (`>&2`,
`1>`, `&>`, `3>`) stay errors or plain words rather than growing a
descriptor syntax nobody asked for.

**`2>&1` means "stderr goes where stdout goes", independent of order.** In a
shell, `2>&1 > f` and `> f 2>&1` differ, which is a classic trap. ok treats
redirects as a set of destinations, so both send everything to `f`. When ok
reads stdout itself (captured or piped), stdout and stderr share one pipe,
so the interleaving is the one the command produced.

**A stream takes at most one redirect.** `> a > b` silently used the last
target before; now it is an error with a span, like `2> e.log 2>&1`, because
a second redirect of the same stream is always a mistake.

**Failures of commands with redirected stderr still explain themselves.**
With `2>&1` and captured output, the error shows the last 20 lines of the
merged output (labelled `output`, and given as the error record's `stderr`);
when stderr went to a file, the error names the file. A failure should never
leave the reader without a place to look.

**No stderr options in the function form.** `run(...)` has no `>` either;
command mode with `{...argv}` expresses every function-form call, so a
second spelling (`stderr: path`, `merge: true`) would add a way to say the
same thing without making any script clearer.

**Independent dependencies run in parallel by default, limited by
`--jobs N`.** The default is the number of CPUs ok may use; `-j1` restores
one-at-a-time running. Parallel by default is what makes `needs [lint,
test, build]` fast without anyone having to know a flag, and `-j1` is the
familiar spelling from make and cargo for the rare project that needs order.
Entries of one list are not ordered against each other; a task that needs
another first says so with its own `needs`.

**Parallel dependencies run in worker processes, not threads.** The
interpreter is a single-threaded tree-walker with `Rc` scopes, and a running
task owns process-wide state: the working directory (tasks `cd` into their
project or mounted sub-project), stdout and the terminal. A second `ok`
process started with an internal option gets all of that separately for
free, prints its own errors with its own source map, and needs no change to
the interpreter or a new dependency. Starting one costs a few milliseconds
and a re-parse of the project, which is small next to the commands a task
runs.

**Whether an instance runs in a worker is decided from the graph.** An
instance that is ordered against every other one (a chain, a single
dependency) runs in ok's own process, unprefixed and with the terminal,
exactly as in v0.1.0; only instances that really can overlap go to
workers. Deciding by timing (for example "in process when nothing else
happens to run") would make the output format and terminal access change
from run to run.

**Worker output is prefixed line by line, not buffered per task.** Each line
appears as `LABEL | line` as soon as it is complete, with labels padded to
the same width, which is the docker compose convention many readers know.
Buffering each task's output until it finishes would keep blocks together,
but long builds would show nothing for minutes and a hanging task would
show nothing at all.

**Tasks that run in parallel have no terminal for input.** Their stdin is
empty, so `prompt()` takes its default or fails and `confirm()` needs
`--yes`, with a note naming `--jobs 1`. Serialising questions across
processes would need a protocol between ok and its workers and would still
let other tasks' output interrupt a question; failing clearly can never
deadlock or garble the terminal. `confirm "text"` modifiers are unaffected,
since all of them are asked before anything runs.

**After a failure ok waits for the running workers instead of killing
them.** Killing an ok worker would not stop the commands it started (a
child process outlives its parent on every OS ok supports), and interrupting a command halfway can
leave files half written. No new task starts after the first failure, the
running ones finish with their output shown, and ok then reports the first
failure with that task's exit code.

**`--dry-run` always runs dependencies one at a time.** A dry run is read
as a plan, and a plan whose lines come out in a different order every time
is hard to read or compare.

**Workers check trust again, without asking, and the fingerprint.** A
worker runs the normal trust check non-interactively (the parent's approval
is in the store, or `--trust` is passed on), so starting a worker by hand
needs exactly the trust a normal run needs. The parent also passes the
fingerprint of the files it checked; a worker that reads different content
refuses to run, so only approved content runs although workers read the
files again.

**Dependency arguments are named, constant, and checked twice.**
`needs [build(release: true)]` uses the named-argument syntax of calls,
including for positional parameters, because a dependency list is read
far from the task's signature and a bare `true` would not say what it
means. Values are constant expressions, so loading and planning never run
project code. Names and required parameters are checked at load time with
spans; types are checked when the invocation is planned, before anything
runs, with the span of the value.

**An instance is a task plus the arguments given, compared as values.** The
same task with equal arguments runs once; different arguments run again,
which is what a build matrix (`build(target: "linux")`, `build(target:
"wasm32")`) needs. Defaults are not filled in for the comparison:
`build` and `build(release: false)` are two instances. Filling them in
would require evaluating parameter defaults, which may be any expression,
before the task runs; "the arguments as written" is easy to predict.

## 2026-11-26 (M10)

**`finally` is a keyword, and `try` takes `catch`, `finally`, or both in
that order.** A contextual word would have to be recognised after a closing
brace on the next line, which makes a statement starting with a variable
named `finally` change meaning; a keyword is unambiguous, and like every
keyword it still works as a field name and record key (`r.finally`). The
fixed order `catch` then `finally` matches how the blocks run.

**`finally` always runs, including on `exit()`; an error in `finally`
replaces the pending outcome.** Cleanup code (removing a lock file, stopping
a container) is written in `finally` precisely so that it runs on every way
out, and scripts often call `exit(code)` from helpers, so skipping
`finally` on `exit` would leak exactly what it exists to clean up. Temporary
files from `tempdir()`/`tempfile()` are removed at exit anyway (12.8), after
`finally` blocks have run. When `finally` fails, its error is the one that
continues, because it is the most recent problem and the one the reader of
the `finally` block can act on; the error it replaced is kept as a note so
nothing is lost silently. Ctrl-C still ends ok at once.

**`return`, `break` and `continue` cannot leave a `finally` block.** In
languages that allow it, a `return` in `finally` silently swallows the
error being propagated, which is a classic source of hidden failures. A
syntax error with a hint is clearer; inside a loop or function nested in
the `finally` block they work as usual. The value of a `finally` block is
discarded: the `try` expression yields the value of its `try` or `catch`
block, so adding cleanup never changes a result.

**`match` gets list and record patterns that test instead of fail.** They
use the shapes of `let` destructuring (7.1) so a reader recognises them, but
where `let` raises an error on a missing key or a wrong length, a pattern
simply does not match and the next arm is tried. Record patterns allow extra
keys, because records from JSON, `fetch` or `run` carry more fields than an
arm cares about. `..._` ignores the rest of a list, reusing `_` as in other
patterns instead of adding a bare `...`. Keys may be strings, as in record
literals, so headers like `"content-type"` can be matched.

**Every alternative of `|` must bind the same names, and a name is bound
once per pattern.** Otherwise the arm's body could refer to a name that the
matching alternative did not bind, which would only show up at run time.
This also applies to top-level alternatives such as `"a" | x =>`, which
were accepted before but could never be used safely; no example or test
used them. Exhaustiveness is not checked: a `match` with no matching arm
stays a run-time error that shows the value, as in 6.6.

**Choice types are ordinary type annotations, allowed on every parameter.**
`"admin" | "user"` is checked on calls of any `fn` like `int` or `path`, so
a helper that receives the value from `main` can declare the same type and a
typo in code fails at the call. ok has no annotations on `let`, so there is
no `let x: "a" | "b"`; adding annotations to bindings would be a separate
language change. Choices are plain string literals, case-sensitive and
without duplicates. Optional choices are written with a final `| null`
rather than `?`, because `"a" | "b"?` reads as if only `"b"` were optional.
A string literal default outside the choices is a load-time error, since
`--help` would otherwise advertise a default that fails.

**Choices show as the value placeholder of a flag (`--role <admin|user>`),
and as `[choices: ...]` for a positional argument.** The placeholder is
where a reader looks for what to type; a positional argument keeps its name
in the usage line because the name says what it is. A wrong value is an
argument error (exit code 2) listing every choice, with a suggestion from a
unique prefix (`prod` for `production`) or else from edit distance.
Completion offers the choices after a choice flag, after `--flag=`, and for
the next positional parameter.

**Short flags are declared after the long name and a comma:
`--verbose, -v: bool`.** This is the order and punctuation of the Options
column in `--help` and of most tools' documentation (`-v, --verbose`, with
the readable name first in a signature), so it reads as one parameter with
two spellings. An annotation or a separate declaration would put the two
names apart. A positional parameter cannot start with `-`, so the parser
never confuses the short form with the next parameter. The short form is
for the command line only; code still passes `verbose: true`.

**Switches group (`-vq`); a short flag with a value stands alone
(`-o out.json`).** Grouping switches is what users type out of habit. Values
glued to the letter (`-oout.json`) or grouped behind switches (`-vo x`) are
hard to read in a command line, so they are argument errors that show the
right form instead of being guessed. Before `--`, any argument that starts
with `-` and a letter is now a flag, as in other tools; `-5` and `-` stay
values, and other values that start with a dash go after `--`. This changes
scripts whose positional arguments started with `-` and a letter, which
used to be accepted as values; the error says to use `--`.

**`-h`, `-C` and `-e` cannot be declared as short flags.** `-h` prints help
everywhere, and ok's own `-C` and `-e` are kept free so a short option has
one meaning on any ok command line, and the "ok's own options go before the
name" hint keeps working. ok's other options have no short form, so their
long names may still be declared by tasks as before. A short form on a
`bool` flag that defaults to `true` is rejected too, because it could only
repeat the default. The usage line keeps the long names, which say what a
flag does; `--help` lists the short forms, and completion offers them only
after a single `-`, so the default candidate list stays readable.

**Compression is chosen by the `.gz` name, the format by the name without
it, and `gzip:` overrides the name.** `read("events.jsonl.gz")` should mean
what it says without extra arguments, and the inner extension is the
reader's natural cue for the format. An explicit format replaces only the
format, so `read(p, "bytes")` on a `.gz` file gives the decompressed bytes,
consistent with every other format; the compressed bytes as stored (for an
upload, say) are `read(p, "bytes", gzip: false)`, and `gzip: true` covers
names that do not end in `.gz`. Detection by content was rejected because
the name already tells the reader, and a plain file that happens to start
with the gzip magic bytes must not change meaning. Only gzip is supported:
`flate2` is already a dependency for `tar`, and other formats (zstd, xz,
bzip2) would need new ones; they are noted in IDEAS.md.

**Compressed reading streams and accepts several gzip members; appending
adds a member; output is byte-identical everywhere.** Line formats stay
lazy because large logs are the main reason to keep files compressed.
Reading all members (`MultiGzDecoder`) makes `append: true` and files joined
with `cat` work. The gzip header is written with no name, time 0, OS byte
255 ("unknown") and level 6, so the same value gives the same file on every
OS, following "same output everywhere". Corrupt data is reported as
"not valid gzip data" with the decoder's reason. `stdin()`, `parse` and
`to` do not decompress: they have no file name to go by.

## 2026-11-26 (M8)

**`ok self check` reports unknown names and wrong arguments, with no false
positives.** This replaces the M5 decision to check structure only. The
checker models the interpreter's scopes exactly (hoisted functions,
imports, `let`/`var` in order, parameters with defaults that see the
parameters before them, loop and match bindings, `catch` names) and reports
a problem only when the code fails every time it runs. A check that is
sometimes wrong would be ignored, so every place where the answer depends
on run-time values is left alone (17.1). Each finding in the unit tests is
also run through the interpreter to prove it really fails.

**Code that runs later sees whole scopes; code that runs in place sees
only earlier bindings.** Function, closure and task bodies may be called
after every binding of their enclosing scopes exists, so treating names
declared further down as unknown there would be false positives; code that
runs where it stands cannot see a `let` below it, so `print(x)` before `let
x` is reported, with a help line that says so instead of a misleading
did-you-mean. The price is that a closure called before a binding it uses
is not caught.

**Errors inside `try` bodies and `?` chains are not reported.** Both turn
errors into values, and tests and scripts use them to probe on purpose
(`int(s)?`, `try { risky() } catch ...`); reporting them would flag working
code.

**Method calls are checked unless the receiver may hold a function in that
field.** `x.f()` calls a record's function field `f` before the function
`f` (6.4), and records can be passed anywhere, so the checker collects
every key that may hold a function in the file and its imports (record
literal keys with non-literal values, assigned fields, the exports of
namespace imports) and skips calls of those names; a computed key or
`from_entries` disables the check for non-literal receivers. Method names
of `env` are skipped too, since `let e = env` would make them valid. This
keeps the common `s.trim()` and `xs.where(...)` checked while records of
callbacks stay legal.

**Builtin signatures are a table next to the builtins, verified by calling
every builtin.** Rewriting the 99 builtins to declare their parameters
would touch every module for no behaviour change; instead `builtins.rs`
lists each builtin's positional range and named arguments, and a test
calls every builtin with too few, too many, the allowed and an unknown
named argument and checks the builtin's own error messages, so the table
cannot drift from the code.

**An import the checker cannot read disables the name checks of that
file.** A missing library is a sure load error and is reported; a library
that does not parse is reported when that file is checked. Either way the
library could have defined any name, and guessing would produce false
positives.

**Lints are warnings; warnings do not fail the check unless `--strict`.**
A lint flags code that runs but is very likely wrong; failing CI on a
heuristic would push people to stop running the check. `--strict` makes
warnings fail for teams that want that, mirroring `-D warnings` in Rust.
Errors exit with 1, like other load errors (2.3).

**The swapped-`write` lint needs a literal path first and no path-like
second argument.** `write("out.json", data)` is the mistake; the runtime
check only sees it when the value is a short string. Statically a string
or `path(...)` literal that looks like a file name in first place is
enough, unless the second argument also looks like one (`write("a.txt",
"b.txt")` is ambiguous), so a lint never fires on `write(text, out_path)`.
It uses the same file-name test as `write` (`formats::looks_like_file_name`).

**The formatter lays out tokens, guided by the syntax tree, and checks its
own output.** A pretty-printer that rebuilds text from the tree would have
to carry every comment, literal spelling (`0x1F`, `1_000`, raw strings) and
closure form through the tree; the lexer already keeps comments with
positions and every token's text. So the formatter re-emits the source
tokens with normalised whitespace, uses the tree to tell records from
blocks, call arguments from groups, pipeline `|` from match alternatives
and binary from prefix `-`, and before returning parses its output and
compares the tree (positions removed) and the comments with the original.
If they differ it refuses, so a formatter bug can never change a program;
tests run it over every `.ok` file of the repository, also at widths of 60,
30 and 10 to exercise line breaking everywhere. It now requires a file that
parses, where the old one only needed it to lex.

**The author's line breaks are kept; lines are only ever split.** Joining
lines would undo deliberate layouts (one-line `if` bodies, aligned
parameter lists) and make the result depend on the width in both
directions; splitting only long lines keeps diffs small and the existing
examples canonical.

**Lines are at most 100 columns of code; pipelines break first, then the
largest bracket group.** 100 is the width the examples already respect (one
line in `largest-files.ok` was reformatted). A pipeline broken before each
`|` is the style the examples use; for other lines the largest group gives
the biggest gain in one step, and the new lines are checked again. Lines
with an end-of-line comment are never broken, because a parameter's help
text is the comment at the end of its line and moving it would change
`--help`. A group holding one long string is not split, since that only
moves the string.

**Indentation counts bracket lines, not brackets.** Two brackets opened on
one line (`print(match x {`) used to indent the following lines twice;
indenting relative to the line that opened the innermost bracket gives one
level, and the closing line returns to that line's level.

**Where whitespace has meaning, the formatter keeps it.** A space before
`(` or `[` turns a call into a juxtaposed argument, around `.` it decides
between a field and an implicit closure, and `-` without spaces may be part
of `--dry-run` or a task name; there the formatter only collapses several
spaces to one. Everywhere else spacing follows the style of the examples:
spaces around binary operators and after `,` and `:`, none inside records
and brackets, spaces inside one-line blocks.

**End-of-line comments keep their column.** Aligned comment blocks (the
parameter help in the examples) stay aligned when the code before them is
reindented; when the code grows into the comment, two spaces separate them.
Own-line comments take the indentation of the code below them, which puts
a comment above a `| stage` line at the stage's level.

## 2026-11-26 (site)

**The site moves to https://okrun.dev/.** The landing page and install
scripts are served from the custom domain `okrun.dev` (GitHub Pages, HTTPS
enforced); `https://xtr-dev.github.io/ok/` redirects there. The install
one-liners in the README and on the page use the new address.

**A playground on the website runs ok compiled to WebAssembly.** ok builds
for `wasm32-wasip1` without code changes except three: the interpreter runs
on the main thread there (WASI has no threads; `.cargo/config.toml` gives it
an 8 MiB stack, beyond which the browser engine's own stack limit is reached
first), and `run` and `fetch` fail with a message saying this build cannot
start programs or open connections, instead of a misleading "command not
found" or network error. In the browser, `@bjorn3/browser_wasi_shim`
(MIT OR Apache-2.0, loaded pinned from jsDelivr) provides WASI with an
in-memory file system, and the script runs in a Web Worker so a time limit
(10 s) can stop a script that never ends. The examples are copied from
`examples/` at deploy time, so the page never drifts from the repository.
The playground runs ok as built from `main`, not the latest release: the
release does not have the WebAssembly changes yet. Once a release has them,
building it from the latest release tag would keep the page and the
installed binary in step.

**YAML aliases may add at most 1,000,000 values per file.** `yaml-rust2`
copies an anchor's value at every alias, so a 1 KB file of aliases that
repeat each other expands to hundreds of millions of values and exhausts
memory (found while reviewing whether `read` is safe on untrusted files).
A first pass over the parser's events computes what the aliases would add
without building it, and `read`/`parse` refuse above the limit. The limit
counts only alias copies, so large YAML files without aliases are not
affected, and real files (a few defaults blocks merged into jobs or
services) stay far below it. The other parsers were checked at the same
time: JSON, YAML and TOML stop deep nesting with an error (128, 256 and
TOML's own limit), and gzip data that expands beyond available memory ends
in an `out of memory` error rather than a crash.

**The playground runs the latest release.** Since v0.2.0 has the
WebAssembly build, the Pages workflow builds `ok.wasm` and copies the
examples from the latest release's tag instead of `main`, fills the
release name into the page's badge, and runs again when a release is
published. The page then shows the same ok that the install scripts
install, and unreleased changes never reach it early.

## 2026-11-26 (guide)

**A user guide at https://okrun.dev/docs/, generated from Markdown with tested samples.** The site's Docs link pointed at `SPEC.md`, which defines the language but does not teach it. The guide is Markdown in `docs/` (readable on GitHub too), turned into pages styled like the landing page by `crates/okdocs`, a small unpublished crate using `pulldown-cmark` (MIT) and ok's own lexer for highlighting. Code fences say what a block is: an ok snippet (must parse and be in canonical format), a named file, or the output of a command. `cargo test -p okdocs` runs every command against the real binary on all three OSes and compares the output, so the guide cannot drift from the language. In the browser each output block gets a Run button that runs the command with the WebAssembly build, using the section's files, which the reader can edit. mdBook was considered: quicker to set up, but it would look unlike the site and would neither test nor run the samples. The guide is built from the latest release when that release has `docs/`, and from `main` until then, so the pages describe the ok the Run buttons run. `THIRD_PARTY.md` is now generated for the `okrun` package only (`-m crates/okrun/Cargo.toml`), so the guide's build tools and the test helper `ok-fixture` are not listed as parts of the binary.

## 2026-11-26 (WebAssembly fixes, data safety)

**On WASI, paths are compared lexically.** Browser WASI hosts (the playground's `@bjorn3/browser_wasi_shim`) implement no realpath, so `fs::canonicalize` failed with "Not supported" and broke every import and mount, even reporting a missing file that way. `path::canonical` keeps `fs::canonicalize` on native builds and on WASI checks that the path exists and resolves `.` and `..` by name against the working directory. Symlinks are not resolved there, so an import or mount through a symlink is not caught as leaving the project; the host's preopened directories already confine everything the script can reach, and the browser host has no symlinks. Always lexical (instead of only after an "unsupported" error) keeps Node, where CI runs the smoke test, and the browser on the same code path.

**WebAssembly gaps are filled, not reported.** `touch` of a missing file only creates it (a new file already has the current time); for an existing file, a host that cannot set times leaves the time unchanged rather than failing the script. `tempdir()`/`tempfile()` use `TMPDIR` or `.ok-tmp` in the working directory (removed at exit when ok created it), since `std::env::temp_dir` panics on WASI; `std::process::id`, used in temporary names, panics too and is 0 there. `tar` writes its own headers (mode 0o644/0o755, the file's mtime) because the tar crate panics reading metadata on WASI, and `untar` writes directories and files itself because the crate's unpacking canonicalizes and always fails to set permissions there; links are refused. `os.exe` is `""`: it names the suffix of programs `run` starts, not of ok itself.

**`remove` refuses the working directory and its ancestors.** `remove(".")` deleted everything under the working directory before failing, and `remove("..")` wiped a shared directory in a test run. The check compares canonical paths (symlinks resolved), but only when the path is a real directory: removing a symlink deletes the link, which cannot hurt what it points to. The refusal is an `io` error like the existing protections, with a help line showing how to empty the directory instead. Golden cases for it run with `--dry-run` (a new `NAME.flags` file in `tests/cases`), so a regression prints instead of deleting the repository's tests.

**Writes go through a temporary file and a rename.** A failed `write` used to truncate the target first. Serialising into memory would have fixed that but given up streaming, so `write`, `zip`, `tar` and `fetch(to:)` write a hidden `.NAME.ok-tmp-PID-N` beside the target and rename it over the target when complete. This also makes `read(p) | ... | write(p)` work in place. To keep what a direct write did: a symlink target replaces the file it points to, the old permission bits are copied, a read-only target is still an error (checked by opening it for writing first, since a rename would succeed), a target that is not a regular file (`/dev/null`, a pipe) is written directly, and so is an existing file in a directory where no new file may be created. Hard links to the old file keep the old contents; that is the usual cost of atomic replacement. If a host cannot rename, the finished file is copied over the target. `append: true` serialises into memory first, then appends, so a failed append adds nothing; appends are small in practice. `zip` and `tar` now list their sources before creating the archive, so an archive inside a source directory does not include itself.

**`copy` and `move` refuse what would lose data.** The spec says `dst` is the exact destination, so a file copied onto an existing directory is an `io` error with a help line naming the full destination, instead of the OS's "Is a directory"; a directory onto a file is an error too. Copying a directory onto an existing directory merges them (now in the spec). Copying a path onto itself (which truncated the file) or a directory into itself (which never ended), and moving a directory into itself (whose copy fallback then removed the source), are errors. `io_reason` now words "is a directory", "not a directory", "not empty", "already exists" and "not supported" the same on every OS.

## 2026-11-26 (guide findings: trust, check, traces)

**Import confinement is checked by the project loader.** The loader already followed every import to collect the files that trust covers, but skipped imports that resolved outside the root, leaving the check to the interpreter when a task ran. So listing and `ok self check` accepted such a project and `ok trust` fingerprinted it without the outside file, which could then change without a new prompt. The walk now fails with the same `error[trust]` the interpreter gives (one shared constructor), registering the importing file in the source map so the snippet shows even for files no task loaded. Imports that cannot be read, or are not relative paths, are still skipped there: they cannot reach code outside the root, and running or `ok self check` reports them where they are used. Completions swallow load errors as before and offer only `self`, `trust` and `untrust`.

**Trust errors show their kind without a location.** Span-less errors render as plain `error:` (10.1), which made the untrusted-project refusal `error: ...` while 16.4 shows `error[trust]:`. Rather than giving every span-less error a kind (many usage and I/O messages would change for no gain), only trust errors do, so a refusal to run is always recognisable. The root moved from the message to a note (`the project is at ...`), because `-C` or discovery may find a different project than the user meant, and the help keeps `or pass --trust`; the spec now shows both. Without a terminal there is no `[d]iff`, so when an earlier version of the root was trusted the error says the files changed and lists the files that differ from the snapshot.

**"Started by ok" in traces.** `call_user` records the call span in the trace, and ok passes the declaration's name span when it calls a script's `main` or the task named on the command line itself, which printed "called at" the function's own declaration. Those frames now have no call site (`Frame::call_site` is an `Option`) and read ``= in `main`, started by ok``; the frame is only rewritten when its call site is exactly that name span, so a recursive call keeps its own. The task named on the command line gets the same treatment, since it had the same problem. Workers are now always given the `needs` entry they run for (`FP:TASK:FROM:K`), not only when it has arguments, so a failing dependency is traced to that entry as in a sequential run.

**A failed project load in `ok self check` ends with `ok: the project failed to load: 1 error`.** The files to check are only known once the project loads, so a load error stops the check; checking `ok.ok` and `ok/*.ok` anyway would mostly repeat the same error.

**`--env NAME` with a missing file exits with 2.** The table in 2.3 gives 2 to missing or malformed arguments, and `-C` with a missing directory already exits with 2. Only a missing file counts; a file that exists but cannot be read is an I/O error (1).

## 2026-11-26 (guide findings: parser, messages, formats)

**A match guard ends at the arm's `=>`.** `_ if flag =>` read `flag =>` as an arrow closure. The parser now has a `no_arrow` flag, set only for the outermost level of a guard and cleared again inside brackets, call arguments and closure bodies (everywhere `with_nostruct` is entered), so `xs if xs.any(x => x > 1) =>` still has its closure. A guard that is itself a closure was never useful: it is not a bool.

**Did-you-mean needs the distance to be small relative to the name.** The limit was 1 edit for names of up to 3 characters and 2 above, which turned `r.b` into `a` and `grep` into `get`. Now: a case-only difference always counts; otherwise names of 1 or 2 characters get no suggestion, 3 or 4 characters allow 1 edit, 5 or more allow 2. `payed` still finds `paid` (the guide relies on it); `color` still finds `floor` by distance, which is why the interpolation case below replaces the suggestion by context instead of by distance. A rule based on shared prefixes was considered and dropped: transpositions at the start (`pirnt`) are common typos.

**Context beats distance for two common mistakes.** An unknown name as the stage right after a command (`run ls | grep x`) is almost always a missing `run`, so the help says `| run grep x` (the stage's own text when short, else `grep ...`) and no did-you-mean; the interpreter reports it before starting the command, and `ok self check` reports it without also flagging the stage's arguments. An unknown name inside `{...}` of a string gets help about literal braces, unless the interpolation is exactly that name and a did-you-mean exists (`"{nmae}"` is a typo in an intended interpolation). A parse error that ends an interpolation early (`"*.{md,txt}"`) gets the same brace help.

**Help for a non-bool condition repeats the condition.** The spec showed `if len(files) > 0`; the binary printed `len(xs) > 0`. The help now uses the condition's source text when it is at most 30 characters with no whitespace (pasting it back is then safe without parentheses), and the placeholder otherwise; `if`/`while` are included in the hint as in the spec.

**A bad string for a choice argument is an `arg` error.** `pad(align: "middle")` was a `type` error. Unknown hash algorithms and formats were already `arg` errors with a did-you-mean, so `align` follows them; a non-string stays a `type` error. No other builtin takes a fixed set of strings.

**Re-importing a file is a no-op per importing scope.** The interpreter remembers which resolved files were imported without `as` into which file scope (a weak reference, as for caught errors) and skips a repeat. Comparing the values instead would have accepted a local `let` that happens to equal an export.

**Compact JSON has no spaces.** The spec said "on one line" and called JSON Lines "one compact JSON value per line", without saying whether spaces stay. `compact` was taken at its word: `{"a":[1,2]}`, which is what `JSON.stringify`, `jq -c` and most JSON Lines producers write, and smaller. JSON Lines output changes too (same writer); the request body of `fetch(json:)` is now compact as well. Pretty JSON is unchanged. Listed under Changed, since files written by 0.2.0 differ.

**`parts()` starts with the root.** `path("/a/b").parts()` lost the root, so the parts could not rebuild the path. Like Python's `pathlib`, the prefix comes first when there is one: `"/"`, `"C:/"`, `"C:"` (drive-relative) or `"//server/share/"`; joining the parts in order with `/` gives the path back. Relative paths are unchanged.

**Dry runs and traces show file operations that have nothing to do.** `remove` of a missing path and `mkdir` of an existing directory printed nothing, so a dry run's plan depended on what earlier (skipped) steps would have created, and the same script showed different plans on different machines. They now always print the operation; `remove` still returns `false` for a missing path, since that is a read.

**`--[no-]name` for bool flags that default to true.** The Options column showed `--no-compress  compress the archive [default: true]`. Rewording the help ("do not compress ...") would mean generating English from the author's comment. `--[no-]compress` keeps the comment next to the positive name, says both forms are accepted, and is a common CLI convention (Python's `BooleanOptionalAction`, many Rust CLIs). The usage line keeps `[--no-compress]`, the form that changes the default.

**Not fixed: `run yes | take 3` does not end.** Found while correcting SPEC.md 9.5, whose example used it: piped output is text, so `take` forces all of it before reporting that it needs a list, which never happens for an endless command. The spec example now uses `| lines | take 3`, which stops `yes` as described. Failing early for list stages on lazy text would be the fix; it was left out of this round.

## 2026-11-26 (security audit: output and trust)

**One escaping rule for everything ok prints about a program.** `error::terminal_safe` (and `terminal_safe_line` for one-line text) shows C0 and C1 controls, DEL, the bidirectional controls, zero-width characters and U+2028/2029 as the escape an ok string would use (`\r`, `\u{1b}`). It is applied always, not only on a terminal: logs are read on terminals later, and an escape in a CI log is as dangerous as one on screen. It covers every part of a rendered error (message, file name, snippet, label, details, notes, help, trailer), the task listing, `--help`, the trust prompt and `ok trust` output, and the formatter's file names. The snippet's carets are computed on the escaped text so they stay under the span. `print` and child output are not touched: that is the program's own output. The stderr tail in a command error is escaped, since it is part of ok's diagnostic; captured stderr is rarely colored, and a colored one now shows its escape codes, which is the safe failure.

**Trace lines escape inside the quotes and hide URL passwords.** An argument with an unsafe character is quoted (it already was, being non-ASCII or a control) and the character written as an escape, so the line still shows exactly what the program gets. File-operation and fetch operands are quoted the same way. The one deliberate inexactness is a URL password, shown as `***` in traces, dry runs and fetch errors, including command arguments such as `git clone https://x-access-token:TOKEN@github.com/...`, because those lines end up in CI logs. Only the part after the first `:` of the user information is hidden; a token given as the user name alone (`https://TOKEN@host`) is not recognisable as a secret and is shown.

**The lexer refuses control and bidirectional characters in all source text.** Like rustc's lint for bidirectional characters, but as an error and also for C0/C1 controls and DEL, in strings and comments too: a reviewer reads all of them, and a string can always use an escape instead. Zero-width characters are not refused (they are legitimate in emoji sequences and some scripts); the trust view escapes them instead. Raw strings cannot contain such characters any more; a double-quoted string with an escape does the job.

**Env files are part of the fingerprint, per run.** The fingerprint covers the env files the run actually loads: declared files that exist, plus their `.NAME` variants with `--env NAME`. So `ok --env prod deploy` has its own fingerprint and is approved separately (`ok --env prod trust` does it ahead of time); the alternative, fingerprinting every `.env.*` next to a declared file, would drag `.env.example` and similar files into every review. Projects without env files keep their fingerprint, so existing trust stays valid. Values are never shown or stored: the review shows the variable names and a SHA-256 of the whole file (so a changed value shows up in the diff), and the snapshot keeps exactly that summary, in `snapshots/<fp>-env.json` rather than under the snapshot directory, since an env file may live outside the root. A per-key hash would say which value changed but makes a low-entropy value (`DEBUG=1`) easy to guess; a hash over the whole file is no weaker than the fingerprint the store already holds. A parse error of an env file is not shown in the review, since its message may quote a value.

**Env files cannot set `OK_`, `LD_` or `DYLD_` variables.** `OK_TRUST=1` in a `.env` would switch off trust for every nested `ok` a task starts, `OK_CONFIG_DIR` would point it at another store, and the loader variables inject code into every program. Compared without case, as Windows compares names. Other dangerous variables (`NODE_OPTIONS`, `PATH`) are legitimate in env files, and trust now covers them. The check is in the loader, so it also applies with `--trust`/`OK_TRUST`.

**Content trust is bound to the root.** A content entry used to match any root with the same fingerprint, so a trusted `ok.ok` copied next to a hostile `.env` ran without a prompt. Entries are now matched by root and fingerprint; switching branches in the same checkout still finds earlier approvals.

**Trust store robustness.** A store that exists but cannot be read is an error with help, never an empty store that the next save would write over. Directories are created 0700 and files 0600 on Unix (`DirBuilder`/`OpenOptions` modes; existing directories are not changed, since `OK_CONFIG_DIR` may point anywhere). Saves take a lock file created with `create_new`, re-read the store and apply the change to what is on disk; a lock older than 30 seconds counts as left by a crashed process, and waiting gives up after 10 seconds with an error naming the file. Snapshot files are written to a unique temporary name and renamed, so two processes snapshotting the same fingerprint do not collide.

**`ok self init` refuses non-https checksum downloads.** The downloaded checksums are what every later wrapper run trusts, so a plain-HTTP mirror could pin a hostile binary. Rather than warn, init refuses and points at `--checksums FILE`, which works for any mirror; the wrappers themselves still download from `OK_DOWNLOAD_URL` as given, since they verify the pinned checksum. Digests must be exactly 64 hex digits and are written in lower case.

**The wrapper cache is keyed by version and the first 16 hex digits of the checksum.** Re-hashing the binary before every run would cost a hash of several megabytes per invocation; keying by the checksum prefix gives the same guarantee for different pins of one version (mirrors, edited wrappers) at no cost. 64 bits of prefix are plenty to tell pins apart; they are not a security boundary against someone who can write to the user's cache, who could replace any binary the user runs anyway. The shell wrapper uses `printf '%.16s'`, which POSIX sh has built in.

**Install scripts run from a function.** `install.sh` defines `main` and calls it on its last line; `install.ps1` does the same with `Install-Ok`, since `irm | iex` can also run a partial script.

**Not done here.** The fingerprint is computed from the files on disk after the project was parsed, and env files are read again after trust, so a file replaced in that window runs unreviewed; closing it means hashing the exact bytes that are parsed and loaded, which is left for a later round. `./ok` cannot be covered by trust at all; the docs now say so.

## 2026-11-26 (security audit: archives, data, network)

**Extraction writes every member itself and never follows a link.** `untar` used the tar crate's `unpack_in`, whose link check is textual, so `d -> .` followed by `e -> d/d/../..` produced a link out of the destination, and `unzip` used `File::create`, which follows a link already in the destination. Both now share one extractor: directories are created a component at a time and a symlink on the way is an error; a file or link at a member's own path is removed before the member is created with `create_new`. Refusing all links, as `unzip` and the WebAssembly build do, would have been simpler, but tarballs of libraries and tool distributions rely on them (`libfoo.so -> libfoo.so.1`, `bin/npm -> ../lib/...`). So `untar` keeps them, but creates them after every other member, rewrites each target to its lexically normalised form (leading `..` only) and requires it to stay inside the destination and to pass through no link that was there before. Since every link it creates points inside through real directories, and nothing is written through a link, chains cannot lead out. A member below a link of the same archive (`s -> sub`, `s/x`) is then an error, which legitimate archives do not do. Hard links become copies of a file extracted earlier: portable (WASI and FAT have no hard links) and never a second name for a file outside. Devices and pipes are skipped. Modification times are restored for tar files, as the tar crate did.

**Member names must be portable on every OS.** `PathBuf::push("C:evil")` replaces the whole path on Windows, `\` is a separator there, Windows strips a trailing dot or space and opens a device for `NUL`, `con.txt` and the like. Refusing these only on Windows would make an archive extract differently by OS; refusing them everywhere keeps one meaning and an identical error. Control characters are refused too (invalid on Windows, and they garble listings). Other characters Windows rejects (`<>"|?*`) are left to the OS error there, since they cannot redirect a write.

**Extracted files get the umask's permissions plus the execute bit.** Restoring archive modes let an archive create setuid, setgid, sticky or world-writable files, and `unzip` applied modes without the umask. Files are now created with mode 0o777 when the member is executable and 0o666 otherwise, and the OS applies the umask, as for any file a program writes (git uses the same rule). Reading the umask needs `libc` or `unsafe`; creating with a mode does not. Directory modes from the archive are not restored either: a read-only directory would stop the extraction of its own contents.

**Extraction limits: 4 GiB of file content and 1,000,000 members.** Large enough for toolchains, source trees (the Linux kernel has about 90,000 files) and model files of a few GiB, small enough that a crafted archive cannot fill a typical disk or its inodes. `max_size:` and `max_entries:` change them and `null` removes them; the names follow the existing snake_case named arguments. The size counts bytes actually written, not sizes declared in headers, which an archive can lie about.

**Read limits: 1 GiB per document, 64 MiB per line or record.** `read` and `stdin` buffered whole documents and whole lines without bound, so a 2 MB `.json.gz` could ask for gigabytes, and a file without newlines broke the bounded memory of lazy formats (13.1.1). Whole documents (JSON, TOML, YAML, .env, bytes) are limited by `max_size:` (counted after decompression; parsing a 1 GiB JSON already needs several GiB), and lines and CSV records by `max_line:` (generous for minified JSON Lines or base64 blobs). Two names, because the two limits differ by a factor of sixteen and mean different things. CSV records are bounded by a reader under the csv crate that counts bytes since the record start, so an unterminated quote cannot grow its buffer either. `parse` has no limits: its input is already in memory. Over-limit is an `io` error, as for any read that stops.

**YAML aliases are also limited by bytes of text: 64 MiB.** The 1,000,000-value limit counted values, so a 1 MB scalar aliased 20,000 times passed and expanded to 20 GB. The pre-pass now adds the bytes of each scalar to its anchor's size and refuses more than 64 MiB of text added by aliases. Ordinary files alias a few defaults blocks of a few kilobytes.

**TOML date-times outside 1677-09-21..2262-04-11 are an error.** A `time` is nanoseconds in an `i64`, and the conversion overflowed (a panic in debug builds, a silently wrong instant in release builds). Falling back to a string would keep such files readable, but would give a field a different type depending on its value; an error that says to quote the value is clearer. `9999-12-31` used as "never" is the case that hits it.

**Duplicate CSV header names are an error; large JSON and YAML integers stay floats.** A repeated header made later columns replace earlier ones silently; the error names the column and suggests `header: false`. Integers beyond `i64` already became floats; an error would be louder, but serde_json reports integers beyond `u64` as floats, indistinguishable from `1e20`, without its `arbitrary_precision` feature, which slows every JSON parse, and failing a whole API response over one field leaves the script no way out. So floats stay, as in JavaScript, and the spec says so.

**fetch follows redirects itself.** ureq dropped only `authorization` and `cookie` on a redirect to another host and followed https to http. fetch now sets `max_redirects(0)` and follows up to 10 redirects: only to http(s) URLs, never from https to http (a `net` error with help), and on a change of origin (scheme, host, port) it drops every header from `headers:`, since ok cannot know which carry credentials (`x-api-key`, `private-token`); the `content-type` of a body sent again stays. 303, and 301/302 after POST, become GET without a body, as browsers do. The timeout is a deadline for the whole call, since each hop is a new request.

**fetch response limit: 1 GiB in memory, none for downloads.** A body read into memory is limited by `max_size:` (counted after decompression, so a gzip bomb stops); a `to:` download streams to disk and has no default limit, like `curl -o`, but honours `max_size:` when given. Downloads send `accept-encoding: identity`, so a `.tar.gz` is saved as stored rather than decompressed by a server that adds `content-encoding: gzip`; ureq still decodes when a server sends an encoding anyway.

**Repeated response headers are joined, and `set-cookie` is a list.** Each header used to keep only its last value. Values are joined with `, ` as RFC 9110 allows for repeated fields; `set-cookie` cannot be joined (its dates contain commas), so it is always a list of strings, even with one value, so that its type does not depend on the server.

**The regex cache is emptied at 256 entries.** Patterns built from data grew it without bound. Clearing is simpler than an LRU and costs only recompiling the few patterns a script uses repeatedly.

## 2026-11-26 (security audit: processes and files)

**A command with a timeout runs in its own process group (Unix) or job object (Windows); others do not.** Killing only the direct child left `sh -c "sleep 60 & ..."` running and, in captured mode, kept ok reading the pipes its children held, so a 1 s timeout returned after a minute. Killing the whole group needs the command to lead one. Putting every command in its own group was rejected: a process outside the terminal's foreground group is stopped by SIGTTIN when it reads the terminal, so `run npm login` or an editor would hang, and it would no longer get Ctrl-C from the terminal. So only commands with a timeout get a group, like coreutils `timeout` without `--foreground`; the spec says such a command cannot read the terminal on Unix. Killing is by SIGKILL to the group, as `child.kill()` did before. Windows uses a job object with "kill on close" (crate `win32job`, MIT OR Apache-2.0, which wraps the unsafe calls); a command that finishes in time has the limit cleared before its handle closes, so background processes it started survive as on Unix. If Windows refuses the job, only the command itself is stopped. A process that leaves the group (`setsid`) escapes; ok then stops reading its output 0.5 s after the deadline instead of waiting for it.

**The deadline is enforced by a watchdog thread.** Captured output is read on threads that deliver through channels with a deadline, and a piped command with a timeout is read on a thread, so a blocked `read` can no longer outlive the deadline. A piped command's timeout error now carries its own duration (it said `0s`).

**ok handles interrupts once it has something to clean up.** A command in its own group does not get the terminal's Ctrl-C, and `tempdir()` entries stayed behind on Ctrl-C. The `ctrlc` crate (MIT/Apache-2.0, with its `termination` feature for SIGTERM and SIGHUP) is installed the first time a script starts a command with a timeout or makes a temporary entry; the handler sends SIGTERM to the registered groups (SIGTERM rather than SIGINT because the handler cannot tell which signal arrived, and SIGTERM means "stop" to every program), removes the temporary entries and exits with 130, as the spec already gave for Ctrl-C. Installing it lazily keeps every other script's reaction to Ctrl-C exactly as before, including dying by the signal rather than exiting with 130. `finally` blocks still do not run on Ctrl-C.

**Pipelines of commands fail when any command fails, the leftmost failure wins.** `run a | run b` threw away `a`'s status. bash's `pipefail` reports the rightmost failure; ok raises the leftmost, because a later command usually fails as a consequence (`curl | tar` fails in tar when curl did) and the cause is the more useful error. A command ended by its reader going away is not a failure: on Unix one killed by SIGPIPE; Windows has no such signal, so there a command still running when the command it feeds has ended is terminated and ignored, which matches the spec's existing rule for `run yes | lines | take 3`. `!` applies per command, so `run! a | run b` ignores only `a`.

**Relative PATH entries resolve against ok's working directory; empty and `.` entries are skipped.** A relative entry was checked against ok's directory but executed relative to the command's `cwd`, so the file checked was not the file run. Resolving consistently keeps entries like `node_modules/.bin` working; the program is started by its absolute path. Empty entries and `.` mean "the current directory", which the spec already said is never searched, and which is the classic place a cloned repository plants a `git`; skipping them follows Go's `exec.LookPath` since 1.19 (which refuses such results). On Unix only `PATH` itself is the search path, since variable names are case-sensitive there.

**Environment names are checked where they are set.** A name that is empty or contains `=` or NUL cannot be stored as `NAME=value`; `"FOO=BAR"` silently set `FOO`. `with {env}`, `env.set` and `env.remove` refuse them with a `value` error; env files already allowed only letters, digits, `_`, `.` and `-`. Values and arguments with NUL are refused before spawning, so the Windows batch-file message no longer appears on Linux.

**Replacement files are private until complete.** The temporary file of `write`, `zip`, `tar` and `fetch(to:)` is created with mode 0600 under a name with 64 random bits (from the standard library's randomly keyed hasher: no new dependency) and another name is tried if one exists. Its final mode is the target's bits without setuid, setgid and sticky, or for a new file 0666 minus the umask. Reading the umask means setting it and setting it back (`nix::sys::stat::umask`, safe), once per process; the threads running meanwhile create no files. Creating the file in a private directory instead would have avoided the umask, but costs a directory per write and changes where a crash leaves debris.

**`tempdir()` and `tempfile()` are private and unpredictable.** 0700 and 0600 on Unix, random names, created only when the name is free (16 tries), registered for removal on interrupt.

**`copy` copies symlinks as links and never writes through links in the destination.** Like `cp -R`: links inside the source tree are recreated with the same target text, so a link to `../outside` cannot pull outside files into the copy. A symlink given as `src` itself is followed, like `cp` without `-R` and like the rest of ok, which treats a path the script names as the file it leads to; `move` keeps the link instead, since a rename moves the link. Below `dst`, a link where a file or link goes is replaced (as archive extraction does), a link where a directory goes is an error, since merging into it would write wherever it points. The top-level `dst` itself is followed, like `write`. On Windows, where creating a link may need a privilege, copying a link that cannot be created is an error: copying the target's content instead is the behaviour this fixes.

**File names that are not UTF-8 are errors, not lossy strings.** A lossy name is a different, possibly existing, file (`a\xff` became `a\u{FFFD}`, and `remove` deleted that). Skipping such names with a warning was considered, but a script that lists files to process or clean up would then silently miss one. `list_dir` errors; `glob` errors only when the pattern selects such a name (a stray file elsewhere in the tree does not break `glob("src/**/*.rs")`); `zip`/`tar` of a directory, `abs`, `relative_to`, `which`, `tempdir()` and `tempfile()` error when their result would contain one. The `cwd`, `home`, `script_dir` and `invocation_dir` values are still converted lossily: they come from the user's own environment, not from data, and refusing them would stop every script started in such a directory.

**`remove` protects the home directory's ancestors.** Like the working directory, a directory that contains the home directory (`/home`, `/Users`) is refused, but only when it is a real directory: removing a symlink to one removes only the link.

**`write` through a dangling symlink writes to the link's target.** It replaced the link with a regular file, while a link to an existing file was written through. Refusing was the other option, but writing through is what a shell's `>` does and what ok already did for existing targets, so a link behaves the same whether its target exists. The chain is followed up to 40 links; the target's directory must exist.

**Trusted files are read once.** This closes the gap logged as "Not done here" in the trust audit above. A `FileStore` per loaded project caches each file's bytes (or the error of reading it) on first read; parsing, the import walk, the fingerprint, the prompt and diff, the snapshot, imports at run time and env files all read through it. An import at run time of a file the store has not seen (it appeared, or a link moved, after the check) is a `trust` error. Workers of parallel runs load the project themselves and already compare their fingerprint with the parent's.

**A worker's output is forwarded in pieces of 64 KiB at most.** Large enough that ordinary long lines (compiler errors, JSON on one line) stay whole, small enough to bound memory per worker.

**Not done here.** On Windows only `cargo clippy` was run locally (with stub C headers for ring); the job-object code, link copying and the pipeline rule there are exercised only by CI. A Windows command that is still running when the command it feeds ends is treated as stopped early, so a failure it reports later is not raised.

## 2026-11-26 (security audit: evaluator)

**Ints and floats compare by exact value.** `compare` and `equal` converted the int with `as f64`, which rounds above 2^53: `9007199254740993` equalled `9007199254740992.0` while that float also equalled `9007199254740992`, so `==` was not transitive and `sort` saw an inconsistent order. They now compare mathematically (the float's integral part converted exactly, the fraction deciding ties), which also makes `i64::MAX == 2^63` false. `uniq` keys ints and integral floats the same way, so `uniq([1, 1.0])` is `[1]`, as `==` says (it kept both).

**`sort` sorts by a total order and reports incomparable keys afterwards.** The comparator returned Equal for keys it could not compare and remembered the error; that is not a consistent order, and Rust's sort panics (an abort in release) when it notices. Keys that `compare` cannot order now fall back to an order by kind and then content, which agrees with `compare` wherever that answers, and the type error is raised after sorting, as before. Making incomparable keys an error before sorting would need a pass over all pairs.

**Expression trees are at most 1000 levels tall; evaluation nests at most 50000 levels.** The parser's depth limit (150) counts nesting only, but chains (`a + b + ...`, `x | f | g`, `.a.b.c`, `else if`) build trees as tall as they are long, and evaluating, checking, formatting or dropping them recursed once per link: 150000 `+ 1` overflowed even the 256 MiB stack. Each `Expr` now stores its height, computed at construction from its children (O(1) per node), and the chain loops reject a tree over 1000 levels as it grows, so a hostile chain is never built in full. `else if` branches are collected in a loop. 1000 levels evaluate in the WebAssembly build, whose real limit is the engine's own stack (Node's overflows at about 3500 levels of `+`); real code never chains that far, and the error says to split the expression. A recursive call inside a tall expression multiplies the two limits (2000 calls of 1000 levels), so the evaluator also counts its nesting across calls: 50000 levels at about 1.3 KiB each fit the 256 MiB interpreter thread with room to spare. Test (debug) builds use about five times as much stack per level, so they stop at 10000; the message does not name the number, so output stays the same. The WebAssembly build still overflows the engine's stack on deep recursion before either limit, as SPEC.md 19 already says.

**Lists and records nest at most 1000 levels, checked in O(1).** `x = [x]` in a loop built values that overflowed the stack when displayed, compared, serialised or freed. Checking depth by walking a value would make every list literal cost as much as its contents, so lists (`value::List`, which dereferences to the `Vec`) and records cache their depth; the few places that change elements in place keep it an upper bound. Every evaluated value and every assignment is checked, so builtins can add at most a level or two before their result is seen. 1000 is far beyond real data and well inside the WebAssembly stack. The JSON, YAML and TOML writers refuse data deeper than their readers accept (127, 255 and 81 levels), so ok never writes a file it cannot read back; this also bounds the quadratic indentation of pretty-printed JSON.

**A value may weigh at most 1 GiB written out, counting shared parts each time.** Found while testing the depth limit: `x = [x, x]` doubles a value at no cost because lists share elements, and 40 rounds later displaying or serialising it asked for terabytes and aborted. Lists and records cache a weight next to their depth (string and key bytes plus one per element, saturating) and every evaluated value and assignment is checked against it, like the depth. Real data that heavy could not be in memory unshared (`read` stops at 1 GiB), so only runaway sharing is refused. Making `display` fallible was the alternative, but it has hundreds of callers and `==`, `uniq` and `sort` have the same exponential cost.

**Strings and lists built by `+`, `repeat` and `pad` are limited to 1 GiB.** An allocation that fails aborts the process, so `pad("x", 3000000000)` or `s = s + s` in a loop ended without an error. Each operation checks its result size first. Materialising a lazy list or string (`len(range(10_000_000_000))`) obeys the same limit. Other growth (appending one element at a time) is ordinary memory use and is left alone.

**`%` formatting moves the decimal point in the digits.** Multiplying by 100 overflowed to infinity for floats above about 1.8e306 (`inf%`, and `i,nf%` with `,`). Formatting with two more decimals and moving the point is exact.

**The formatter keeps a `#!` comment off the first line.** Found by fuzzing: a file starting with a blank line and a `#!` comment made the formatter drop the blank line, which turned the comment into a shebang, and the self-check refused. Such a comment keeps one blank line above it; rewriting the comment (`# !`) was rejected because the formatter never changes comment text.

**The formatter keeps the spacing after a name `run`.** Also found by fuzzing: `run` is a name unless a space follows it, so `run--x` or `x % run# c` became commands when the formatter added its usual spaces. The spacing right after such a name, around a `-` glued to it, and before an end-of-line comment after it stays as written; the self-check would otherwise refuse these files.

**The formatter breaks long lines in one pass.** It broke each long line once per round and recomputed every line and indentation between rounds, which is quadratic in the number of breaks (a one-line `else if` chain) and slow for long files. A line's indentation depends only on the lines before it, so lines are now visited in order and the pieces of a broken line are checked at once.

**A sandbox for running unreviewed programs.** The new `eval` fuzz target and a deterministic test in `tests/no_panic.rs` run generated programs, which must not touch the machine. `Interp::sandbox` (public, but never set by the `ok` binary) denies `run`, imports and every builtin that touches files, the network, the terminal, the clock or sleeps, captures `print` output, lowers the size limit above to 64 MiB (libFuzzer flags allocations over 512 MiB), and counts a step per evaluated expression and per `range` element; at the end of the budget the program stops with an exit that `try` cannot catch. A deny list was chosen over reusing `--dry-run`, which still reads files and runs nothing but prints. Closures and their scopes form reference cycles that the `ok` process never frees (it exits); the sandbox registers its scopes and empties them afterwards, so the fuzzer's leak detection stays useful.

## 2026-11-27 (project layout: `.ok/`)

The project owners decided that a project can keep everything in a hidden `.ok/` directory, that a project with only root tasks can be a single file named `.ok`, and that `ok self init` writes the wrappers only with `--wrappers`. The decisions below fill in what that left open.

**`ok self init` writes `.ok/ok.ok`.** It is the form that grows without moving: namespaces and helpers go next to it, and the project adds one entry to the repository's root. A single `.ok` file would be one entry too, but the first namespace would mean a move and a new trust approval.

**Two root files are an error, not a precedence.** With `ok.ok` and `.ok/ok.ok` (or `ok.ok` and a `.ok` file) side by side, any precedence rule would let someone edit the file that does not run, or hide a second set of tasks in a directory listing that does not show dot files. The error names both and says to merge them. The check happens when the project loads, so listing, checking, completing, trusting and running all refuse; discovery still stops at that directory, so a parent project is never picked up instead.

**A `.ok/` directory without `.ok/ok.ok` is not a project root.** Other tools could create a `.ok` directory, and a stray one should not capture discovery from a parent project. Namespaces in `.ok/` need a root file, which may be `ok.ok`.

**`ok/` is deprecated for one release.** Projects with namespaces in `ok/` keep working, with a warning on stderr once per run (not from task workers, whose parent already warned, nor from `ok self complete`, whose stderr would land in the prompt). The files are fingerprinted as before. Whether `ok/` is the namespace directory is decided by whether it holds `*.ok` files directly, so a project's unrelated `ok/` directory (a Go package, say) is left alone. When both `ok/` and `.ok/` hold `*.ok` files (other than `.ok/ok.ok`), loading is an error instead of a merge, for the same reason as two root files.

**Imports and mounts stay relative to the importing file.** From `.ok/ok.ok`, a mount is `import "../web/ok.ok" as web` and a helper next to it is `import "_lib.ok"`. Making the root file's imports relative to the project root would read better for mounts but give `.ok/ok.ok` a rule no other file has, and its helpers in the same directory would need `.ok/` in their path. `env file`, `sources` and `outputs` stay relative to the project root, where tasks run.

**An import of a file named `.ok` mounts, like `ok.ok`, and the mounted file must be the sub-project's only root file.** Mounting `web/ok.ok` while `web` also has `.ok/ok.ok` would run tasks that `ok -C web` refuses to load. The sub-project's directory is that of the root file, or the one above `.ok/` for `.ok/ok.ok`.

**`--checksums` without `--wrappers` is a usage error**, rather than being ignored, since the user evidently expected wrappers.

**`ok self promote` moves files byte for byte and reports the imports it breaks, instead of rewriting them.** Rewriting source would put unreviewed edits into files the user is about to re-trust; a list with the path to write is enough to fix them by hand. It moves everything in `ok/` (not only `*.ok` files), since the deprecation tells users to move the directory. A root `ok.ok` is left where it is (it is still supported), so a project with `ok.ok` and no `ok/` gets an error that names its root file, while one already at `.ok/ok.ok` reports that there is nothing to promote and exits 0. Trust is not carried over: the moved files have new paths and so a new fingerprint, and only the user records trust; a command that moves files should not also approve them.

**`ok self init --wrappers` in a directory that has a root file writes only the wrappers.** Wrappers are opt-in now, so a project needs a way to get them after it was started; plain `ok self init` there is still an error, and its help line names `--wrappers`. (Changed in review, before 0.4.0: at first it refused, and the wrappers had to be made in an empty directory and copied.)

## 2026-11-27 (`zip` and symbolic links)

**`zip` stores what a symbolic link points to, for directories as well as files.** A link to a file was already stored as the file's content, but a link to a directory was listed as a file and failed with "Is a directory". Storing links as links in a zip archive would produce archives that ok's own `unzip` refuses, so `zip` follows them, as Info-ZIP's `zip -r` does by default. `tar` keeps storing the link itself, which `untar` can restore. A link to a directory that contains the link would make the listing endless, so it is an `io` error naming the link. Following links means an archive can include files from outside the source directory; that was already true for links to files, and the script that calls `zip` chose the source.

## 2026-11-28 (`\` followed by blanks)

**A `\` with spaces or tabs after it stays an argument, and `ok self check` warns about it.** In `run cargo build \ ` with `--release` on the next line, the command runs without `--release` and with `\` as an argument, and the cause is invisible in an editor. Making such a `\` a continuation, or an error, was tried and dropped. The formatter must be able to write every program that parses, it copies command text byte for byte, and it breaks lines after commands (before a `|`, and before the `}` of a block). For a command whose last word ends in `\`, as in `if x { run dir C:\ }`, a blank after the `\` is the only way to write that line break without changing the command. So the lexer rule stays as it was, and the mistake is reported as a lint, which a quoted `"\\"` silences.

## 2026-11-28 (directory trust and git)

Requested by Bas: `ok self init` now points at `ok trust --dir`, so directory trust should not also accept what a later `git pull` brings in.

**Directory trust asks again when the project files changed and git moved `HEAD` by something other than a local commit.** The first idea was to ask after commits by other authors. The author of a commit is text that the person who creates the commit chooses, so a hostile contributor would write the user's name. Git's log of `HEAD` movements (`logs/HEAD`) is written only on the user's machine, and it says how each change arrived: `commit` for work done there, and `pull`, `merge`, `checkout`, `rebase`, `reset` for the rest. ok reads that file itself and does not run `git`, so the check works without git on `PATH` and adds no dependency.

**What keeps it from asking too often.** A movement that leaves `HEAD` at the same commit (`git checkout -b`) is harmless. A pull that leaves the project files alone moves the recorded position forward without a question. Up to 32 fingerprints that ran in the directory are remembered, so switching back to a branch, or merging one's own branch, is silent. What remains is a first switch to a branch whose project files differ and a rebase onto pulled changes that touch them, where a question is right.

**It errs toward asking.** When git has expired the lines ok recorded, nothing is known about the time in between, and ok asks. A `HEAD` movement together with an edit of the user's own also asks, with a diff that shows both. A file that another program writes into the working tree without moving `HEAD` is not noticed; that was already true of directory trust, and content trust is the mode for someone who needs every change reviewed.

**Env files are not part of the check.** They differ per `--env NAME`, are usually not in git, and directory trust never reviewed them.

## 2026-12-11 (container image)

Requested by Bas: a container image with a minimal ok in it.

**The image is `FROM scratch` with the release's own binary, published to ghcr.io when a release is published.** The Linux binaries are static, so nothing else is needed, and building the image from the downloaded release assets (checked against `SHA256SUMS`) means it holds the same file the install scripts install, with no second build to trust. GitHub's registry needs no account or secret beyond the workflow's own token. The image is a separate workflow (`docker.yml`) started by the `published` event, because `release.yml` only makes a draft and a draft must not publish anything.

**No CA certificates, shell or user in the image.** The main use is `COPY --from=ghcr.io/xtr-dev/ok:X.Y.Z /ok ...` into an image that has its own certificates and tools. Bundling a certificate file would add data that goes stale between releases and that someone has to keep current. The cost is that `fetch` over HTTPS fails when the image is run directly, unless a certificate file is mounted and named in `SSL_CERT_FILE`; the README says so.

**Tags are `X.Y.Z`, `X.Y` and `latest`.** `latest` moves only for the release GitHub marks as latest, and a pre-release gets only its own tag, so rebuilding an old tag by hand cannot move `latest` backwards.

## 2026-12-18 (pass-through rest parameters)

Approved by the project owners as a syntax change: a task that wraps another command (`ok dc up -d` for `docker compose up -d`) should not need `--` on the command line.

**A `--` in the signature, directly before the rest parameter: `-- ...args: string`.** It is the `--` the user would otherwise type, moved to where the task is declared, so it reads as what it does. A `raw` type was considered and dropped, because the property is not one of the values (they are plain strings) but of how the command line is split, and a type would suggest that `list[raw]` or a `raw` flag mean something. An annotation would be the first one in the language, and a keyword would take a name away from scripts for one use. The `--` needs no new token: a flag is `--` with its name attached, and a `--` followed by anything but a name was a syntax error. One accepted form changes: `-- name: bool`, with a space, declared the flag `--name` and the formatter kept the space. It is now an error with a help line, because next to `-- ...args` it reads as something it is not.

**The rest begins at the first argument that is not the signature's own, which includes an unknown flag.** The stricter rule, where only a positional word starts the rest, would reject `ok dc -f prod.yml up`, and options before the subcommand are common in the tools people wrap (`docker compose -f`, `git -C`, `kubectl -n`). The cost is that a mistyped flag of the task (`--verbos`) is forwarded without an error and the other command reports it instead. ok's own options after the task name are forwarded too, without the "put them before the name" hint. A flag of the signature that is used wrongly (`--out` without a value) is still an argument error.

**An unknown flag does not fill a positional parameter.** With `exec(service: string, -- ...cmd: string)`, `ok exec -x` reports the missing `service`. Taking `-x` as the service would hide the mistake and run a command against a service named `-x`.

**A group of short letters is the signature's own only when every letter is a declared flag or `h`.** `-vd` with a declared `-v` is forwarded whole, without setting `verbose`: taking a word half apart would give the other command a flag the user did not type. Without pass-through, `-xh` prints help for any letter `x`; here `-lh` is forwarded when `-l` is not declared, because `ls -lh` style groups are common in forwarded commands.

**The `--` and the `...` must be on one line, and the element type is `string` or left out.** The arguments are forwarded as typed, so converting them to `int` or `path` (which would also resolve them against the invocation directory) contradicts the purpose. The marker is allowed in any `fn` or `task` signature and has an effect only where a command line is read: `main` and tasks. Calls from code and `needs` follow the rules of every rest parameter.

**Help shows `[--] args...` last in the usage line.** Nothing after the first forwarded argument is read as a flag of the signature, so the usage line puts the flags before it, unlike a plain rest parameter, which stays where positional arguments are listed.
