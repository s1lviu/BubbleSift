use crate::{
    Library,
    store::{Message, uuid},
};
use anyhow::{Context, Result, ensure};
#[cfg(feature = "desktop")]
use std::collections::HashSet;
use std::process::{Child, Command, Stdio};

#[derive(Default)]
pub struct Helper(Option<Child>);

pub fn link(m: &Message) -> Result<String> {
    ensure!(uuid(&m.guid), "Invalid message identifier");
    Ok(format!("sms://open?message-guid={}", m.guid))
}

#[cfg(feature = "desktop")]
pub(crate) fn group<'a>(lib: &'a Library, selected: &HashSet<i64>) -> Result<Vec<&'a Message>> {
    use chrono::Timelike;
    let mut items: Vec<_> = lib
        .messages
        .iter()
        .filter(|m| selected.contains(&m.id))
        .collect();
    ensure!(
        items.len() >= 2 && items.len() == selected.len(),
        "Select at least two active messages."
    );
    items.sort_by_key(|m| (m.when, m.id));
    let first = items[0];
    ensure!(
        items.iter().all(|m| m.chat == first.chat),
        "Select messages from one chat at a time."
    );
    ensure!(
        items.iter().all(|m| uuid(&m.guid)),
        "Invalid message identifier."
    );
    // Messages exposes the side and minute of a visible bubble, not its database ID.
    let current = lib.db.read(None)?;
    let mut checked: Vec<_> = current
        .iter()
        .filter(|m| selected.contains(&m.id))
        .collect();
    checked.sort_by_key(|m| (m.when, m.id));
    ensure!(
        items == checked,
        "Selection changed. Refresh and check your selection again."
    );
    let key = |m: &Message| (m.sent, m.when.date(), m.when.hour(), m.when.minute());
    let slots: HashSet<_> = items.iter().map(|m| key(m)).collect();
    ensure!(
        !current
            .iter()
            .any(|m| m.chat == first.chat && !selected.contains(&m.id) && slots.contains(&key(m))),
        "Another message in this chat has the same minute and direction. Review that message separately."
    );
    Ok(items)
}

pub fn check_access(open_settings: bool) -> Result<bool> {
    let path = std::env::current_exe()?.with_file_name("bubblesift-ax");
    let result = Command::new(path)
        .arg(if open_settings {
            "--open-settings"
        } else {
            "--check-access"
        })
        .output()
        .context("UI Assist requires the bubblesift-ax helper bundled with BubbleSift.app.")?;
    let status = result.status;
    ensure!(
        status.code() != Some(7),
        "Cannot open System Settings. Open Privacy & Security manually."
    );
    ensure!(
        status.code() != Some(3),
        "{}",
        String::from_utf8_lossy(&result.stdout).trim()
    );
    ensure!(
        status.success(),
        "Cannot check Accessibility access. Use manual review."
    );
    Ok(result.stdout == b"group-clicks\n")
}

impl Helper {
    pub fn stop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    fn jump(&mut self, m: &Message, assist: bool) -> Result<()> {
        let url = link(m)?;
        ensure!(cfg!(target_os = "macos"), "Opening a bubble requires macOS");
        // Opening a conversation can mark it read. Check the helper first.
        if assist {
            check_access(false)?;
        }
        // Only a validated UUID is passed to the OS, without a shell.
        ensure!(
            Command::new("/usr/bin/open")
                .args(["-b", "com.apple.MobileSMS", &url])
                .status()?
                .success(),
            "Messages could not open this link"
        );
        Ok(())
    }

    #[cfg(feature = "desktop")]
    pub fn request_clicks(&mut self) -> Result<()> {
        self.stop();
        self.0 = Some(
            Command::new(std::env::current_exe()?.with_file_name("bubblesift-ax"))
                .arg("--request-clicks")
                .spawn()
                .context("Could not open the macOS permission prompt.")?,
        );
        Ok(())
    }

    #[cfg(feature = "desktop")]
    pub fn select_group(&mut self, lib: &Library, selected: &HashSet<i64>) -> Result<()> {
        self.stop();
        let items = group(lib, selected)?;
        self.jump(items[items.len() / 2], true)?;
        let helper = std::env::current_exe()?.with_file_name("bubblesift-ax");
        self.0 = Some(
            Command::new(helper)
                .arg("--select-group")
                .args(items.iter().map(|m| {
                    format!(
                        "{}{}",
                        if m.sent { 'S' } else { 'R' },
                        m.when.format("%H:%M")
                    )
                }))
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .spawn()
                .context("Could not start group selection. No deletion requested.")?,
        );
        Ok(())
    }

    pub fn open(&mut self, lib: &Library, m: &Message, assist: bool) -> Result<()> {
        self.stop();
        ensure!(
            lib.db.current(m)?,
            "Message changed or no longer active. Refresh and review again."
        );
        self.jump(m, assist)?;
        if assist {
            let helper = std::env::current_exe()?.with_file_name("bubblesift-ax");
            let mut child = Command::new(&helper)
                .args([
                    "--pick",
                    m.direction(),
                    &m.when.format("%Y-%m-%d %H:%M").to_string(),
                ])
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .spawn()
                .context(
                    "Message opened. Install the bundled bubblesift-ax helper to use Assist.",
                )?;
            // Keep the pipe open only for this review. A parent exit disarms the helper.
            if let Some(status) = child.try_wait()? {
                ensure!(status.success(), "Could not arm Assist")
            } else {
                self.0 = Some(child)
            }
        }
        Ok(())
    }

    #[cfg(feature = "desktop")]
    pub fn poll(&mut self) -> Option<&'static str> {
        let status = self.0.as_mut()?.try_wait().ok()??;
        self.0 = None;
        Some(match status.code() {
            Some(0) => "Request sent to Messages. Check the result in Messages.",
            Some(3) => "UI Assist needs permission to control Messages. Manual review still works.",
            Some(4) => "Assist expired or was cancelled. No request sent.",
            Some(5) => "Could not verify one matching message. Review it manually in Messages.",
            _ => "Assist unavailable. Check Messages before trying again.",
        })
    }
}
impl Drop for Helper {
    fn drop(&mut self) {
        self.stop();
    }
}
