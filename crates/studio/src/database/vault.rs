use keyring::Entry;

const SERVICE: &str = "Sera Desktop";

fn entry(id: &str) -> Option<Entry> {
    Entry::new(SERVICE, id).ok()
}

pub fn read(id: &str) -> Option<String> {
    entry(id)?.get_password().ok()
}

pub fn write(id: &str, password: &str) -> Result<(), String> {
    entry(id)
        .ok_or_else(|| "the system keychain is not available".to_owned())?
        .set_password(password)
        .map_err(|e| e.to_string())
}

pub fn forget(id: &str) {
    if let Some(entry) = entry(id) {
        drop(entry.delete_credential());
    }
}
