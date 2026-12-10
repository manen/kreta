use std::{borrow::Cow, collections::HashMap};

use chrono::NaiveDate;

use crate::{AbsenceDetails, AbsenceRaw, ExcuseType};

pub fn most_unexcused_days_html(iter: impl Iterator<Item = AbsenceRaw>) -> String {
	let days = unexcused_amount_by_date(iter);
	// let days = days.into_iter().collect::<Vec<_>>();

	let cutoff_days = 8;
	let (newer, older) = split_by_date_if_too_old(days, chrono::Duration::days(cutoff_days));

	let newer = data_to_days(newer).map_anything(empty_str_warning);
	let older = data_to_days(older).map_anything(empty_str_warning);

	let p = format!(
		"
	<div>
		<p>Napjaid a legtöbb igazolatlan órával az elmúlt {cutoff_days} napban:</p>
		<p>{newer}</p>
		<p>{cutoff_days} napnál régebbiek:</p>
		<p>{older}</p>
	</div>"
	);
	p
}

pub trait MapAnything: Sized {
	fn map_anything<R, F: FnOnce(Self) -> R>(self, f: F) -> R;
}
impl<T> MapAnything for T {
	fn map_anything<R, F: FnOnce(Self) -> R>(self, f: F) -> R {
		f(self)
	}
}

fn split_by_date_if_too_old<I: FromIterator<(NaiveDate, AbsenceDetails)>>(
	mut data: HashMap<NaiveDate, AbsenceDetails>,
	cutoff: chrono::Duration,
) -> (I, I) {
	let today = chrono::Local::now().date_naive();

	let new = data
		.extract_if(|date, _| {
			let elapsed = today - *date;
			elapsed <= cutoff
		})
		.collect::<I>();
	let old = data.into_iter().collect::<I>();

	(new, old)
}

fn empty_str_warning(may_be_empty: String) -> Cow<'static, str> {
	if may_be_empty.trim().len() == 0 {
		"ez a lista ".into()
	} else {
		may_be_empty.into()
	}
}

fn data_to_days(mut days: Vec<(NaiveDate, AbsenceDetails)>) -> String {
	days.sort_by(|(_, a), (_, b)| b.hours.total_cmp(&a.hours));

	let days = days
		.iter()
		.map(|(date, details)| format!("<div>{date}: {:.2} óra</div>\n", details.hours))
		.collect::<String>();
	days
}

pub fn unexcused_amount_by_date(
	iter: impl Iterator<Item = AbsenceRaw>,
) -> HashMap<NaiveDate, AbsenceDetails> {
	let mut days = HashMap::new();

	for absence in iter {
		let excuse_type = ExcuseType::derive_from(&absence);
		match excuse_type {
			Ok(ExcuseType::Unexcused | ExcuseType::ToBeExcused) => {
				// igazolatlan vagy igazolando szoval szamoljuk
				let day = absence.lesson.start_time.date_naive();
				crate::by_excuse::push_to_absence_buf(
					&mut days,
					day.to_owned(),
					absence.late_by_minutes,
				);
			}
			_ => continue,
		}
	}

	days
}
