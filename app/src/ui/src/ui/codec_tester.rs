//! Shared Codec-tester feedback for the live screens (TWS, Measure): a compact
//! row that marks which codecs the Codec tester found working for a device,
//! shown next to that screen's codec picker. Highlight only — it never changes
//! what the picker offers, so every codec stays selectable.
//!
//! The rollup colours come from `ui_model::view::codec_test`; the store is
//! fetched by the screen (`Method::CodecTestStore`) and passed in.

use gpui_kit::{App, Div, Hsla, ParentElement as _, Styled as _, div, px};
use ipc::CodecTestStore;
use ui_model::i18n::t;
use ui_model::profile::AudioEntry;
use ui_model::view::codec_test::{RollupColor, codec_highlight, tested_codecs};

use crate::theme::{self, ActivePalette as _};
use crate::ui;

/// Orange for an unstable rollup (negotiated then dropped) — there is no palette
/// slot for it, so a fixed orange hue (~33°) distinct from the amber warn/yellow.
const ORANGE: Hsla = Hsla { h: 0.092, s: 0.9, l: 0.55, a: 1.0 };

/// The palette colour of a rollup verdict.
fn rollup_color(c: RollupColor, p: &theme::Palette) -> Hsla {
    match c {
        RollupColor::Green => p.good,
        RollupColor::Yellow => p.warn,
        RollupColor::Orange => ORANGE,
        RollupColor::Red => p.bad,
        RollupColor::Declared => p.accent_fill,
        RollupColor::Grey => p.text_3,
    }
}

/// A short translated label for a rollup colour, for the tester row's tooltip
/// text / legend.
fn color_word(c: RollupColor) -> &'static str {
    match c {
        RollupColor::Green => "ui.codec_test.legend_green",
        RollupColor::Yellow => "ui.codec_test.legend_yellow",
        RollupColor::Orange => "ui.codec_test.legend_orange",
        RollupColor::Red => "ui.codec_test.legend_red",
        RollupColor::Declared => "ui.codec_test.legend_declared",
        RollupColor::Grey => "ui.codec_test.legend_grey",
    }
}

/// The tester feedback row for `entry`: one coloured chip per codec the tester
/// has a recorded result for (green = works everywhere tried, yellow = some,
/// red = tried but never). Codecs never tested are left out. When the device
/// has no results at all, a dim hint points at the Codec tester instead. Pure
/// read-only — it changes nothing the picker offers.
pub fn rollup_row(entry: &AudioEntry, store: &CodecTestStore, cx: &App) -> Div {
    let p = *cx.palette();
    // Everything the tester recorded for this device — including a codec it
    // never declared — colour-rolled; greys (only declared, never attempted)
    // drop out so the row shows just what was actually tried.
    let chips: Vec<(String, RollupColor)> = tested_codecs(store, &entry.address)
        .into_iter()
        .map(|id| {
            let color = codec_highlight(store, &entry.address, &id);
            (id, color)
        })
        .filter(|(_, color)| *color != RollupColor::Grey)
        .collect();

    let header = div().text_size(theme::FS_SMALL).text_color(p.text_2).child(ui::text(t("ui.codec_test.tested_here")));

    if chips.is_empty() {
        return div().flex().flex_col().gap(theme::S1).child(header).child(
            div().text_size(theme::FS_SMALL).text_color(p.text_3).child(ui::text(t("ui.codec_test.none_here"))),
        );
    }

    let items = chips.into_iter().map(|(id, color)| {
        div()
            .flex()
            .items_center()
            .gap(theme::S2)
            .child(div().w(px(10.)).h(px(10.)).rounded(theme::RADIUS).bg(rollup_color(color, &p)))
            .child(div().font_family(theme::FONT_MONO).text_size(theme::FS_SMALL).child(ui::text(id)))
            .child(div().text_size(theme::FS_SMALL).text_color(p.text_3).child(ui::text(t(color_word(color)))))
    });

    div()
        .flex()
        .flex_col()
        .gap(theme::S2)
        .child(header)
        .child(div().flex().flex_wrap().gap_x(theme::S4).gap_y(theme::S1).children(items))
}
