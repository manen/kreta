mod content;

use anyhow::Context;
pub use content::*;
use kreta_rs::login::Credentials;
use safestore::{Db, DbBunch, Encrypted};
use sha2::{Digest, Sha256};

fn user_hash(credentials: &Credentials) -> Vec<u8> {
	let mut hasher = Sha256::new();
	hasher.update(credentials.username().as_bytes());
	hasher.update(credentials.passwd().as_bytes());
	hasher.update(credentials.inst_id().as_bytes());
	let hash = hasher.finalize().as_slice().to_owned();
	hash
}

pub struct Caches {
	bunch: DbBunch<Encrypted<CacheContent>>,
}
impl Caches {
	/// hardcoded path from cwd like the .k8 file
	pub async fn new() -> anyhow::Result<Self> {
		let cache_dir_path = std::env::current_dir()
			.with_context(|| "no current dir")?
			.join("timetable_user_cache");

		let bunch = DbBunch::new(&cache_dir_path).await.with_context(|| {
			format!(
				"failed to create DbBunch with dir path {}",
				cache_dir_path.display()
			)
		})?;

		Ok(Self { bunch })
	}

	pub async fn db_for_user(
		&self,
		credentials: &Credentials,
	) -> anyhow::Result<Db<Encrypted<CacheContent>>> {
		let user_hash = user_hash(&credentials);
		let db = self.bunch.db(&user_hash).await.with_context(|| {
			format!(
				"failed to open full year cache for user {} (user hash {user_hash:?})",
				credentials.username()
			)
		})?;

		Ok(db)
	}
}
