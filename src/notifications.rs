use crate::db::Account;

pub fn notify_start(account: &Account) {
    let _ = notify_rust::Notification::new()
        .summary("ZapZap")
        .body(&format!("Opened account {}", account.name))
        .show();
}
