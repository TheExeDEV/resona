use std::sync::Arc;

use eframe::egui::{Context, FontData, FontDefinitions, FontFamily, FontId, TextStyle};

pub const INTERFACE_FONT: &str = "Inter";
pub const HEADING_FONT: &str = "Inter SemiBold";

const REGULAR: &[u8] = include_bytes!("../../assets/fonts/Inter-Regular.ttf");
const SEMIBOLD: &[u8] = include_bytes!("../../assets/fonts/Inter-SemiBold.ttf");
const TYPE_SCALE: [(TextStyle, f32, bool); 5] = [
	(TextStyle::Small, 11.0, false),
	(TextStyle::Body, 13.0, false),
	(TextStyle::Button, 13.0, false),
	(TextStyle::Monospace, 12.5, false),
	(TextStyle::Heading, 18.0, true),
];

pub fn install(context: &Context) {
	let mut fonts = FontDefinitions::default();
	let heading = FontFamily::Name(HEADING_FONT.into());

	fonts.font_data.insert(
		INTERFACE_FONT.to_owned(),
		Arc::new(FontData::from_static(REGULAR)),
	);
	fonts
		.font_data
		.insert(HEADING_FONT.to_owned(), Arc::new(FontData::from_static(SEMIBOLD)));
	fonts
		.families
		.entry(FontFamily::Proportional)
		.or_default()
		.insert(0, INTERFACE_FONT.to_owned());

	let fallbacks = fonts
		.families
		.get(&FontFamily::Proportional)
		.cloned()
		.unwrap_or_default();
	let mut heading_fonts = vec![HEADING_FONT.to_owned()];
	heading_fonts.extend(fallbacks);
	fonts.families.insert(heading.clone(), heading_fonts);

	context.set_fonts(fonts);
	context.all_styles_mut(|style| {
		for (text_style, size, strong) in TYPE_SCALE {
			let family = if strong {
				heading.clone()
			} else {
				FontFamily::Proportional
			};
			let family = if text_style == TextStyle::Monospace {
				FontFamily::Monospace
			} else {
				family
			};

			style.text_styles.insert(text_style, FontId::new(size, family));
		}
	});
}
