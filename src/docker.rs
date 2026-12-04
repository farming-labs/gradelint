//! Running task containers through the `docker` CLI.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

/// Label on every image and container gradelint creates, so they can be
/// found and pruned with `--filter label=gradelint`.
pub const LABEL: &str = "gradelint";

/// Environment variable that names the container CLI to run.
pub const PROGRAM_ENV: &str = "GRADELINT_DOCKER";

const QUICK_TIMEOUT: Duration = Duration::from_secs(60);
const BUILD_TIMEOUT: Duration = Duration::from_secs(30 * 60);
const PULL_TIMEOUT: Duration = Duration::from_secs(30 * 60);
const POLL_INTERVAL: Duration = Duration::from_millis(25);
/// Copying an artifact in or out of a container.
const TRANSFER_TIMEOUT: Duration = Duration::from_secs(10 * 60);

/// Keeps a container alive between `docker exec` calls. It is removed when
/// the check finishes, long before this runs out.
const KEEPALIVE_SECONDS: &str = "604800";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    message: String,
}

impl Error {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

/// The result of one CLI call.
#[derive(Debug)]
pub struct RunOutput {
    /// Exit code, or `None` when the process was killed.
    pub status: Option<i32>,
    pub timed_out: bool,
    pub stdout: String,
    pub stderr: String,
}

impl RunOutput {
    pub fn success(&self) -> bool {
        self.status == Some(0)
    }
}

/// Like [`RunOutput`], with stdout kept as bytes.
#[derive(Debug)]
struct RawOutput {
    status: Option<i32>,
    timed_out: bool,
    stdout: Vec<u8>,
    stderr: String,
}

/// What a path is inside a container. A symlink is reported as a link,
/// not as what it points to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathKind {
    File,
    Folder,
    Symlink,
}

/// The container CLI.
#[derive(Debug, Clone)]
pub struct Docker {
    program: OsString,
    /// CPUs the daemon's host has, asked once.
    host_cpus: OnceLock<Option<f64>>,
}

/// Limits for one container. `None` leaves Docker's default.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Limits {
    pub cpus: Option<f64>,
    pub memory_mb: Option<u64>,
}

