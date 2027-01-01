/// Names that mean something on every computer or phone, whoever takes care of them there
const KNOWN: &str = " http https file ftp ftps sftp ssh telnet mailto tel sms smsto mms mmsto geo maps market intent android-app content data javascript vbscript about blob ws wss view-source chrome edge brave opera firefox res shell search ldap news nntp irc ircs git svn magnet ed2k bitcoin ethereum otpauth webcal calendar xmpp sip sips callto ms-settings tinydroid ";
/// A name that an app may have for itself
pub fn fit(s: &str) -> bool { (2..=100).contains(&s.len()) && s.as_bytes()[0].is_ascii_alphabetic() && s.bytes().all(|c| c.is_ascii_alphanumeric() || b"+-.".contains(&c)) && !KNOWN.contains(&format!(" {s} ")) && !s.starts_with("ms-") && !s.starts_with("microsoft") && !s.starts_with("windows") }
/// The name of an address that came from outside, if there is nothing in it that does not belong into one
pub fn name(u: &str) -> Option<String> {
    if u.len() > 8000 || !u.bytes().all(|c| c.is_ascii_graphic() && !b"\"<>\\".contains(&c)) { return None; }
    let s = u.split_once(':')?.0.to_lowercase();
    if fit(&s) { Some(s) } else { None }
}

#[cfg(test)]
mod tests {
    #[test]
    fn names() {
        assert_eq!(super::name("com.app.x:/oauth2redirect?code=a%20b&state=1").as_deref(), Some("com.app.x"));
        assert_eq!(super::name("App123://authorize#token").as_deref(), Some("app123"));
        for x in ["https://a.b/", "com.app:/a b", "com.app:/\"--data", "com.app", ":x", "1a:b", "ms-word:x", "com.app:/\n", "com.app:/ü"] { assert_eq!(super::name(x), None, "{x}"); }
        assert_eq!(super::name(&format!("com.app:{}", "a".repeat(8000))), None);
    }
}
