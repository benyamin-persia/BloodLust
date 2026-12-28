//! One data folder is for one BloodLust: two cores in it would write over each other.

use std::fs::{self, File, TryLockError};
use std::io;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use super::Client;

const LOCK: &str = "lock";
/// One that starts needs a moment until it answers, and one that ends until it is gone.
const PATIENCE: Duration = Duration::from_secs(12);

/// The folder is ours until this is dropped, and the system takes care of that if we crash.
#[derive(Debug)]
pub struct Hold {
    _file: Option<File>,
}

#[derive(Debug)]
pub enum Claim {
    First(Hold),
    /// Another one runs, and this is how to talk to it.
    Second(Client),
    /// Another one has the folder and says nothing.
    Stuck,
}

/// Takes the data folder for this program, or finds the one that has it.
pub fn claim(data_dir: &Path) -> Claim {
    claim_within(data_dir, PATIENCE)
}

fn claim_within(data_dir: &Path, patience: Duration) -> Claim {
    let until = Instant::now() + patience;
    // A folder that cannot be written to has nothing to lose, and the core says what is wrong.
    let _ = create_private(data_dir);
    let mut options = File::options();
    options.write(true).create(true).truncate(false);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let Ok(file) = options.open(data_dir.join(LOCK)) else {
        return Claim::First(Hold { _file: None });
    };
    loop {
        match file.try_lock() {
            Ok(()) => return Claim::First(Hold { _file: Some(file) }),
            // Some network disks have no locks. An app that does not start is worse.
            Err(TryLockError::Error(_)) => return Claim::First(Hold { _file: None }),
            Err(TryLockError::WouldBlock) => {}
        }
        if let Some(client) = Client::find(data_dir) {
            return Claim::Second(client);
        }
        if Instant::now() >= until {
            return Claim::Stuck;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

/// Makes the folder for nobody else to look into. One that is there already keeps its rights, since
/// people may have chosen it for more than BloodLust. The files inside are private by themselves.
fn create_private(folder: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(folder)
}