impl Docker {
    /// Uses `GRADELINT_DOCKER` when set, else `docker`.
    pub fn from_env() -> Self {
        let program = std::env::var_os(PROGRAM_ENV)
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| OsString::from("docker"));
        Self {
            program,
            host_cpus: OnceLock::new(),
        }
    }

    /// The CPU limit, lowered to the host's count when it asks for more.
    fn capped_cpus(&self, limits: Limits) -> Option<f64> {
        let cpus = limits.cpus?;
        Some(match self.host_cpus() {
            Some(host) => cpus.min(host),
            None => cpus,
        })
    }

    /// Starts a compose project the way Harbor does: a `main` service built
    /// from `dir` or running `prebuilt`, kept alive with `sleep infinity`,
    /// under the task's own `dir/docker-compose.yaml`, which can override any
    /// of it. Limits and the working folder apply to `main` only.
    pub fn compose_up(
        &self,
        dir: &Path,
        prebuilt: Option<&str>,
        workdir: Option<&str>,
        limits: Limits,
    ) -> Result<ComposeStack<'_>, Error> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let project = format!(
            "gradelint-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        // Compose resolves relative paths against the project directory, so a
        // relative task path would point the build context at the wrong
        // folder.
        let dir = &dir
            .canonicalize()
            .map_err(|error| Error::new(format!("could not resolve {}: {error}", dir.display())))?;
        let quote = |text: &str| serde_json::to_string(text).unwrap_or_default();
        let dir_text = dir.to_string_lossy();
        let keepalive = r#"command: ["sh", "-c", "sleep infinity"]"#;
        let base = match prebuilt {
            Some(image) => format!(
                "services:\n  main:\n    image: {}\n    {keepalive}\n",
                quote(image)
            ),
            None => format!(
                "services:\n  main:\n    build:\n      context: {}\n    pull_policy: build\n    {keepalive}\n",
                quote(&dir_text)
            ),
        };
        let mut settings = format!("services:\n  main:\n    labels:\n      {LABEL}: \"1\"\n");
        if let Some(cpus) = self.capped_cpus(limits) {
            settings.push_str(&format!("    cpus: {cpus}\n"));
        }
        if let Some(memory_mb) = limits.memory_mb {
            settings.push_str(&format!("    mem_limit: {memory_mb}m\n"));
        }
        if let Some(workdir) = workdir {
            settings.push_str(&format!("    working_dir: {}\n", quote(workdir)));
        }

        let temp = std::env::temp_dir();
        let settings_path = temp.join(format!("{project}-settings.yaml"));
        let base_path = temp.join(format!("{project}-base.yaml"));
        for (path, text) in [(&settings_path, &settings), (&base_path, &base)] {
            std::fs::write(path, text).map_err(|error| {
                Error::new(format!("could not write {}: {error}", path.display()))
            })?;
        }
        // Harbor puts its resource settings first and the task's file last,
        // so the task can override anything.
        let mut args: Vec<OsString> = ["compose", "-p", &project, "--project-directory"]
            .iter()
            .map(OsString::from)
            .collect();
        args.push(dir.as_os_str().to_owned());
        for file in [
            settings_path.clone(),
            base_path.clone(),
            dir.join("docker-compose.yaml"),
        ] {
            args.push("-f".into());
            args.push(file.into_os_string());
        }
        // Variables Harbor exports for compose files to use.
        let mut env = vec![
            ("CONTEXT_DIR".to_string(), dir_text.into_owned()),
            ("MAIN_IMAGE_NAME".to_string(), format!("{project}-main")),
        ];
        if let Some(image) = prebuilt {
            env.push(("PREBUILT_IMAGE_NAME".to_string(), image.to_string()));
        }
        if let Some(cpus) = self.capped_cpus(limits) {
            env.push(("CPUS".to_string(), format!("{cpus}")));
        }
        if let Some(memory_mb) = limits.memory_mb {
            env.push(("MEMORY".to_string(), format!("{memory_mb}M")));
        }

        let mut stack = ComposeStack {
            docker: self,
            args,
            env,
            files: vec![settings_path, base_path],
            main: None,
        };
        let up = stack.compose(&["up", "--detach", "--build"], BUILD_TIMEOUT)?;
        if up.timed_out {
            return Err(Error::new(format!(
                "docker compose up did not finish within {} minutes; check that the images build and pull",
                BUILD_TIMEOUT.as_secs() / 60
            )));
        }
        if !up.success() {
            return Err(Error::new(format!(
                "docker compose up failed: {}; check docker-compose.yaml, and that `docker compose` is installed",
                last_line(&up.stderr)
            )));
        }
        let ps = stack.compose(&["ps", "--quiet", "main"], QUICK_TIMEOUT)?;
        let id = last_line(&ps.stdout);
        if !ps.success() || id.is_empty() {
            return Err(Error::new(format!(
                "docker compose started no main service: {}; the main service must keep running",
                last_line(&ps.stderr)
            )));
        }
        stack.main = Some(Container {
            docker: self,
            id: id.to_string(),
            owned: false,
        });
        Ok(stack)
    }

    /// The daemon host's CPU count, or `None` when Docker won't say.
    fn host_cpus(&self) -> Option<f64> {
        *self.host_cpus.get_or_init(|| {
            let output = self
                .run(&["info", "--format", "{{.NCPU}}"], QUICK_TIMEOUT)
                .ok()?;
            output
                .success()
                .then(|| output.stdout.trim().parse::<f64>().ok())
                .flatten()
                .filter(|cpus| *cpus > 0.0)
        })
    }

    /// Fails unless the CLI runs and can reach its daemon.
    pub fn check_available(&self) -> Result<(), Error> {
        let output = self.run(
            &["version", "--format", "{{.Server.Version}}"],
            QUICK_TIMEOUT,
        )?;
        if output.success() {
            Ok(())
        } else {
            Err(Error::new(format!(
                "{} cannot reach its daemon: {}; start Docker and rerun",
                self.name(),
                last_line(&output.stderr)
            )))
        }
    }

    /// Builds `context/Dockerfile` and returns the image ID. `name` is how
    /// error messages refer to the Dockerfile, such as `tests/Dockerfile`.
    pub fn build(&self, context: &Path, name: &str) -> Result<String, Error> {
        let label = format!("{LABEL}=1");
        let args: [&OsStr; 5] = [
            "build".as_ref(),
            "--quiet".as_ref(),
            "--label".as_ref(),
            label.as_ref(),
            context.as_os_str(),
        ];
        let output = self.run(&args, BUILD_TIMEOUT)?;
        if output.timed_out {
            return Err(Error::new(format!(
                "{name} did not build within {} minutes; check that Docker can pull its base image",
                BUILD_TIMEOUT.as_secs() / 60
            )));
        }
        let image = last_line(&output.stdout);
        if !output.success() || image.is_empty() {
            return Err(Error::new(format!(
                "{name} failed to build: {}; fix the Dockerfile or check that Docker can pull its base image",
                last_line(&output.stderr)
            )));
        }
        Ok(image.to_string())
    }

    /// Pulls `image` unless it is already local. `docker run` would pull it
    /// too, but under the one-minute start timeout, which a large image
    /// outlasts.
    pub fn ensure_image(&self, image: &str) -> Result<(), Error> {
        let local = self.run(
            &["image", "inspect", "--format", "{{.Id}}", image],
            QUICK_TIMEOUT,
        )?;
        if local.success() {
            return Ok(());
        }
        let output = self.run(&["pull", "--quiet", image], PULL_TIMEOUT)?;
        if output.timed_out {
            return Err(Error::new(format!(
                "could not pull {image} within {} minutes; check that Docker can reach its registry",
                PULL_TIMEOUT.as_secs() / 60
            )));
        }
        if !output.success() {
            return Err(Error::new(format!(
                "could not pull {image}: {}; check [environment] docker_image and that Docker can reach its registry",
                last_line(&output.stderr)
            )));
        }
        Ok(())
    }

    /// Starts a container from `image` that stays up until it is dropped.
    /// A CPU limit above what the host has is lowered to the host's count,
    /// since Docker refuses to start the container otherwise.
    pub fn start(
        &self,
        image: &str,
        workdir: Option<&str>,
        limits: Limits,
    ) -> Result<Container<'_>, Error> {
        let label = format!("{LABEL}=1");
        let mut args = vec![
            "run".to_string(),
            "--detach".into(),
            "--rm".into(),
            "--label".into(),
            label,
            "--entrypoint".into(),
            "sleep".into(),
        ];
        if let Some(workdir) = workdir {
            args.extend(["--workdir".into(), workdir.into()]);
        }
        if let Some(cpus) = self.capped_cpus(limits) {
            args.extend(["--cpus".into(), format!("{cpus}")]);
        }
        if let Some(memory_mb) = limits.memory_mb {
            args.extend(["--memory".into(), format!("{memory_mb}m")]);
        }
        args.extend([image.into(), KEEPALIVE_SECONDS.into()]);
        let output = self.run(&args, QUICK_TIMEOUT)?;
        let id = last_line(&output.stdout);
        if !output.success() || id.is_empty() {
            return Err(Error::new(format!(
                "could not start a container from {image}: {}; check that the image exists and has `sleep`",
                last_line(&output.stderr)
            )));
        }
        Ok(Container {
            docker: self,
            id: id.to_string(),
            owned: true,
        })
    }

    fn name(&self) -> String {
        self.program.to_string_lossy().into_owned()
    }

    /// Runs the CLI and kills it after `timeout`.
    fn run<S: AsRef<OsStr>>(&self, args: &[S], timeout: Duration) -> Result<RunOutput, Error> {
        let output = self.run_raw(args, timeout, None)?;
        Ok(RunOutput {
            status: output.status,
            timed_out: output.timed_out,
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: output.stderr,
        })
    }

    /// Runs the CLI with `input` on stdin and kills it after `timeout`.
    /// Input is written and output read on separate threads, so a chatty
    /// process can't fill a pipe and stall.
    fn run_raw<S: AsRef<OsStr>>(
        &self,
        args: &[S],
        timeout: Duration,
        input: Option<Vec<u8>>,
    ) -> Result<RawOutput, Error> {
        self.run_raw_with_env(args, timeout, input, &[])
    }

    fn run_raw_with_env<S: AsRef<OsStr>>(
        &self,
        args: &[S],
        timeout: Duration,
        input: Option<Vec<u8>>,
        env: &[(String, String)],
    ) -> Result<RawOutput, Error> {
        let mut child = Command::new(&self.program)
            .args(args)
            .envs(env.iter().map(|(key, value)| (key, value)))
            .stdin(if input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| self.spawn_error(&error))?;

        let writer = input.map(|bytes| {
            let stdin = child.stdin.take();
            thread::spawn(move || {
                if let Some(mut stdin) = stdin {
                    // A process that exits early closes the pipe; its exit
                    // status reports the failure.
                    let _ = stdin.write_all(&bytes);
                }
            })
        });
        let stdout = read_in_background(child.stdout.take());
        let stderr = read_in_background(child.stderr.take());
        let (status, timed_out) = wait_with_timeout(&mut child, timeout)
            .map_err(|error| Error::new(format!("could not wait for {}: {error}", self.name())))?;
        if let Some(writer) = writer {
            let _ = writer.join();
        }

        Ok(RawOutput {
            status,
            timed_out,
            stdout: stdout.join().unwrap_or_default(),
            stderr: String::from_utf8_lossy(&stderr.join().unwrap_or_default()).into_owned(),
        })
    }

    fn spawn_error(&self, error: &io::Error) -> Error {
        if error.kind() == io::ErrorKind::NotFound {
            Error::new(format!(
                "{} is not installed; install Docker, or set {PROGRAM_ENV} to a Docker-compatible CLI",
                self.name()
            ))
        } else {
            Error::new(format!("could not run {}: {error}", self.name()))
        }
    }
}

