//! Hand verification and reset links to an operator-configured local mail relay.

use super::Failure;
use std::{path::PathBuf, process::Stdio, time::Duration};
use tokio::{io::AsyncWriteExt, process::Command, sync::mpsc, time::timeout};
pub(super) struct Letter {
    pub email: String,
    pub token: String,
    pub kind: &'static str,
    pub send: bool,
}
pub(super) struct Mail {
    sender: Option<mpsc::Sender<Letter>>,
}
impl Mail {
    pub(super) fn configure(origin: Option<&str>) -> Self {
        let path = std::env::var_os("TBG_ORIGINS_SENDMAIL").map(PathBuf::from);
        let Some((path, origin)) = path
            .filter(|p| p.is_absolute() && p.is_file())
            .zip(origin.map(str::to_owned))
        else {
            return Self { sender: None };
        };
        let (sender, mut receiver) = mpsc::channel::<Letter>(32);
        tokio::spawn(async move {
            while let Some(letter) = receiver.recv().await {
                if letter.send
                    && !matches!(
                        timeout(Duration::from_secs(5), deliver(&path, &origin, letter)).await,
                        Ok(Ok(()))
                    )
                {
                    tracing::warn!("account mail relay did not accept a message");
                }
            }
        });
        Self {
            sender: Some(sender),
        }
    }
    pub(super) fn available(&self) -> bool {
        self.sender.is_some()
    }
    pub(super) fn reserve(&self) -> Result<mpsc::OwnedPermit<Letter>, Failure> {
        self.sender
            .clone()
            .ok_or(Failure::Unavailable)?
            .try_reserve_owned()
            .map_err(|_| Failure::Unavailable)
    }
}
async fn deliver(path: &PathBuf, origin: &str, letter: Letter) -> std::io::Result<()> {
    let mut child = Command::new(path)
        .args(["-i", "-t"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()?;
    let mut input = child.stdin.take().ok_or(std::io::ErrorKind::BrokenPipe)?;
    // A verification link confirms the account when opened; a reset link asks for a new password.
    let (subject, body) = if letter.kind == "verify" {
        (
            "TBG Origins - confirm your account / confirme sua conta",
            "Open the link below to confirm your TBG Origins account (valid for 15 minutes). Then sign in on the app with your email and password.\r\nAbra o link abaixo para confirmar sua conta TBG Origins (válido por 15 minutos). Depois, entre no aplicativo com seu e-mail e senha.",
        )
    } else {
        (
            "TBG Origins - new password / nova senha",
            "Open the link below within 15 minutes to choose a new password.\r\nAbra o link abaixo em até 15 minutos para escolher uma nova senha.",
        )
    };
    let message = format!(
        "To: {}\r\nSubject: {subject}\r\nMIME-Version: 1.0\r\nContent-Type: text/plain; charset=UTF-8\r\n\r\n{body}\r\n\r\n{origin}/account/#{}={}\r\n\r\nIf you did not ask for this, ignore this message. / Se você não pediu isto, ignore esta mensagem.\r\n",
        letter.email, letter.kind, letter.token
    );
    input.write_all(message.as_bytes()).await?;
    drop(input);
    if child.wait().await?.success() {
        Ok(())
    } else {
        Err(std::io::Error::other("mail delivery failed"))
    }
}
