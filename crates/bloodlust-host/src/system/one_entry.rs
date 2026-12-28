//! All passwords in one entry of the keychain. macOS gives an entry to the program that wrote it,
//! and asks the person about every other program. Without a certificate each version of BloodLust is
//! another program, so after an update there would be a question for each password.
//!
//! The entry is named after the version that wrote it. A new version reads the old entry, for which
//! the person is asked once, writes its own, and only then deletes the old one: there is no moment
//! without the passwords. Nothing is written before the old entry was read.

use std::collections::BTreeMap;
#[cfg(target_os = "macos")]
use std::path::Path;

use bloodlust_link::protocol::TroubleKind;
use rune::credentials::CredentialError;

use super::keyring::{Shelf, refused};
use crate::trouble::{Result, trouble};

type Passwords = BTreeMap<String, String>;
type Answer<T> = std::result::Result<T, CredentialError>;

/// The entries for one data folder, each with the version that wrote it.
pub(crate) trait Entries {
    fn of(&self, version: &str) -> Answer<Option<Vec<u8>>>;
    /// Whichever there is, with its version.
    fn any(&self) -> Answer<Option<(String, Vec<u8>)>>;
    fn write(&self, version: &str, bytes: &[u8]) -> Answer<()>;
    fn delete(&self, version: &str) -> Answer<()>;
}

impl Entries for Shelf {
    fn of(&self, version: &str) -> Answer<Option<Vec<u8>>> {
        let found = self.keyring.read_account(&self.name, version)?;
        Ok(found.map(|found| found.secret().to_vec()))
    }

    fn any(&self) -> Answer<Option<(String, Vec<u8>)>> {
        let found = self.keyring.read(&self.name)?;
        Ok(found.map(|found| (found.account().to_owned(), found.secret().to_vec())))
    }

    fn write(&self, version: &str, bytes: &[u8]) -> Answer<()> {
        self.keyring.write_account(&self.name, version, bytes)
    }

    fn delete(&self, version: &str) -> Answer<()> {
        self.keyring.delete_account(&self.name, version).map(drop)
    }
}

pub(crate) struct OneEntry<E> {
    entries: E,
    version: &'static str,
    /// What came of asking the keychain, which happens at the first need.
    known: Option<Result<Passwords>>,
}

#[cfg(target_os = "macos")]
impl OneEntry<Shelf> {
    pub(crate) fn open(data: &Path) -> Self {
        let shelf = Shelf::of(data, rune::credentials::Credentials::system());
        Self::new(shelf, env!("CARGO_PKG_VERSION"))
    }
}

impl<E: Entries> OneEntry<E> {
    fn new(entries: E, version: &'static str) -> Self {
        Self {
            entries,
            version,
            known: None,
        }
    }

    /// Without a secret the password is forgotten. After a refusal the person is asked once more,
    /// but only for a password that was just entered.
    pub(crate) fn keep(&mut self, name: &str, secret: &str) -> Result<()> {
        if !secret.is_empty() && matches!(self.known, Some(Err(_))) {
            self.known = None;
        }
        let mut passwords = self.passwords()?.clone();
        if secret.is_empty() {
            passwords.remove(name);
        } else {
            passwords.insert(name.to_owned(), secret.to_owned());
        }
        if passwords.is_empty() {
            self.entries.delete(self.version).map_err(refused)?;
        } else {
            write(&self.entries, self.version, &passwords)?;
        }
        self.known = Some(Ok(passwords));
        Ok(())
    }

    /// Empty when there is none.
    pub(crate) fn recall(&mut self, name: &str) -> Result<String> {
        Ok(self.passwords()?.get(name).cloned().unwrap_or_default())
    }

    fn passwords(&mut self) -> Result<&Passwords> {
        self.known
            .get_or_insert_with(|| read(&self.entries, self.version))
            .as_ref()
            .map_err(Clone::clone)
    }
}

fn read(entries: &impl Entries, version: &str) -> Result<Passwords> {
    if let Some(bytes) = entries.of(version).map_err(refused)? {
        return parse(&bytes);
    }
    let Some((old, bytes)) = entries.any().map_err(refused)? else {
        return Ok(Passwords::new());
    };
    let passwords = parse(&bytes)?;
    // When that fails, the old entry stays the only one, and the next start asks again. The
    // passwords are known all the same.
    if write(entries, version, &passwords).is_ok() && entries.delete(&old).is_err() {
        let _ = entries.delete(version);
    }
    Ok(passwords)
}