/// A running container. Dropping it removes the container.
#[derive(Debug)]
pub struct Container<'d> {
    docker: &'d Docker,
    id: String,
    /// False when a compose project removes the container instead.
    owned: bool,
}

/// A running compose project. Dropping it runs `docker compose down`, which
/// removes its containers, networks, volumes and the images it built.
#[derive(Debug)]
pub struct ComposeStack<'d> {
    docker: &'d Docker,
    /// `compose -p <project> --project-directory <dir> -f <file>...`
    args: Vec<OsString>,
    env: Vec<(String, String)>,
    /// Files gradelint wrote for this project.
    files: Vec<PathBuf>,
    main: Option<Container<'d>>,
}

impl<'d> ComposeStack<'d> {
    /// The `main` service, where answers act and graders run.
    pub fn main(&self) -> &Container<'d> {
        self.main
            .as_ref()
            .expect("compose_up returns a stack only once main is running")
    }

    fn compose(&self, command: &[&str], timeout: Duration) -> Result<RunOutput, Error> {
        let mut args = self.args.clone();
        args.extend(command.iter().map(OsString::from));
        let output = self
            .docker
            .run_raw_with_env(&args, timeout, None, &self.env)?;
        Ok(RunOutput {
            status: output.status,
            timed_out: output.timed_out,
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: output.stderr,
        })
    }
}

