# ✅ ok

`ok` is a scripting language and task runner in one static binary, for the
small programs around a project: the bash script that prepares a release,
the Python or JavaScript script that converts an export, the Makefile that
builds and tests. A script gives the same output on Linux, macOS and
Windows, on x86-64 and arm64.

You can [try it in the browser](https://okrun.dev/#try) without installing
anything, and the [guide](https://okrun.dev/docs/) teaches the language from
the first script on.

## Install

Linux and macOS:

```sh
curl -fsSL https://okrun.dev/install.sh | sh
```

Windows (PowerShell):

```powershell
irm https://okrun.dev/install.ps1 | iex
```

Then check that it runs:

```
$ ok --version
ok 0.5.0
```

The scripts download the binary for your machine from the latest release
and check it against the release's `SHA256SUMS`. On Linux and macOS it goes
to `~/.local/bin`; if that folder is not on your PATH, the script prints the
line to add. On Windows it goes to `%LOCALAPPDATA%\ok\bin`, which the script
adds to your PATH. Run the script again to update. `OK_VERSION=0.5.0` pins a
version and `OK_INSTALL_DIR` changes the folder.

Because the name is short, a shell alias or another tool could also be
called `ok`. `which ok` shows which one runs.

[Other ways to get ok](#other-ways-to-get-ok) covers a download by hand, the
container image and projects that bring their own ok.

## A script

This script reads a CSV file, keeps the active users, sorts them by name and
writes them as JSON. Save it as `active.ok`:

```
# Write the active users, sorted by name, to a JSON file.
fn main(input: path, --out: path = "active.json") {
  let users = read(input)
    | where .active == "true"
    | sort .name

  write(users, out)
  print("wrote {len(users)} users to {out}")
}
```

`read` picks the format from the file name. `|` passes the rows on to the
next step, and `.active` is the `active` column of each row. CSV columns are
text, which is why the script compares with `"true"`.

Save this as `users.csv`:

```
name,email,active
Visser,anna@example.com,true
De Vries,bram@example.com,false
Martin,chloe@example.com,true
```

Run the script:

```
$ ok active.ok users.csv
wrote 2 users to active.json
```

`active.json` now holds the two active users, Martin first:

```json
[
  {
    "name": "Martin",
    "email": "chloe@example.com",
    "active": "true"
  },
  {
    "name": "Visser",
    "email": "anna@example.com",
    "active": "true"
  }
]
```

The command line comes from the parameters of `main`, and so does the help:

```
$ ok active.ok --help
Write the active users, sorted by name, to a JSON file.

Usage: ok active.ok <input> [--out <path>]

Arguments:
  <input>

Options:
  --out <path>  [default: active.json]
  -h, --help    print this help
```

## Tasks in a project

In a project, `ok` is the task runner. Tasks are declared in the file
`.ok/ok.ok`. Make a folder `site` with a file in it, and save this as
`.ok/ok.ok` next to it:

```
# Remove the build output
task clean {
  remove("dist")
}

# Copy the site into dist/
task build needs [clean] {
  copy("site", "dist")
  print("built dist")
}

# Build, then pack dist/ into a zip file
task pack(--name: string = "site") needs [build] {
  zip("dist", "{name}.zip")
  print("wrote {name}.zip")
}
```

`ok` with no arguments lists the tasks, with the comment above each one as
its description:

```
$ ok
myapp (/home/you/myapp)

  clean        Remove the build output
  build        Copy the site into dist/
  pack         Build, then pack dist/ into a zip file
```

`ok pack --name demo` runs `clean`, then `build`, then `pack`. The first
time, ok asks a question before it runs anything (see [Trust](#trust));
answer `t`:

```
$ ok pack --name demo
This project is not trusted yet.

  root:   /home/you/myapp
  files:  .ok/ok.ok
  sha256: 1004ab61ff13...

Tasks are code that runs with your permissions. Trust is not a sandbox.
[v]iew files, [t]rust and run, [n]o: t
built dist
wrote demo.zip
```

These tasks use built-in functions only, so they run the same on every
system. A task starts a program with `run`, as in `run cargo build
--release`. ok passes each word to the program as one argument and never
goes through a shell, so a value with a space or a quote in it needs no
escaping.

`ok self init` writes a starter `.ok/ok.ok`. A small project can keep its
tasks in a single file named `ok.ok` or `.ok` in the project root instead.

## Trust

A task is code, and in a repository you just cloned it is code that someone
else wrote. So ok asks before it runs the tasks of a project it has not
seen, and asks again when the project's `.ok` files change. The question
offers to show the files, or the changes since last time.

- **A project of your own:** run `ok trust --dir` once. ok then does not ask
  about the changes you make there. In a git repository it still asks when a
  pull or merge brings in changes to the project files.
- **CI:** nobody can answer, so set `OK_TRUST=1` or pass `--trust`, as in
  `ok --trust build`.
- **Scripts** that you run by path, such as `ok active.ok`, need no trust.

Trust is not a sandbox: a script or a trusted task can do anything that you
can. The [trust page](https://okrun.dev/docs/trust/) of the guide has the
details.

## Where to go next

- The [guide](https://okrun.dev/docs/) explains the language with examples
  that run in the browser. [Coming from bash and
  make](https://okrun.dev/docs/from-bash/) maps what you know to ok.
- [`examples/`](examples/) has real bash scripts, Makefiles and Python
  scripts rewritten in `ok`, each next to the original.
- [`SPEC.md`](SPEC.md) is the full definition of the language.
- [`CHANGELOG.md`](CHANGELOG.md) lists the changes per version.

## Limits

- ok has no package manager, no user-defined types, no async and no
  interactive prompt for trying expressions. `ok -e 'print(1 + 1)'` runs
  one piece of code from the command line.
- A task cannot be restricted in what it may do. Trust decides whether a
  project's tasks run at all, and nothing more.
- ok is at version 0.5. A release before 1.0 can change behaviour; the
  changelog puts such changes first and says what to do.

Section 20 of [`SPEC.md`](SPEC.md) lists what is reserved for later
versions, and [`IDEAS.md`](IDEAS.md) collects the ideas that were left out.

## Other ways to get ok

### Download by hand

Download the binary for your machine from the
[releases page](https://github.com/xtr-dev/ok/releases/latest):

```
ok-x86_64-unknown-linux-musl      ok-aarch64-unknown-linux-musl
ok-x86_64-apple-darwin            ok-aarch64-apple-darwin
ok-x86_64-pc-windows-msvc.exe     ok-aarch64-pc-windows-msvc.exe
```

Check it against the release's `SHA256SUMS`, rename it to `ok` (`ok.exe` on
Windows) and put it on your PATH. Each release also has `THIRD_PARTY.md` and
the licence files.

### Wrappers: a project that brings its own ok

`ok self init --wrappers` adds three wrapper scripts to a project: `./ok`
(POSIX sh), `ok.cmd` and `ok.ps1`. They pin the version of ok that wrote
them and the checksum of each release binary. A contributor or a CI job
then runs `./ok build` (or `ok.cmd build`) without installing anything: the
wrapper downloads the right binary once, refuses it if the checksum does not
match, and runs it. `OK_DOWNLOAD_URL` points the wrappers at a mirror.
[Formatter, checker and wrappers](https://okrun.dev/docs/tools/) in the
guide has the details.

### Container image

Each release is also published as a container image, `ghcr.io/xtr-dev/ok`,
for `linux/amd64` and `linux/arm64`. It holds the release's Linux binary at
`/ok` and nothing else, so its main use is to copy ok into an image of your
own:

```dockerfile
COPY --from=ghcr.io/xtr-dev/ok:0.5.0 /ok /usr/local/bin/ok
```

The tags are the version (`0.5.0`), the minor version (`0.5`, which follows
patch releases) and `latest`.

The image can also run a project that is mounted at `/work`:

```sh
docker run --rm --user "$(id -u):$(id -g)" -v "$PWD:/work" ghcr.io/xtr-dev/ok:0.5.0 --trust build
```

Because the image has only ok in it:

- `run` finds no programs to start. Tasks that call `cargo`, `npm` or
  another tool need an image that has that tool, with ok copied in.
- `fetch` over HTTPS fails, because there are no CA certificates. Mount a
  certificate file and name it in `SSL_CERT_FILE`, or copy ok into an image
  that has certificates.
- Nothing remembers [trust](#trust) between runs, so pass `--trust` or set
  `OK_TRUST=1`.
- Without `--user`, files that a task writes belong to root.

### Build from source

Building needs Rust. The version is pinned in `rust-toolchain.toml`, and
rustup installs it when you run cargo.

```
cargo build --release      # binary at target/release/ok
cargo test --workspace
```

The package is named `okrun` and its binary is `ok`. ok is not published on
crates.io, so `cargo install` needs the repository:
`cargo install --git https://github.com/xtr-dev/ok okrun`.

## Shell completions

ok completes task names and flags when you press Tab:

```sh
# bash, in ~/.bashrc
eval "$(ok self completions bash)"

# zsh, in ~/.zshrc
eval "$(ok self completions zsh)"

# fish
ok self completions fish > ~/.config/fish/completions/ok.fish
```

```powershell
# PowerShell, in $PROFILE
ok self completions powershell | Out-String | Invoke-Expression
```

## Contributing

[`CONTRIBUTING.md`](CONTRIBUTING.md) says how to build, test and send a
change, and [`DECISIONS.md`](DECISIONS.md) logs the design choices.
[`SECURITY.md`](SECURITY.md) says how to report a vulnerability.

## Licence

Licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE),
at your option. Third-party notices for the dependencies compiled into the
binary are in [`THIRD_PARTY.md`](THIRD_PARTY.md).
