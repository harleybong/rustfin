use crate::config::Config;
use crate::error::{Error, Result};
use crate::status::{route_for, Route, State, Status};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::{Duration, Instant};

/// Variável que leva a chave de autenticação ao sidecar. Fora da linha de
/// comando de propósito, para não aparecer na lista de processos.
pub const AUTH_KEY_ENV: &str = "RUSTFIN_TAILNET_AUTH_KEY";

/// Gerencia o nó embutido no PC, onde o lado Go roda como sidecar filho.
///
/// Protocolo: comandos JSON por linha na entrada do sidecar, status JSON
/// por linha na saída. No Android a mesma biblioteca Go roda dentro do
/// processo e entrega o mesmo status JSON, lido por `Status::parse_json`.
///
/// Desligado é o estado normal de quem não usa a opção: `start` com a
/// opção desligada não sobe processo nenhum e a rota segue direta.
pub struct TailnetManager {
    config: Config,
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    lines: Option<Receiver<String>>,
    last: Status,
}

impl TailnetManager {
    pub fn new(config: Config) -> Self {
        let last = if config.enabled {
            Status::stopped(&config.hostname)
        } else {
            Status::disabled(&config.hostname)
        };
        Self {
            config,
            child: None,
            stdin: None,
            lines: None,
            last,
        }
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn is_enabled(&self) -> bool {
        self.config.enabled
    }

    /// Liga ou desliga a opção. Desligar encerra o sidecar e volta a rota
    /// para o caminho direto na hora. Ligar sobe o nó com o estado
    /// persistente, sem pedir login de novo se ele já foi feito.
    pub fn set_enabled(&mut self, enabled: bool) -> Result<Status> {
        self.config.enabled = enabled;
        if enabled {
            self.start()
        } else {
            self.stop()?;
            self.last = Status::disabled(&self.config.hostname);
            Ok(self.last.clone())
        }
    }

    /// Sobe o sidecar se a opção estiver ligada. Com a opção desligada,
    /// devolve o status desligado sem tocar em processo nenhum.
    pub fn start(&mut self) -> Result<Status> {
        if !self.config.enabled {
            self.last = Status::disabled(&self.config.hostname);
            return Ok(self.last.clone());
        }
        self.refresh();
        if self.child.is_some() {
            return Ok(self.last.clone());
        }
        self.config.validate()?;
        let sidecar = self.config.sidecar_path.clone().ok_or_else(|| {
            Error::Sidecar(
                "caminho do sidecar não configurado, o acesso direto segue valendo".to_string(),
            )
        })?;
        std::fs::create_dir_all(&self.config.state_dir)?;

        let mut command = Command::new(&sidecar);
        command
            .arg("--hostname")
            .arg(&self.config.hostname)
            .arg("--state-dir")
            .arg(&self.config.state_dir);
        if let Some(url) = &self.config.control_url {
            command.arg("--control-url").arg(url);
        }
        if self.config.verbose {
            command.arg("--verbose");
        }
        // Sem chave ambiente herdada: o tsnet leria TS_AUTHKEY por conta
        // própria e logaria o nó numa conta que o usuário não escolheu
        // nesta tela.
        command.env_remove("TS_AUTHKEY").env_remove("TS_AUTH_KEY");
        match &self.config.auth_key {
            Some(key) => {
                command.env(AUTH_KEY_ENV, key);
            }
            None => {
                command.env_remove(AUTH_KEY_ENV);
            }
        }
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        hide_console_window(&mut command);

        let mut child = command.spawn().map_err(|e| {
            Error::Sidecar(format!(
                "não foi possível subir {}: {e}, o acesso direto segue valendo",
                sidecar.display()
            ))
        })?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| Error::Sidecar("sidecar sem saída".to_string()))?;
        self.stdin = child.stdin.take();
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                match line {
                    Ok(line) if !line.trim().is_empty() => {
                        if tx.send(line).is_err() {
                            break;
                        }
                    }
                    Ok(_) => {}
                    Err(_) => break,
                }
            }
        });
        self.lines = Some(rx);
        self.child = Some(child);
        self.last = Status::starting(&self.config.hostname);
        Ok(self.last.clone())
    }

    /// Encerra o sidecar com calma e, se ele não sair, mata o processo.
    /// O estado persistente fica na pasta, então ligar de novo não pede
    /// login outra vez.
    pub fn stop(&mut self) -> Result<Status> {
        if let Some(mut stdin) = self.stdin.take() {
            let _ = writeln!(stdin, "{{\"cmd\":\"shutdown\"}}");
            let _ = stdin.flush();
        }
        if let Some(mut child) = self.child.take() {
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                match child.try_wait() {
                    Ok(Some(_)) => break,
                    Ok(None) if Instant::now() < deadline => {
                        std::thread::sleep(Duration::from_millis(50));
                    }
                    Ok(None) => {
                        let _ = child.kill();
                        let _ = child.wait();
                        break;
                    }
                    Err(_) => break,
                }
            }
        }
        self.lines = None;
        self.last = if self.config.enabled {
            Status::stopped(&self.config.hostname)
        } else {
            Status::disabled(&self.config.hostname)
        };
        Ok(self.last.clone())
    }

    /// Pede um status fresco ao sidecar e devolve o mais recente conhecido.
    pub fn request_status(&mut self) -> Status {
        if let Some(stdin) = &mut self.stdin {
            let _ = writeln!(stdin, "{{\"cmd\":\"status\"}}");
            let _ = stdin.flush();
        }
        self.refresh();
        self.last.clone()
    }

    /// Status mais recente, drenando o que o sidecar já emitiu.
    pub fn status(&mut self) -> Status {
        self.refresh();
        self.last.clone()
    }

    /// Rota atual do tráfego do servidor. Direta sempre que o nó não
    /// estiver rodando, para a opção nunca quebrar o acesso de sempre.
    pub fn route(&mut self) -> Route {
        let status = self.status();
        route_for(self.config.enabled, Some(&status))
    }

    /// Espera o status satisfazer a condição, por exemplo rodando ou
    /// pedindo login, até o prazo acabar.
    pub fn wait_for<F>(&mut self, timeout: Duration, mut condition: F) -> Result<Status>
    where
        F: FnMut(&Status) -> bool,
    {
        let deadline = Instant::now() + timeout;
        loop {
            let status = self.status();
            if condition(&status) {
                return Ok(status);
            }
            if status.state == State::Error || status.state == State::Disabled {
                return Ok(status);
            }
            if Instant::now() >= deadline {
                return Err(Error::Timeout);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn refresh(&mut self) {
        if let Some(lines) = &self.lines {
            loop {
                match lines.try_recv() {
                    Ok(line) => match Status::parse_json(&line) {
                        Ok(status) => self.last = status,
                        Err(e) => {
                            self.last = Status::error(&self.config.hostname, e.to_string());
                        }
                    },
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => break,
                }
            }
        }
        if let Some(child) = &mut self.child {
            if let Ok(Some(exit)) = child.try_wait() {
                self.child = None;
                self.stdin = None;
                if self.last.state != State::Error && self.last.state != State::Stopped {
                    self.last = Status::error(
                        &self.config.hostname,
                        format!("sidecar encerrou com {exit}, o acesso direto segue valendo"),
                    );
                }
            }
        }
    }
}

impl Drop for TailnetManager {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(windows)]
fn hide_console_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    // CREATE_NO_WINDOW: o sidecar não abre janela de console no PC.
    command.creation_flags(0x0800_0000);
}

#[cfg(not(windows))]
fn hide_console_window(_command: &mut Command) {}
