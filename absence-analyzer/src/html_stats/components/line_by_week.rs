use crate::{AbsenceDetails, AbsenceRaw, ExcuseType};
use std::{
	borrow::Cow,
	collections::{HashMap, HashSet},
};

use crate::{
	by_week::{AbsencesByWeekAndExcuse, WeekNum, split_by_week_and_excuse},
	html_stats::hash_to_color,
};

/// none as excuse type means that's the all excuse
pub type AbsencesByWeekAndExcuseAndAll =
	HashMap<WeekNum, HashMap<Option<ExcuseType>, AbsenceDetails>>;
pub fn absences_by_week_and_excuse_and_all(
	data: AbsencesByWeekAndExcuse,
) -> AbsencesByWeekAndExcuseAndAll {
	data.into_iter()
		.map(|(weeknum, absences)| {
			let (mut total_occurrances, mut total_hours) = (0, 0.0);

			for (_, absence) in absences.absences.iter() {
				total_occurrances += absence.occurrances;
				total_hours += absence.hours;
			}
			let total = AbsenceDetails {
				occurrances: total_occurrances,
				hours: total_hours,
			};
			let with_total = absences
				.absences
				.into_iter()
				.map(|(typ, absence)| (Some(typ), absence))
				.chain(std::iter::once((None, total)))
				.collect::<HashMap<_, _>>();

			(weeknum, with_total)
		})
		.collect::<HashMap<_, _>>()
}

