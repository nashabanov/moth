use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

use super::invalid;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Address {
    Absent,
    Owned,
    Replaced,
}

fn reconcile(
    count: u8,
    mut observe: impl FnMut(u8) -> io::Result<Address>,
    mut remove: impl FnMut(u8) -> io::Result<()>,
) -> io::Result<()> {
    for slot in (0..count).rev() {
        if observe(slot)? == Address::Owned {
            remove(slot)?;
        }
    }
    Ok(())
}

unsafe extern "C" {
    fn moth_trial_index_present(index: i32) -> i32;
    fn moth_trial_route(index: i32) -> i32;
    fn moth_trial_address(index: i32, slot: i32, operation: i32) -> i32;
}

fn live_route(index: i32) -> io::Result<Address> {
    // SAFETY: the C query accepts a scalar index and bounds its routing table snapshot.
    match unsafe { moth_trial_route(index) } {
        0 => Ok(Address::Absent),
        1 => Ok(Address::Owned),
        2 => Ok(Address::Replaced),
        _ => Err(invalid()),
    }
}

fn effect(index: i32, slot: u8, operation: i32) -> io::Result<i32> {
    // SAFETY: the C adapter takes only scalars and validates the index and slot.
    // The session or recovery caller keeps the indexed utun alive with its FD.
    let result = unsafe { moth_trial_address(index, slot.into(), operation) };
    (result >= 0).then_some(result).ok_or_else(invalid)
}

fn observe(index: i32, slot: u8) -> io::Result<Address> {
    match effect(index, slot, 0)? {
        0 => Ok(Address::Absent),
        1 => Ok(Address::Owned),
        2 => Ok(Address::Replaced),
        _ => Err(invalid()),
    }
}

pub(super) struct Lease {
    pub generation: [u8; 16],
    pub interface: i32,
    pub count: u8,
}

impl Lease {
    pub fn load(journal: &Journal) -> io::Result<Self> {
        let mut file = File::options()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(journal.directory.join("intent"))?;
        let m = journal_file(&file, &journal.directory)?;
        if m.len() != 21 {
            return Err(invalid());
        }
        let mut bytes = [0; 21];
        file.read_exact(&mut bytes)?;
        if bytes[20] > 2 {
            return Err(invalid());
        }
        Ok(Self {
            generation: bytes[..16].try_into().map_err(|_| invalid())?,
            interface: i32::from_be_bytes(bytes[16..20].try_into().map_err(|_| invalid())?),
            count: bytes[20],
        })
    }
}

fn journal_file(file: &File, directory: &Path) -> io::Result<fs::Metadata> {
    let m = file.metadata()?;
    if !m.is_file()
        || m.nlink() != 1
        || m.uid() != directory.symlink_metadata()?.uid()
        || m.mode() & 0o077 != 0
    {
        return Err(invalid());
    }
    super::install::protected_acl(file)?;
    Ok(m)
}

pub(super) struct Journal {
    directory: PathBuf,
    _lock: File,
}

