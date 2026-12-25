//! 内置 SSH 客户端认证流程：密码、私钥/证书、ssh-agent 与 keyboard-interactive。

#[cfg(unix)]
use russh::Signer;
use russh::client::Handle;
#[cfg(unix)]
use russh::keys::agent::AgentIdentity;
#[cfg(unix)]
use russh::keys::agent::client::{AgentClient, AgentStream};
use russh::keys::{PrivateKeyWithHashAlg, load_secret_key};
use tokio::sync::oneshot;

use crate::model::Host;

use super::{
    ActivePrompt, AuthPrompt, ClientHandler, Credentials, EventSender, SessionEvent, expand_home,
};

pub(super) async fn ask(events: &EventSender, prompt: AuthPrompt) -> Option<Vec<String>> {
    let (tx, rx) = oneshot::channel();
    let _ = events.send(SessionEvent::Prompt(ActivePrompt {
        prompt,
        reply: Some(tx),
    }));
    rx.await.ok()
}

pub(super) async fn authenticate(
    session: &mut Handle<ClientHandler>,
    host: &Host,
    events: &EventSender,
    credentials: Credentials,
) -> Result<(), String> {
    let user = host.user.clone();
    let rsa_hash = session
        .best_supported_rsa_hash()
        .await
        .map_err(|e| e.to_string())?
        .flatten();

    // 0. 弹窗输入或已记住的密码：优先尝试，失败后继续走 keyboard-interactive、密钥与交互认证。
    if let Some(password) = credentials.password.as_deref()
        && !password.is_empty()
    {
        if session
            .authenticate_password(&user, password)
            .await
            .map_err(|e| e.to_string())?
            .success()
        {
            return Ok(());
        }
        // 不少服务器（如 PAM / 2FA 前的密码认证）只开放 keyboard-interactive。
        if try_keyboard_interactive_with_password(session, &user, password).await {
            return Ok(());
        }
    }

    // 1. 配置了私钥文件：优先使用证书或私钥认证
    let identity = host.identity.trim();
    if !identity.is_empty() {
        let path = expand_home(identity);
        let passphrase = credentials.passphrase.as_deref().filter(|s| !s.is_empty());
        let private = match load_secret_key(&path, passphrase) {
            Ok(key) => key,
            Err(err) if passphrase.is_some() => load_secret_key(&path, None)
                .map_err(|_| tfn!("读取私钥 {} 失败：{err}", err => err ; path))?,
            Err(err) => return Err(tfn!("读取私钥 {} 失败：{err}", err => err ; path)),
        };
        let key = PrivateKeyWithHashAlg::new(std::sync::Arc::new(private), rsa_hash);
        let cert_path = format!("{path}-cert.pub");
        let cert = if std::path::Path::new(&cert_path).exists() {
            Some(russh::keys::load_openssh_certificate(&cert_path).map_err(
                |e| tfn!("读取 OpenSSH 证书 {cert_path} 失败：{e}", cert_path => cert_path, e => e),
            )?)
        } else {
            None
        };
        let result = if let Some(cert) = cert {
            session
                .authenticate_openssh_cert(&user, key, cert)
                .await
                .map_err(|e| e.to_string())?
        } else {
            session
                .authenticate_publickey(&user, key)
                .await
                .map_err(|e| e.to_string())?
        };
        if result.success() {
            return Ok(());
        }
    }

    // 2. 尝试本机 ssh-agent 中的密钥
    #[cfg(unix)]
    if let Ok(mut agent) = AgentClient::connect_env().await
        && let Ok(identities) = agent.request_identities().await
    {
        for identity in identities {
            let public = identity.public_key().into_owned();
            let mut signer = AgentSigner {
                agent: &mut agent,
                identity,
            };
            let result = session
                .authenticate_publickey_with(&user, public, rsa_hash, &mut signer)
                .await;
            if let Ok(auth) = result
                && auth.success()
            {
                return Ok(());
            }
        }
    }

    // 3. 密码 / keyboard-interactive（由界面交互输入，可勾选记住密码）
    let mut tried_keyboard_interactive = false;
    for _ in 0..3 {
        let answers = ask(
            events,
            AuthPrompt::Password {
                instruction: tf!("输入 {}@{} 的密码", user, host.host),
            },
        )
        .await;
        let Some(password) = answers.and_then(|mut a| a.pop()) else {
            return Err(tr!("用户取消认证").into());
        };
        let result = session
            .authenticate_password(&user, password)
            .await
            .map_err(|e| e.to_string())?;
        if result.success() {
            return Ok(());
        }
        if !tried_keyboard_interactive {
            tried_keyboard_interactive = true;
            if keyboard_interactive(session, &user, events).await.is_ok() {
                return Ok(());
            }
        }
    }
    Err(tr!("认证失败：密码错误或服务器拒绝登录").into())
}