/// get from crate::by_week::split_by_week_and_excuse
pub fn line_by_week(
	data: AbsencesByWeekAndExcuse,
	today: chrono::DateTime<chrono::Local>,
) -> String {
	let data = absences_by_week_and_excuse_and_all(data);

	let all_excuse_types = data
		.iter()
		.flat_map(|(_, a)| a.iter())
		.map(|(a, _)| a.clone())
		.collect::<HashSet<_>>();
	let all_excuse_types = std::iter::once(None)
		.chain(all_excuse_types.into_iter().filter(|typ| typ.is_some()))
		.collect::<Vec<_>>();

	let highest_hours_in_a_week = data
		.iter()
		.flat_map(|(_, a)| a.iter())
		.map(|(_, a)| a.hours)
		.reduce(|acc, a| if a > acc { a } else { acc })
		.unwrap_or_default()
		.ceil();

	let highest_weeknum = WeekNum::from_date(today).take();

	// sort
	let mut by_weeks_sorted = data.iter().collect::<Vec<_>>();
	by_weeks_sorted.sort_by(|(a, _), (b, _)| a.cmp(&b));

	// --

	// svg
	let view_width = 80.0;
	let view_height = 60.0;
	let view_box = format!("0 0 {view_width} {view_height}");

	let undescriptive_gray = "rgb(111, 111, 111)";
	let undescriptive_gray_darker = "rgb(67,67,67)";

	let weeknum_to_x = |weeknum| (weeknum as f32 / highest_weeknum as f32) * view_width;
	let hours_to_y =
		|hours| view_height - ((hours as f32 / highest_hours_in_a_week as f32) * view_height);

	// for all excuse types, check every week for how many hours of that type happened
	// if none, put zero
	//
	// if done, turn the weeknum and hours into coordinates and create the polyline svg element
	let data_points = all_excuse_types.iter().cloned().map(|excuse_type| {
		let empty_until_this_week = 0..highest_weeknum;
		let empty_until_this_week = empty_until_this_week
			.map(WeekNum::from_raw)
			.map(|a| (a, 0.0));

		// create a new buffer initialized to all weeks with 0 hours
		let mut hours_by_week_buf = HashMap::<WeekNum, f32>::from_iter(empty_until_this_week);

		let hours_by_week = by_weeks_sorted.iter().map(|(weeknum, absences)| {
			let hours = absences
				.get(&excuse_type)
				.map(|a| a.hours)
				.unwrap_or_default();
			(**weeknum, hours)
		});
		// overwrite all the weeks we have data for
		for (weeknum, hours) in hours_by_week {
			hours_by_week_buf.insert(weeknum, hours);
		}

		// make a vec out of the hashmap buf and sort it
		let mut hours_by_week_buf = hours_by_week_buf.into_iter().collect::<Vec<_>>();
		hours_by_week_buf.sort_by_key(|(weeknum, _)| weeknum.take());

		// create the final iterator, 0 hours for where there's no data and sorted
		let points = hours_by_week_buf.into_iter();

		let points = points
			.map(|(weeknum, hours)| {
				format!("{},{}", weeknum_to_x(weeknum.take()), hours_to_y(hours))
			})
			.collect::<Vec<String>>()
			.join(" ");

		let fill = "none";
		let color = match excuse_type {
			Some(excuse_type) => Cow::Owned(hash_to_color(&excuse_type).to_string()), None => undescriptive_gray_darker.into()
		};
		let width = 0.7;
		let opacity = 1.0;

		let points = points;

		let polyline = format!(
			"<polyline fill=\"{fill}\" stroke=\"{color}\" stroke-width=\"{width}\" opacity=\"{opacity}\" points=\"{points}\" />"
		);
		polyline
	});
	let data_points = data_points.collect::<String>();

	let weeknum_guidelines = (0..highest_weeknum).map(|weeknum| {
		let x = weeknum_to_x(weeknum);

		let fill = "none";
		let color = undescriptive_gray_darker;
		// let width = if weeknum % 10 != 0 { 0.025 } else { 0.05 };
		let width = 0.025;
		let points = format!("{x},0 {x},{view_height}");

		format!(
			"<polyline fill=\"{fill}\" stroke=\"{color}\" stroke-width=\"{width}\" points=\"{points}\" />"
		)
	});
	let hour_guideline_frequency = 1;
	let hour_guideline_heavier_frequency = 5;
	let hour_guidelines = (0..(highest_hours_in_a_week as i32 / hour_guideline_frequency)
		+ hour_guideline_frequency)
		.map(|hour| {
			let hour = hour * hour_guideline_frequency;
			let y = hours_to_y(hour as f32);

			let fill = "none";
			let color = if hour % hour_guideline_heavier_frequency == 0 {
				undescriptive_gray
			} else {
				undescriptive_gray_darker
			};
			let width = if hour % hour_guideline_heavier_frequency == 0 {
				0.06
			} else {
				0.015
			};
			let points = format!("0,{y} {view_width},{y}");

			format!(
				"<polyline fill=\"{fill}\" stroke=\"{color}\" stroke-width=\"{width}\" points=\"{points}\" />"
			)
		});
	let guidelines = weeknum_guidelines
		.chain(hour_guidelines)
		.collect::<String>();

	let date_marker_frequency_weeks = 4;
	let date_markers =
		(0..(highest_weeknum / 4 + 1)).map(|weeknum| weeknum * date_marker_frequency_weeks);
	let date_markers = date_markers
		.map(|weeknum| {
			let formatted = WeekNum::from_raw(weeknum)
				.date()
				.format("%b %-d")
				.to_string();

			let x = weeknum_to_x(weeknum);
			let y = 0.0;
			let font_size = 4.0;
			let color = undescriptive_gray;

			let svg_text = format!(
				"<text x=\"{x}\" y=\"{y}\" font-size=\"{font_size}\" fill=\"{color}\" transform=\"rotate(90 {x} {y})\">{formatted}</text>"
			);
			svg_text
		})
		.collect::<String>();

	let svg = format!(
		"
		<div style=\"display: flex; align-items: center; flex-direction: column; margin: 1rem;\">
			<svg viewBox=\"{view_box}\" style=\"width: 80rem; max-width: 100%; max-height: 100%;\">
				{guidelines}
				{date_markers}
				{data_points}
			</svg>
		</div>
		"
	);

	svg
}

/// -- html
pub fn line_graph(
	absences_raw: impl Iterator<Item = AbsenceRaw>,
	today: chrono::DateTime<chrono::Local>,
) -> String {
	let by_week = split_by_week_and_excuse(absences_raw);
	let line_graph = by_week.map(|a| super::line_by_week(a, today));

	line_graph.unwrap_or_else(|err| {
		format!(
			"could not create line graph due to an error while splitting up absences by week:\n{err}"
		)
	})
}