fn write(entries: &impl Entries, version: &str, passwords: &Passwords) -> Result<()> {
    let bytes =
        serde_json::to_vec(passwords).map_err(|error| trouble(TroubleKind::Unable, error))?;
    entries.write(version, &bytes).map_err(refused)
}

/// What somebody else wrote under our name is not overwritten.
fn parse(bytes: &[u8]) -> Result<Passwords> {
    serde_json::from_slice(bytes).map_err(|_| {
        let why = "the entry of BloodLust in the keychain holds something else";
        trouble(TroubleKind::Unable, why)
    })
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use rune::credentials::Credentials;

    use super::*;

    /// A keychain as macOS has it. The program that wrote an entry reads it freely.
    #[derive(Default)]
    struct Chain {
        /// The version in the name, the program that wrote it, and what is in it.
        entries: Vec<(String, u8, Vec<u8>)>,
        /// Which program looks at it now.
        program: u8,
        /// What the person says.
        allows: bool,
        asked: usize,
        writes: bool,
        deletes: bool,
    }

    impl Chain {
        fn give(&mut self, at: Option<usize>) -> Answer<Option<(String, Vec<u8>)>> {
            let Some((version, owner, bytes)) = at.map(|at| self.entries[at].clone()) else {
                return Ok(None);
            };
            if owner != self.program {
                self.asked += 1;
                if !self.allows {
                    return Err(CredentialError::Denied);
                }
            }
            Ok(Some((version, bytes)))
        }
    }

    impl Entries for &RefCell<Chain> {
        fn of(&self, version: &str) -> Answer<Option<Vec<u8>>> {
            let mut chain = self.borrow_mut();
            let at = chain.entries.iter().position(|entry| entry.0 == version);
            Ok(chain.give(at)?.map(|(_, bytes)| bytes))
        }

        fn any(&self) -> Answer<Option<(String, Vec<u8>)>> {
            let mut chain = self.borrow_mut();
            let at = (!chain.entries.is_empty()).then_some(0);
            chain.give(at)
        }

        fn write(&self, version: &str, bytes: &[u8]) -> Answer<()> {
            let mut chain = self.borrow_mut();
            if !chain.writes {
                return Err(CredentialError::Failed("write".into()));
            }
            let program = chain.program;
            match chain.entries.iter_mut().find(|entry| entry.0 == version) {
                Some(entry) => entry.2 = bytes.to_vec(),
                None => chain
                    .entries
                    .push((version.into(), program, bytes.to_vec())),
            }
            Ok(())
        }

        fn delete(&self, version: &str) -> Answer<()> {
            let mut chain = self.borrow_mut();
            let own = chain.program;
            // An entry of our own can always go.
            if chain
                .entries
                .iter()
                .any(|it| it.0 == version && it.1 != own)
                && !chain.deletes
            {
                return Err(CredentialError::Denied);
            }
            chain.entries.retain(|entry| entry.0 != version);
            Ok(())
        }
    }

    fn shelf() -> Shelf {
        Shelf {
            keyring: Credentials::memory(),
            name: "a".into(),
        }
    }

    fn chain() -> RefCell<Chain> {
        RefCell::new(Chain {
            program: 1,
            allows: true,
            writes: true,
            deletes: true,
            ..Chain::default()
        })
    }

    /// Version 1 has left two passwords, and version 2 starts.
    fn updated() -> RefCell<Chain> {
        let chain = chain();
        let mut first = OneEntry::new(&chain, "1");
        first.keep("proxy", "a").unwrap();
        first.keep("site/1", "b").unwrap();
        assert_eq!(chain.borrow().asked, 0);
        chain.borrow_mut().program = 2;
        chain
    }

    fn versions(chain: &RefCell<Chain>) -> Vec<String> {
        let chain = chain.borrow();
        chain.entries.iter().map(|entry| entry.0.clone()).collect()
    }

    #[test]
    fn passwords_stay_over_a_new_start_until_they_are_forgotten() {
        let shelf = shelf();
        let mut passwords = OneEntry::new(shelf.clone(), "1");
        assert_eq!(passwords.recall("proxy").unwrap(), "");
        passwords.keep("proxy", "geheim ☾").unwrap();
        passwords.keep("site/1", "b").unwrap();
        passwords.keep("site/1", "c").unwrap();

        let mut passwords = OneEntry::new(shelf.clone(), "1");
        assert_eq!(passwords.recall("proxy").unwrap(), "geheim ☾");
        assert_eq!(passwords.recall("site/1").unwrap(), "c");
        assert_eq!(passwords.recall("site/2").unwrap(), "");
        passwords.keep("proxy", "").unwrap();
        assert_eq!(passwords.recall("proxy").unwrap(), "");
        assert!(shelf.any().unwrap().is_some());
        passwords.keep("site/1", "").unwrap();
        // Nothing of ours is left behind.
        assert!(shelf.any().unwrap().is_none());
    }

    #[test]
    fn folders_do_not_share_their_passwords() {
        let one = shelf();
        let two = Shelf {
            name: "b".into(),
            ..one.clone()
        };
        let [mut one, mut two] = [one, two].map(|shelf| OneEntry::new(shelf, "1"));
        one.keep("site/1", "a").unwrap();
        assert_eq!(two.recall("site/1").unwrap(), "");
        two.keep("site/1", "b").unwrap();
        two.keep("site/1", "").unwrap();
        let mut one = OneEntry::new(one.entries, "1");
        assert_eq!(one.recall("site/1").unwrap(), "a");
    }

    #[test]
    fn after_an_update_the_person_is_asked_once_for_all_passwords() {
        let chain = updated();
        let mut second = OneEntry::new(&chain, "2");
        assert_eq!(second.recall("proxy").unwrap(), "a");
        assert_eq!(second.recall("site/1").unwrap(), "b");
        second.keep("site/2", "c").unwrap();
        assert_eq!(chain.borrow().asked, 1);
        assert_eq!(versions(&chain), ["2"]);
        // And after the next start not at all.
        let mut second = OneEntry::new(&chain, "2");
        assert_eq!(second.recall("site/1").unwrap(), "b");
        assert_eq!(second.recall("site/2").unwrap(), "c");
        assert_eq!(chain.borrow().asked, 1);
    }

    #[test]
    fn a_refusal_holds_until_a_password_is_entered_and_costs_none() {
        let chain = updated();
        chain.borrow_mut().allows = false;
        let mut second = OneEntry::new(&chain, "2");
        for name in ["proxy", "site/1"] {
            assert_eq!(second.recall(name).unwrap_err().kind, TroubleKind::Unable);
        }
        second.keep("site/1", "").unwrap_err();
        assert_eq!(chain.borrow().asked, 1);
        second.keep("site/2", "c").unwrap_err();
        assert_eq!(chain.borrow().asked, 2);
        assert_eq!(versions(&chain), ["1"]);

        chain.borrow_mut().allows = true;
        second.keep("site/2", "c").unwrap();
        for (name, secret) in [("proxy", "a"), ("site/1", "b"), ("site/2", "c")] {
            assert_eq!(second.recall(name).unwrap(), secret);
        }
    }

    #[test]
    fn an_update_that_the_keychain_does_not_let_through_leaves_the_old_entry() {
        type Fault = fn(&mut Chain);
        let faults: [Fault; 2] = [|chain| chain.writes = false, |chain| chain.deletes = false];
        for fault in faults {
            let chain = updated();
            fault(&mut chain.borrow_mut());
            let mut second = OneEntry::new(&chain, "2");
            assert_eq!(second.recall("site/1").unwrap(), "b");
            assert_eq!(versions(&chain), ["1"]);
        }
    }

    #[test]
    fn what_somebody_else_wrote_stays() {
        for version in ["0", "1"] {
            let shelf = shelf();
            shelf.write(version, b"theirs").unwrap();
            let mut passwords = OneEntry::new(shelf.clone(), "1");
            passwords.recall("proxy").unwrap_err();
            passwords.keep("proxy", "a").unwrap_err();
            let there = shelf.any().unwrap().unwrap();
            assert_eq!(there, (version.to_owned(), b"theirs".to_vec()));
        }
    }

    #[test]
    fn a_password_that_could_not_be_written_is_not_said_to_be_kept() {
        let chain = chain();
        chain.borrow_mut().writes = false;
        let mut passwords = OneEntry::new(&chain, "1");
        passwords.keep("proxy", "a").unwrap_err();
        assert_eq!(passwords.recall("proxy").unwrap(), "");
    }
}