/// 用已保存的密码静默应答 keyboard-interactive 认证，不弹出输入框。
async fn try_keyboard_interactive_with_password(
    session: &mut Handle<ClientHandler>,
    user: &str,
    password: &str,
) -> bool {
    let Ok(mut response) = session
        .authenticate_keyboard_interactive_start(user, None)
        .await
    else {
        return false;
    };
    for _ in 0..3 {
        match response {
            russh::client::KeyboardInteractiveAuthResponse::Success => return true,
            russh::client::KeyboardInteractiveAuthResponse::Failure { .. } => return false,
            russh::client::KeyboardInteractiveAuthResponse::InfoRequest { prompts, .. } => {
                let answers = vec![password.to_string(); prompts.len()];
                let Ok(next) = session
                    .authenticate_keyboard_interactive_respond(answers)
                    .await
                else {
                    return false;
                };
                response = next;
            }
        }
    }
    false
}

async fn keyboard_interactive(
    session: &mut Handle<ClientHandler>,
    user: &str,
    events: &EventSender,
) -> Result<(), String> {
    let mut response = session
        .authenticate_keyboard_interactive_start(user, None)
        .await
        .map_err(|e| e.to_string())?;
    for _ in 0..8 {
        match response {
            russh::client::KeyboardInteractiveAuthResponse::Success => return Ok(()),
            russh::client::KeyboardInteractiveAuthResponse::Failure { .. } => {
                return Err(tr!("keyboard-interactive 认证失败").into());
            }
            russh::client::KeyboardInteractiveAuthResponse::InfoRequest {
                name,
                instructions,
                prompts,
            } => {
                let items: Vec<(String, bool)> =
                    prompts.iter().map(|p| (p.prompt.clone(), p.echo)).collect();
                let Some(answers) = ask(
                    events,
                    AuthPrompt::KeyboardInteractive {
                        name,
                        instruction: instructions,
                        prompts: items,
                    },
                )
                .await
                else {
                    return Err(tr!("用户取消认证").into());
                };
                if answers.len() != prompts.len() {
                    return Err(tr!("认证响应数量不匹配").into());
                }
                response = session
                    .authenticate_keyboard_interactive_respond(answers)
                    .await
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    Err(tr!("keyboard-interactive 认证轮次过多").into())
}

#[cfg(unix)]
struct AgentSigner<'a, S: AgentStream> {
    agent: &'a mut AgentClient<S>,
    identity: AgentIdentity,
}

#[cfg(unix)]
impl<S: AgentStream + Send + Unpin> Signer for AgentSigner<'_, S> {
    type Error = russh::SendError;

    async fn auth_sign(
        &mut self,
        _key: &AgentIdentity,
        hash_alg: Option<russh::keys::HashAlg>,
        to_sign: Vec<u8>,
    ) -> Result<Vec<u8>, Self::Error> {
        self.agent
            .sign_request(&self.identity, hash_alg, to_sign)
            .await
            .map_err(|_| russh::SendError {})
    }
}