impl Drop for ComposeStack<'_> {
    fn drop(&mut self) {
        let down = self.compose(
            &[
                "down",
                "--volumes",
                "--remove-orphans",
                "--rmi",
                "local",
                "--timeout",
                "1",
            ],
            BUILD_TIMEOUT,
        );
        if !matches!(&down, Ok(output) if output.success()) {
            let project = self
                .args
                .get(2)
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            eprintln!(
                "warning: could not remove compose project {project}; remove it with `docker compose -p {project} down`"
            );
        }
        for file in &self.files {
            let _ = std::fs::remove_file(file);
        }
    }
}

impl Container<'_> {
    /// Runs `command` inside the container.
    pub fn exec(&self, command: &[&str], timeout: Duration) -> Result<RunOutput, Error> {
        let mut args = vec!["exec", self.id.as_str()];
        args.extend_from_slice(command);
        self.docker.run(&args, timeout)
    }

    /// Copies the contents of `source` into `destination`, creating it first.
    pub fn copy_dir(&self, source: &Path, destination: &str) -> Result<(), Error> {
        let created = self.exec(&["mkdir", "-p", destination], QUICK_TIMEOUT)?;
        if !created.success() {
            return Err(Error::new(format!(
                "could not create {destination} in the container: {}",
                last_line(&created.stderr)
            )));
        }
        // `source/.` copies the folder's contents rather than the folder.
        let contents = source.join(".");
        let target = format!("{}:{destination}", self.id);
        let args: [&OsStr; 3] = ["cp".as_ref(), contents.as_os_str(), target.as_ref()];
        let output = self.docker.run(&args, QUICK_TIMEOUT)?;
        if output.success() {
            Ok(())
        } else {
            Err(Error::new(format!(
                "could not copy {} into the container: {}",
                source.display(),
                last_line(&output.stderr)
            )))
        }
    }

    /// True when `path` is a regular file in the container.
    pub fn file_exists(&self, path: &str) -> Result<bool, Error> {
        Ok(self.exec(&["test", "-f", path], QUICK_TIMEOUT)?.success())
    }

    /// The contents of `path`, or `None` when it can't be read.
    pub fn read_file(&self, path: &str) -> Result<Option<String>, Error> {
        let output = self.exec(&["cat", path], QUICK_TIMEOUT)?;
        Ok(output.success().then_some(output.stdout))
    }

    /// What `path` is, or `None` when nothing is there.
    pub fn path_kind(&self, path: &str) -> Result<Option<PathKind>, Error> {
        let script = r#"if [ -L "$1" ]; then echo link; elif [ -d "$1" ]; then echo folder; elif [ -e "$1" ]; then echo file; else echo none; fi"#;
        let output = self.exec(&["sh", "-c", script, "sh", path], QUICK_TIMEOUT)?;
        match output.stdout.trim() {
            "link" => Ok(Some(PathKind::Symlink)),
            "folder" => Ok(Some(PathKind::Folder)),
            "file" => Ok(Some(PathKind::File)),
            "none" => Ok(None),
            _ => Err(Error::new(format!(
                "could not inspect {path} in the container: {}",
                last_line(&output.stderr)
            ))),
        }
    }

    /// A tar archive of `path` as `docker cp` writes it: every member sits
    /// under the path's base name, and symlinks are not followed.
    pub fn export(&self, path: &str) -> Result<Vec<u8>, Error> {
        let source = format!("{}:{path}", self.id);
        let output = self
            .docker
            .run_raw(&["cp", source.as_str(), "-"], TRANSFER_TIMEOUT, None)?;
        if output.timed_out {
            return Err(Error::new(format!(
                "copying {path} out of the container took more than {} minutes",
                TRANSFER_TIMEOUT.as_secs() / 60
            )));
        }
        if output.status != Some(0) {
            return Err(Error::new(format!(
                "could not copy {path} out of the container: {}",
                last_line(&output.stderr)
            )));
        }
        Ok(output.stdout)
    }

    /// A tar archive of the contents of folder `dir`, made inside the
    /// container with `tar --exclude`, which is how Harbor collects a folder
    /// with exclusions. Members sit under `.`.
    pub fn export_excluding(&self, dir: &str, exclude: &[String]) -> Result<Vec<u8>, Error> {
        let mut args = vec!["exec", self.id.as_str(), "tar", "-cf", "-"];
        let flags: Vec<String> = exclude
            .iter()
            .map(|pattern| format!("--exclude={pattern}"))
            .collect();
        args.extend(flags.iter().map(String::as_str));
        args.extend(["-C", dir, "."]);
        let output = self.docker.run_raw(&args, TRANSFER_TIMEOUT, None)?;
        if output.timed_out || output.status != Some(0) {
            return Err(Error::new(format!(
                "could not archive {dir} with tar in the container: {}; artifacts with exclude need tar in the image",
                if output.timed_out {
                    "timed out"
                } else {
                    last_line(&output.stderr)
                }
            )));
        }
        Ok(output.stdout)
    }

    /// Extracts a tar archive into the existing folder `dir`.
    pub fn import(&self, archive: Vec<u8>, dir: &str) -> Result<(), Error> {
        let target = format!("{}:{dir}", self.id);
        let output = self.docker.run_raw(
            &["cp", "-", target.as_str()],
            TRANSFER_TIMEOUT,
            Some(archive),
        )?;
        if output.status == Some(0) && !output.timed_out {
            Ok(())
        } else {
            Err(Error::new(format!(
                "could not copy into {dir} in the container: {}",
                if output.timed_out {
                    "timed out"
                } else {
                    last_line(&output.stderr)
                }
            )))
        }
    }
}

