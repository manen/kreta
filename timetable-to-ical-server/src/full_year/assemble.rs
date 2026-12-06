use absence_analyzer::retreive::last_september_first;
use anyhow::Context;
use calhelp::Calendar;
use chrono::NaiveDate;
use kreta_rs::login::Credentials;
use safestore::{Db, Encrypted};
use timetable_to_ical::Options;
use tokio::sync::Mutex;

use crate::{clients::Clients, full_year::cache::CacheContent};

type ClientRef<'a> = (&'a Credentials, &'a Mutex<Clients>);

pub async fn assemble_full_year_from_cache(
	cache: &mut CacheContent,
	fresh_from: NaiveDate,
	fresh_to: NaiveDate,
	client_ref: ClientRef<'_>,
	opts: &Options,
	fresh_update_if_older: chrono::Duration,
	stale_update_if_older: chrono::Duration,
) -> Calendar {
	let (credentials, clients) = client_ref;

	let mut refresh = async || {
		let last_september_first = last_september_first();
		let next_september_first = last_september_first + chrono::Duration::days(365);

		let client = {
			let mut clients = clients.lock().await;
			clients.client(credentials).await?
		};
		let client = client.lock().await;

		let did_refresh_everything = cache
			.refresh_days_conditional(
				last_september_first,
				next_september_first,
				&client,
				opts,
				stale_update_if_older,
			)
			.await?;

		if !did_refresh_everything {
			// no need to refresh 3w-3w if everything was just requested
			cache
				.refresh_days_conditional(
					fresh_from,
					fresh_to,
					&client,
					opts,
					fresh_update_if_older,
				)
				.await?;
		}
		cache.discard_if_older_than(last_september_first);

		anyhow::Ok(())
	};
	let refresh = refresh().await.with_context(|| "failed to refresh cache");

	let mut calendar = cache.to_calendar();

	match refresh {
		Ok(a) => a,
		Err(err) => {
			let err_event = timetable_to_ical::err::error_as_event(err);
			let err_calendar = Calendar::new(std::iter::once(err_event));
			calendar = calendar.merge(err_calendar);
		}
	}

	calendar
}

pub async fn assemble_full_year_from_encrypted_cache(
	cache: &mut Encrypted<CacheContent>,
	fresh_from: NaiveDate,
	fresh_to: NaiveDate,
	client_ref: ClientRef<'_>,
	opts: &Options,
	fresh_update_if_older: chrono::Duration,
	stale_update_if_older: chrono::Duration,
) -> anyhow::Result<Calendar> {
	let credentials = client_ref.0;

	let calendar = cache
		.with_mut_async(credentials, async |cache| {
			assemble_full_year_from_cache(
				cache,
				fresh_from,
				fresh_to,
				client_ref,
				opts,
				fresh_update_if_older,
				stale_update_if_older,
			)
			.await
		})
		.await
		.with_context(|| {
			format!(
				"failed to mutate Encrypted<CacheContent> for user {}",
				credentials.username()
			)
		})?;

	Ok(calendar)
}

pub async fn assemble_full_year_from_db(
	db: &mut Db<Encrypted<CacheContent>>,
	fresh_from: NaiveDate,
	fresh_to: NaiveDate,
	client_ref: ClientRef<'_>,
	opts: &Options,
	fresh_update_if_older: chrono::Duration,
	stale_update_if_older: chrono::Duration,
) -> anyhow::Result<Calendar> {
	let calendar = db
		.with_mut(async |cache| {
			assemble_full_year_from_encrypted_cache(
				cache,
				fresh_from,
				fresh_to,
				client_ref,
				opts,
				fresh_update_if_older,
				stale_update_if_older,
			)
			.await
		})
		.await
		.with_context(|| format!("while saving updated cache"))?
		.with_context(|| format!("while refreshing cache"))?;
	Ok(calendar)
}