impl Journal {
    pub fn open() -> io::Result<Self> {
        let directory = Path::new("/private/var/run/moth-single-route-trial");
        match DirBuilder::new().mode(0o700).create(directory) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            result => result?,
        }
        let metadata = directory.symlink_metadata()?;
        if !metadata.is_dir() || metadata.uid() != 0 || metadata.mode() & 0o777 != 0o700 {
            return Err(invalid());
        }
        Self::lock(directory)
    }

    pub(super) fn lock(directory: &Path) -> io::Result<Self> {
        let lock = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(directory.join("lock"))?;
        journal_file(&lock, directory)?;
        lock.try_lock()
            .map_err(|_| io::Error::other("another tunnel helper owns the journal"))?;
        Ok(Self {
            directory: directory.into(),
            _lock: lock,
        })
    }

    fn save(&self, lease: &Lease) -> io::Result<()> {
        let next = self.directory.join("pending");
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&next)?;
        journal_file(&file, &self.directory)?;
        file.set_len(0)?;
        file.write_all(&lease.generation)?;
        file.write_all(&lease.interface.to_be_bytes())?;
        file.write_all(&[lease.count])?;
        file.sync_all()?;
        fs::rename(next, self.directory.join("intent"))?;
        File::open(&self.directory)?.sync_all()
    }

    pub fn begin(&self, interface: i32) -> io::Result<Lease> {
        if self.directory.join("intent").try_exists()? {
            return Err(invalid());
        }
        let mut generation = [0; 16];
        File::open("/dev/urandom")?.read_exact(&mut generation)?;
        let lease = Lease {
            interface,
            generation,
            count: 0,
        };
        self.save(&lease)?;
        Ok(lease)
    }

    pub fn acquire(&self, lease: &mut Lease, slot: u8) -> io::Result<()> {
        if observe(lease.interface, slot)? != Address::Absent
            || (slot == 1 && live_route(lease.interface)? != Address::Absent)
        {
            return Err(invalid());
        }
        lease.count = slot + 1;
        self.save(lease)?;
        effect(lease.interface, slot, 1)?;
        if observe(lease.interface, slot)? != Address::Owned
            || (slot == 1 && live_route(lease.interface)? != Address::Owned)
        {
            return Err(invalid());
        }
        Ok(())
    }

    pub fn recover_without_fd(&self) -> io::Result<()> {
        self.retire_orphan(|index| {
            // SAFETY: this read-only inventory accepts a positive scalar index.
            match unsafe { moth_trial_index_present(index) } {
                0 => Ok(live_route(index)? != Address::Owned),
                1 => Ok(false),
                _ => Err(invalid()),
            }
        })
    }

    fn retire_orphan(&self, released: impl FnOnce(i32) -> io::Result<bool>) -> io::Result<()> {
        let lease = match Lease::load(self) {
            Ok(lease) => lease,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error),
        };
        // Without the connected FD even a matching interface index may have
        // been recycled. Never modify the network from journal identity alone.
        if lease.interface <= 0 || !released(lease.interface)? {
            return Err(invalid());
        }
        self.clear_intent()
    }

    fn clear_intent(&self) -> io::Result<()> {
        fs::remove_file(self.directory.join("intent"))?;
        File::open(&self.directory)?.sync_all()
    }

    pub fn release(&self, lease: Lease) -> io::Result<()> {
        let before = if lease.count == 2 {
            Some(live_route(lease.interface)?)
        } else {
            None
        };
        reconcile(
            lease.count,
            |s| observe(lease.interface, s),
            |s| {
                effect(lease.interface, s, 2)?;
                if observe(lease.interface, s)? == Address::Owned {
                    return Err(invalid());
                }
                Ok(())
            },
        )?;
        if let Some(previous) = before {
            let after = live_route(lease.interface)?;
            if after == Address::Owned
                || (previous == Address::Replaced && after == Address::Absent)
            {
                return Err(invalid());
            }
        }
        self.clear_intent()
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn successor_reads_durable_intent_and_refuses_a_second_generation() {
        let dir = tempfile::tempdir().unwrap();
        let writer = Journal::lock(dir.path()).unwrap();
        let mut lease = writer.begin(42).unwrap();
        let generation = lease.generation;
        assert!(Journal::lock(dir.path()).is_err());
        lease.count = 2;
        writer.save(&lease).unwrap();
        drop(writer);
        let successor = Journal::lock(dir.path()).unwrap();
        assert!(successor.begin(99).is_err());
        let recovered = Lease::load(&successor).unwrap();
        assert_eq!(
            (recovered.generation, recovered.interface, recovered.count),
            (generation, 42, 2)
        );
    }

    #[test]
    fn successor_releases_only_recorded_matching_addresses_in_reverse_order() {
        let mut removed = Vec::new();
        reconcile(
            2,
            |slot| {
                Ok(if slot == 1 {
                    Address::Owned
                } else {
                    Address::Absent
                })
            },
            |slot| {
                removed.push(slot);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(removed, [1]);
        removed.clear();
        reconcile(
            1,
            |_| Ok(Address::Owned),
            |slot| {
                removed.push(slot);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(removed, [0]);
    }

    #[test]
    fn orphan_recovery_requires_positive_evidence_and_can_be_repeated() {
        let dir = tempfile::tempdir().unwrap();
        let writer = Journal::lock(dir.path()).unwrap();
        let lease = writer.begin(42).unwrap();
        drop(writer);
        let successor = Journal::lock(dir.path()).unwrap();
        for observation in [Ok(false), Err(invalid())] {
            assert!(successor.retire_orphan(|_| observation).is_err());
            assert_eq!(
                Lease::load(&successor).unwrap().generation,
                lease.generation
            );
        }
        successor.retire_orphan(|index| Ok(index == 42)).unwrap();
        successor
            .retire_orphan(|_| panic!("already drained"))
            .unwrap();
        successor.begin(99).unwrap();
    }

    #[test]
    fn changed_address_is_preserved() {
        reconcile(
            2,
            |_| Ok(Address::Replaced),
            |_| panic!("removed third-party address"),
        )
        .unwrap();
    }
    #[test]
    fn substituted_journal_files_are_rejected() {
        use std::os::unix::fs::symlink;
        let temp = tempfile::tempdir().unwrap();
        let other = temp.path().join("unrelated");
        fs::write(&other, [0; 21]).unwrap();
        symlink(&other, temp.path().join("lock")).unwrap();
        assert!(Journal::lock(temp.path()).is_err());
        fs::remove_file(temp.path().join("lock")).unwrap();
        let journal = Journal::lock(temp.path()).unwrap();
        symlink(&other, temp.path().join("intent")).unwrap();
        assert!(Lease::load(&journal).is_err());
        assert_eq!(fs::read(other).unwrap(), [0; 21]);
    }
}