impl Drop for Container<'_> {
    fn drop(&mut self) {
        if !self.owned {
            return;
        }
        let removed = Command::new(&self.docker.program)
            .args(["rm", "--force", self.id.as_str()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        if !matches!(removed, Ok(status) if status.success()) {
            eprintln!(
                "warning: could not remove container {}; remove it with `docker rm -f {}`",
                self.id, self.id
            );
        }
    }
}

fn read_in_background<R: Read + Send + 'static>(stream: Option<R>) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut stream) = stream {
            let _ = stream.read_to_end(&mut bytes);
        }
        bytes
    })
}

fn wait_with_timeout(child: &mut Child, timeout: Duration) -> io::Result<(Option<i32>, bool)> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok((status.code(), false));
        }
        if Instant::now() >= deadline {
            // Killing the CLI client is enough: the container that ran the
            // command is removed right after, which stops the process inside.
            let _ = child.kill();
            let _ = child.wait();
            return Ok((None, true));
        }
        thread::sleep(POLL_INTERVAL);
    }
}

fn last_line(text: &str) -> &str {
    text.lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_line_skips_trailing_blank_lines() {
        assert_eq!(last_line("one\ntwo\n\n  \n"), "two");
        assert_eq!(last_line(""), "");
    }

    #[test]
    fn missing_program_names_the_fix() {
        let docker = Docker {
            program: OsString::from("gradelint-no-such-docker"),
            host_cpus: OnceLock::new(),
        };
        let error = docker.check_available().unwrap_err().to_string();
        assert!(
            error.contains("gradelint-no-such-docker is not installed"),
            "{error}"
        );
        assert!(error.contains(PROGRAM_ENV), "{error}");
    }
}
