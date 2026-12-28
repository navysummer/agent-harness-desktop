//! Remote host use cases (设置 → 远程): pairing, connectivity checks and
//! remote session control. All network work goes through the
//! [`RemoteClient`] port, so callers must stay off the UI thread.

use std::sync::Arc;

use ah_domain::{
    Error, RemoteEntry, RemoteHealth, RemoteHost, RemoteReply, RemoteSession, Result, host_id,
    normalize_address, validate_token,
};
use ah_ports::{RemoteClient, RemoteHostStore, SecretStore};
use tracing::instrument;

pub struct RemoteService {
    store: Arc<dyn RemoteHostStore>,
    secrets: Arc<dyn SecretStore>,
    client: Arc<dyn RemoteClient>,
}

impl RemoteService {
    #[must_use]
    pub fn new(
        store: Arc<dyn RemoteHostStore>,
        secrets: Arc<dyn SecretStore>,
        client: Arc<dyn RemoteClient>,
    ) -> Self {
        Self {
            store,
            secrets,
            client,
        }
    }

    /// Paired hosts, in pairing order.
    #[must_use]
    pub fn hosts(&self) -> Vec<RemoteHost> {
        self.store.load().unwrap_or_default()
    }

    /// Pairs with a remote service and stores the host.
    ///
    /// The token is validated, the address normalized, the pairing confirmed
    /// against the remote (so a wrong token or unreachable host never
    /// creates a host entry) and only then persisted — the token itself goes
    /// to the keyring, never to `remote.toml`.
    #[instrument(skip(self, token), name = "remote.pair")]
    pub fn pair(&self, name: &str, address: &str, token: &str) -> Result<RemoteHost> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::InvalidProfile("远程主机名称不能为空".into()));
        }
        let address = normalize_address(address).map_err(Error::InvalidProfile)?;
        let token = token.trim();
        validate_token(token).map_err(Error::InvalidProfile)?;
        let remote_id = self.client.pair(&address, token, name)?;
        let mut hosts = self.hosts();
        let existing_ids: Vec<String> = hosts.iter().map(|h| h.id.clone()).collect();
        let id = host_id(&remote_id, &existing_ids);
        let key_ref = RemoteHost::key_ref(&id);
        self.secrets.set(&key_ref, token)?;
        let host = RemoteHost {
            id,
            name: name.to_owned(),
            address,
            token_ref: key_ref,
            paired_at: now_ms(),
            last_seen: None,
            remote_version: String::new(),
            kernels: Vec::new(),
        };
        host.validate().map_err(Error::InvalidProfile)?;
        hosts.push(host.clone());
        self.store.save(&hosts)?;
        tracing::info!(host = %host.id, address = %host.address, "remote host paired");
        Ok(host)
    }

    /// Removes one host and its keyring token.
    pub fn remove(&self, id: &str) -> Result<()> {
        let mut hosts = self.hosts();
        if let Some(host) = hosts.iter().find(|h| h.id == id) {
            let _ = self.secrets.delete(&host.token_ref);
        }
        hosts.retain(|h| h.id != id);
        self.store.save(&hosts)
    }

    /// Health check; records the remote version/kernels and `last_seen`.
    #[instrument(skip(self), name = "remote.health")]
    pub fn health(&self, id: &str) -> Result<RemoteHealth> {
        let (mut hosts, mut host) = self.host(id)?;
        let token = self.token(&host)?;
        let health = self.client.health(&host.address, &token)?;
        host.last_seen = Some(now_ms());
        host.remote_version.clone_from(&health.version);
        host.kernels.clone_from(&health.kernels);
        hosts.retain(|h| h.id != id);
        hosts.push(host);
        self.store.save(&hosts)?;
        Ok(health)
    }

    /// Sessions persisted on the remote machine for one kernel.
    #[instrument(skip(self), name = "remote.sessions")]
    pub fn sessions(
        &self,
        id: &str,
        kernel: &str,
        cwd: Option<&str>,
    ) -> Result<Vec<RemoteSession>> {
        let (_, host) = self.host(id)?;
        let token = self.token(&host)?;
        self.client.sessions(&host.address, &token, kernel, cwd)
    }

    /// Sends one prompt to a remote kernel and returns its answer.
    /// **Blocking** for the whole remote turn: callers stay off the UI thread.
    #[instrument(skip(self, prompt), name = "remote.prompt")]
    pub fn prompt(&self, id: &str, kernel: &str, cwd: &str, prompt: &str) -> Result<RemoteReply> {
        let (_, host) = self.host(id)?;
        let token = self.token(&host)?;
        self.client
            .prompt(&host.address, &token, kernel, cwd, prompt)
    }

    /// Sends one prompt and reports incremental text through `on_delta`
    /// (streaming). **Blocking** for the whole remote turn.
    #[instrument(skip(self, prompt, on_delta), name = "remote.prompt_stream")]
    pub fn prompt_stream(
        &self,
        id: &str,
        kernel: &str,
        cwd: &str,
        prompt: &str,
        on_delta: &(dyn Fn(&str) + Send),
    ) -> Result<RemoteReply> {
        let (_, host) = self.host(id)?;
        let token = self.token(&host)?;
        self.client
            .prompt_stream(&host.address, &token, kernel, cwd, prompt, on_delta)
    }

    /// Lists a directory on the remote machine (远端文件).
    #[instrument(skip(self), name = "remote.list_dir")]
    pub fn list_dir(&self, id: &str, dir: &str) -> Result<Vec<RemoteEntry>> {
        let (_, host) = self.host(id)?;
        let token = self.token(&host)?;
        self.client.list_dir(&host.address, &token, dir)
    }

    /// Reads a text file on the remote machine.
    #[instrument(skip(self), name = "remote.read_file")]
    pub fn read_file(&self, id: &str, path: &str) -> Result<String> {
        let (_, host) = self.host(id)?;
        let token = self.token(&host)?;
        self.client.read_file(&host.address, &token, path)
    }

    /// Writes a text file on the remote machine; returns the byte count.
    #[instrument(skip(self, text), name = "remote.write_file")]
    pub fn write_file(&self, id: &str, path: &str, text: &str) -> Result<u64> {
        let (_, host) = self.host(id)?;
        let token = self.token(&host)?;
        self.client.write_file(&host.address, &token, path, text)
    }

    /// Downloads a file's raw bytes from the remote machine (binary files).
    #[instrument(skip(self), name = "remote.read_blob")]
    pub fn read_blob(&self, id: &str, path: &str) -> Result<Vec<u8>> {
        let (_, host) = self.host(id)?;
        let token = self.token(&host)?;
        self.client.read_blob(&host.address, &token, path)
    }

    /// Uploads raw bytes to the remote machine; returns the byte count.
    #[instrument(skip(self, bytes), name = "remote.write_blob")]
    pub fn write_blob(&self, id: &str, path: &str, bytes: &[u8]) -> Result<u64> {
        let (_, host) = self.host(id)?;
        let token = self.token(&host)?;
        self.client.write_blob(&host.address, &token, path, bytes)
    }

    /// The stored pairing token of a host (keyring read).
    fn token(&self, host: &RemoteHost) -> Result<String> {
        self.secrets
            .get(&host.token_ref)?
            .ok_or_else(|| Error::Storage(format!("配对令牌已丢失：{}", host.name)))
    }

    /// Finds a host by id, returning the full list and a copy of the host.
    fn host(&self, id: &str) -> Result<(Vec<RemoteHost>, RemoteHost)> {
        let hosts = self.hosts();
        let host = hosts
            .iter()
            .find(|h| h.id == id)
            .cloned()
            .ok_or_else(|| Error::Storage(format!("未知的远程主机：{id}")))?;
        Ok((hosts, host))
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    const TOKEN: &str = "0123456789abcdef0123456789abcdef";

    #[derive(Default)]
    struct MemoryHosts(Mutex<Vec<RemoteHost>>);

    impl RemoteHostStore for MemoryHosts {
        fn load(&self) -> Result<Vec<RemoteHost>> {
            Ok(self.0.lock().expect("hosts").clone())
        }
        fn save(&self, hosts: &[RemoteHost]) -> Result<()> {
            *self.0.lock().expect("hosts") = hosts.to_vec();
            Ok(())
        }
    }

    #[derive(Default)]
    struct MemorySecrets(Mutex<std::collections::BTreeMap<String, String>>);

    impl SecretStore for MemorySecrets {
        fn get(&self, key_ref: &str) -> Result<Option<String>> {
            Ok(self.0.lock().expect("secrets").get(key_ref).cloned())
        }
        fn set(&self, key_ref: &str, secret: &str) -> Result<()> {
            self.0
                .lock()
                .expect("secrets")
                .insert(key_ref.to_owned(), secret.to_owned());
            Ok(())
        }
        fn delete(&self, key_ref: &str) -> Result<()> {
            self.0.lock().expect("secrets").remove(key_ref);
            Ok(())
        }
    }

    struct FakeClient {
        expect_token: String,
    }

    impl FakeClient {
        fn check(&self, token: &str) -> Result<()> {
            if token == self.expect_token {
                Ok(())
            } else {
                Err(Error::Storage("unauthorized".into()))
            }
        }
    }

    impl RemoteClient for FakeClient {
        fn health(&self, _address: &str, token: &str) -> Result<RemoteHealth> {
            self.check(token)?;
            Ok(RemoteHealth {
                version: "0.1.0".into(),
                platform: "linux/x86_64".into(),
                kernels: vec!["pi".into()],
            })
        }
        fn pair(&self, _address: &str, token: &str, _name: &str) -> Result<String> {
            self.check(token)?;
            Ok("buildbox".into())
        }
        fn sessions(
            &self,
            _address: &str,
            token: &str,
            _kernel: &str,
            _cwd: Option<&str>,
        ) -> Result<Vec<RemoteSession>> {
            self.check(token)?;
            Ok(vec![RemoteSession {
                id: "s1".into(),
                title: "remote work".into(),
                started_at: "2026-12-28T10:00:00".into(),
            }])
        }
        fn prompt(
            &self,
            _address: &str,
            token: &str,
            _kernel: &str,
            _cwd: &str,
            prompt: &str,
        ) -> Result<RemoteReply> {
            self.check(token)?;
            Ok(RemoteReply {
                session_id: "s1".into(),
                output: format!("remote: {prompt}"),
            })
        }
    }

    fn service() -> RemoteService {
        RemoteService::new(
            Arc::new(MemoryHosts::default()),
            Arc::new(MemorySecrets::default()),
            Arc::new(FakeClient {
                expect_token: TOKEN.into(),
            }),
        )
    }

    #[test]
    fn pairing_stores_the_host_and_keeps_the_token_out_of_the_record() {
        let service = service();
        let host = service
            .pair("Build Box", "http://box.local:7788/", TOKEN)
            .expect("pair");
        assert_eq!(host.id, "buildbox");
        assert_eq!(host.address, "http://box.local:7788");
        assert_eq!(host.token_ref, "ah/remote/buildbox");
        assert_eq!(service.hosts().len(), 1);
        // The token lives in the keyring, not in the host record.
        assert!(!format!("{host:?}").contains(TOKEN));
        // Health works through the stored token and updates the record.
        let health = service.health(&host.id).expect("health");
        assert_eq!(health.kernels, vec!["pi".to_owned()]);
        let updated = service.hosts().remove(0);
        assert_eq!(updated.remote_version, "0.1.0");
        assert!(updated.last_seen.is_some());
        // Removing the host drops the token too.
        service.remove(&host.id).expect("remove");
        assert_eq!(service.hosts().len(), 0);
        assert!(service.health(&host.id).is_err());
    }

    #[test]
    fn a_wrong_token_never_creates_a_host() {
        let service = service();
        assert!(
            service
                .pair("Box", "http://box.local:7788", "wrong-token-0123456789")
                .is_err()
        );
        assert_eq!(service.hosts().len(), 0);
    }

    #[test]
    fn invalid_inputs_are_rejected_before_any_network_call() {
        let service = service();
        assert!(service.pair("", "http://box.local:7788", TOKEN).is_err());
        assert!(service.pair("Box", "box.local:7788", TOKEN).is_err());
        assert!(
            service
                .pair("Box", "http://box.local:7788", "short")
                .is_err()
        );
        assert_eq!(service.hosts().len(), 0);
    }

    #[test]
    fn remote_sessions_and_prompts_use_the_stored_token() {
        let service = service();
        let host = service
            .pair("Box", "http://box.local:7788", TOKEN)
            .expect("pair");
        let sessions = service.sessions(&host.id, "pi", None).expect("sessions");
        assert_eq!(sessions[0].title, "remote work");
        let reply = service
            .prompt(&host.id, "pi", "/tmp/project", "hello")
            .expect("prompt");
        assert_eq!(reply.output, "remote: hello");
    }
}
