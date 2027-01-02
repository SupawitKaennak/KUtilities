fn target(provider: &str) -> Result<String, String> {
    if ![
        "openai",
        "gemini",
        "openrouter",
        "ocr_openai",
        "ocr_gemini",
        "ocr_openrouter",
        "ocr_groq",
        "ocr_custom",
    ]
    .contains(&provider)
    {
        return Err("Unknown AI provider".into());
    }
    Ok(format!("KUtilities/AI/{provider}"))
}

#[cfg(windows)]
fn load_target(target_name: &str) -> Result<Option<String>, String> {
    use windows_sys::Win32::{
        Foundation::{ERROR_NOT_FOUND, GetLastError},
        Security::Credentials::{CRED_TYPE_GENERIC, CREDENTIALW, CredFree, CredReadW},
    };
    let name: Vec<u16> = target_name.encode_utf16().chain(Some(0)).collect();
    let mut ptr: *mut CREDENTIALW = std::ptr::null_mut();
    if unsafe { CredReadW(name.as_ptr(), CRED_TYPE_GENERIC, 0, &mut ptr) } == 0 {
        return if unsafe { GetLastError() } == ERROR_NOT_FOUND {
            Ok(None)
        } else {
            Err("Cannot read API key from Windows Credential Manager".into())
        };
    }
    let result = unsafe {
        let cred = &*ptr;
        if cred.CredentialBlobSize > 2560 || cred.CredentialBlob.is_null() {
            Err("Invalid stored API key".into())
        } else {
            String::from_utf8(
                std::slice::from_raw_parts(cred.CredentialBlob, cred.CredentialBlobSize as usize)
                    .to_vec(),
            )
            .map(Some)
            .map_err(|_| "Invalid stored API key".into())
        }
    };
    unsafe { CredFree(ptr.cast()) };
    result
}
#[cfg(windows)]
fn save_target(target_name: &str, key: &str) -> Result<(), String> {
    use windows_sys::Win32::{
        Foundation::{ERROR_NOT_FOUND, GetLastError},
        Security::Credentials::{
            CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredWriteW,
        },
    };
    let mut name: Vec<u16> = target_name.encode_utf16().chain(Some(0)).collect();
    if key.is_empty() {
        if unsafe { CredDeleteW(name.as_ptr(), CRED_TYPE_GENERIC, 0) } == 0
            && unsafe { GetLastError() } != ERROR_NOT_FOUND
        {
            return Err("Cannot remove API key from Windows Credential Manager".into());
        }
        return Ok(());
    }
    if key.len() > 2560 || key.chars().any(char::is_control) {
        return Err("Invalid API key".into());
    }
    let mut user: Vec<u16> = "KUtilities".encode_utf16().chain(Some(0)).collect();
    let mut cred = CREDENTIALW::default();
    cred.Type = CRED_TYPE_GENERIC;
    cred.TargetName = name.as_mut_ptr();
    cred.UserName = user.as_mut_ptr();
    cred.CredentialBlobSize = key.len() as u32;
    cred.CredentialBlob = key.as_ptr() as *mut u8;
    cred.Persist = CRED_PERSIST_LOCAL_MACHINE;
    if unsafe { CredWriteW(&cred, 0) } == 0 {
        return Err(format!(
            "Cannot save API key in Windows Credential Manager: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}
#[cfg(windows)]
pub fn ai_key_load(provider: String) -> Result<Option<String>, String> {
    load_target(&target(&provider)?)
}
#[cfg(windows)]
pub fn ai_key_save(provider: String, key: String) -> Result<(), String> {
    save_target(&target(&provider)?, &key)
}
#[cfg(not(windows))]
pub fn ai_key_load(provider: String) -> Result<Option<String>, String> {
    target(&provider)?;
    Err("Windows Credential Manager is unavailable".into())
}
#[cfg(not(windows))]
pub fn ai_key_save(provider: String, _key: String) -> Result<(), String> {
    target(&provider)?;
    Err("Windows Credential Manager is unavailable".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_known_providers_have_credential_targets() {
        assert_ne!(target("openai").unwrap(), target("gemini").unwrap());
        assert!(target("../bad").is_err());
    }
    #[cfg(windows)]
    #[test]
    fn credential_round_trip_and_removal() {
        let id = format!(
            "KUtilities/Test/{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        struct Cleanup(String);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = save_target(&self.0, "");
            }
        }
        let _cleanup = Cleanup(id.clone());
        save_target(&id, "test-key-123").unwrap();
        assert_eq!(load_target(&id).unwrap().as_deref(), Some("test-key-123"));
        save_target(&id, "").unwrap();
        assert_eq!(load_target(&id).unwrap(), None);
    }
}
