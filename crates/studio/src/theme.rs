use std::sync::Arc;

use egui::{Color32, FontData, FontDefinitions, FontFamily, Visuals};

pub const LAMP: Color32 = Color32::from_rgb(255, 194, 125);
pub const DIM: Color32 = Color32::from_rgb(150, 152, 176);
pub const BAD: Color32 = Color32::from_rgb(255, 138, 128);

/// egui 기본 글꼴에는 한글이 없어서 운영체제 글꼴을 뒤에 붙입니다. (경로, 묶음 안 번호)
const KOREAN: [(&str, u32); 6] = [
    ("/System/Library/Fonts/AppleSDGothicNeo.ttc", 0),
    ("/System/Library/Fonts/Supplemental/AppleGothic.ttf", 0),
    ("C:/Windows/Fonts/malgun.ttf", 0),
    ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 1),
    ("/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc", 1),
    ("/usr/share/fonts/truetype/nanum/NanumGothic.ttf", 0),
];

pub fn apply(context: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let found = KOREAN.iter().find_map(|(path, index)| Some((std::fs::read(path).ok()?, *index)));
    match found {
        Some((bytes, index)) => {
            let mut data = FontData::from_owned(bytes);
            data.index = index;
            fonts.font_data.insert("korean".into(), Arc::new(data));
            for family in [FontFamily::Proportional, FontFamily::Monospace] {
                fonts.families.entry(family).or_default().push("korean".into());
            }
        }
        None => log::warn!("한글 글꼴을 찾지 못해 글자가 네모로 보일 수 있습니다"),
    }
    context.set_fonts(fonts);

    let mut visuals = Visuals::dark();
    visuals.panel_fill = Color32::from_rgb(28, 28, 42);
    visuals.window_fill = visuals.panel_fill;
    visuals.extreme_bg_color = Color32::from_rgb(18, 18, 30);
    visuals.faint_bg_color = Color32::from_rgb(35, 35, 52);
    visuals.selection.bg_fill = Color32::from_rgb(122, 78, 48);
    visuals.selection.stroke.color = LAMP;
    visuals.hyperlink_color = LAMP;
    context.set_visuals(visuals);
}
