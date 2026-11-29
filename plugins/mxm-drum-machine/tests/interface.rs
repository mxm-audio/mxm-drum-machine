use std::collections::{HashMap, HashSet};

use mxm_drum_machine::editor::{page_items, panel};
use mxm_drum_machine::params::MxmDrumMachineParams;
use mxm_drum_machine::telemetry::Telemetry;
use nice_plug::prelude::ParamSetter;

use mxm_plugin_test::NoHost;

/// The paging items as the editor computes them for `params` with slot 1 selected, in a context set
/// up as an editor's is — three passes in, so the weighted font cuts are bound. Each floor is
/// computed from its card's tree, so there is no list of them to read.
fn page_items_for(params: &MxmDrumMachineParams) -> Vec<mxm_ui::paging::Item<'static>> {
    let ctx = egui::Context::default();
    mxm_ui::theme::apply(&ctx);
    mxm_ui::typography::apply(&ctx);
    let mut items = Vec::new();
    for _ in 0..3 {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            items = page_items(ui, params, 0);
        });
        output.textures_delta.clear();
    }
    items
}

fn collect_placed(shape: &egui::Shape, out: &mut Vec<(String, egui::Pos2)>) {
    match shape {
        egui::Shape::Text(text) => out.push((text.galley.text().to_owned(), text.pos)),
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_placed(shape, out);
            }
        }
        _ => {}
    }
}

fn collect_text(shape: &egui::Shape, words: &mut Vec<(String, egui::Rect)>) {
    match shape {
        egui::Shape::Text(text) => words.push((
            text.galley.text().to_owned(),
            text.galley.rect.translate(text.pos.to_vec2()),
        )),
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_text(shape, words);
            }
        }
        _ => {}
    }
}

/// The Output card's key: the last card.
const OUTPUT: mxm_ui::paging::Key = mxm_ui::paging::Key(5);

/// Every word painted on some page, and those painted inside the Output card.
fn paint_every_card() -> (HashSet<String>, HashSet<String>) {
    let ctx = egui::Context::default();
    mxm_ui::theme::apply(&ctx);
    mxm_ui::typography::apply(&ctx);
    ctx.set_theme(egui::ThemePreference::Light);
    ctx.all_styles_mut(|style| style.animation_time = 0.0);

    let params = MxmDrumMachineParams::default();
    let telemetry = Telemetry::default();
    let host = NoHost;
    let setter = ParamSetter::new(&host);
    let mut selected = 0;
    let mut entries = HashMap::new();
    let mut presets = mxm_drum_machine::editor::PresetUi::at(
        mxm_drum_machine::preset::Library::at(None),
        &params,
    );
    let mut nav = mxm_ui::navigation::State::default();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1600.0, 850.0),
        )),
        ..Default::default()
    };

    let mut words = HashSet::new();
    let mut in_output = HashSet::new();
    for item in page_items_for(&params) {
        mxm_ui::paging::editor::request_card(&ctx, item.key);
        for pass in 0..4 {
            let mut output = ctx.run_ui(input.clone(), |ui| {
                panel(
                    ui,
                    &params,
                    &telemetry,
                    &setter,
                    &mut selected,
                    &mut entries,
                    &mut presets,
                    &mut nav,
                    // Headless: no executor, so Export draws disabled.
                    None,
                    // Nothing is struck here: no slot is asked to be heard.
                    &|_| {},
                );
            });
            if pass == 3 {
                let report = mxm_ui::paging::editor::report(&ctx).expect("a page");
                let mut painted = Vec::new();
                for clipped in &output.shapes {
                    collect_text(&clipped.shape, &mut painted);
                }
                for (word, rect) in painted {
                    if report
                        .visible
                        .iter()
                        .any(|(key, card)| *key == OUTPUT && card.contains(rect.center()))
                    {
                        in_output.insert(word.clone());
                    }
                    words.insert(word);
                }
            }
            output.textures_delta.clear();
        }
    }
    (words, in_output)
}

#[test]
fn every_card_and_every_control_is_painted_on_some_derived_page() {
    let (words, in_output) = paint_every_card();
    for expected in [
        "Kit",
        "LFOs",
        // The LFO number rides on the Rate knob rather than a heading (owner, 2026-09-22), which
        // is what took the tallest card in the instrument down by three rows.
        "Rate 1",
        "Rate 2",
        "Rate 3",
        "Excitation",
        "Body",
        "Envelopes & tone",
        "Deep bridge kick",
        // The kick's own controls (`editor::controls`): it has no Noise or Noise decay, so they
        // are not drawn, and its Body bends the pitch and its Character drives.
        "Tune",
        "Pitch drop",
        "Pitch decay",
        "Attack",
        "Soft hits",
        "Bend",
        "Drive",
        "Decay",
        "Tone",
        "Level",
        "Pan",
        "Output",
        "Choke group",
        "MIDI channel",
        "L+R",
        "M",
        "S",
        "Master",
    ] {
        assert!(
            words.contains(expected),
            "missing {expected:?}; painted {words:?}"
        );
    }
    // The MIDI channel's reading, which the Kit card's title would otherwise stand in for.
    assert!(in_output.contains("Kit"), "painted in Output {in_output:?}");
}

#[test]
fn authored_cards_have_unique_stable_keys_and_fit_the_minimum_card_width() {
    let items = page_items_for(&MxmDrumMachineParams::default());
    assert_eq!(items.len(), 6);
    for (index, item) in items.iter().enumerate() {
        assert_eq!(item.key, mxm_ui::paging::Key(index as u64));
        // Against the width a card is actually given, not the window's: the workspace spends its
        // gutters first, and comparing with the window hid a card 32 pt too wide for years.
        assert!(
            item.card.floor <= mxm_drum_machine::editor::MINIMUM_CARD_WIDTH,
            "{} has a {} pt floor but the minimum window gives a card {} pt",
            item.card.title,
            item.card.floor,
            mxm_drum_machine::editor::MINIMUM_CARD_WIDTH
        );
        assert_eq!(
            items.iter().filter(|other| other.key == item.key).count(),
            1,
            "duplicate card key"
        );
    }
}

/// Every slot's Mute and Solo stand at the same place in its cell, so the Kit card's grid reads
/// as columns.
///
/// The owner's report of 2026-09-22 — the slots looked "thrown in with a pitch fork": a long model
/// name shoved its row's M and S out of line with the others. A cell places its controls from its
/// own edges, whatever its model is called; this is what says so.
#[test]
fn every_slots_mute_and_solo_line_up() {
    let ctx = egui::Context::default();
    mxm_ui::theme::apply(&ctx);
    mxm_ui::typography::apply(&ctx);
    ctx.set_theme(egui::ThemePreference::Light);
    ctx.all_styles_mut(|style| style.animation_time = 0.0);

    let params = MxmDrumMachineParams::default();
    let telemetry = Telemetry::default();
    let host = NoHost;
    let setter = ParamSetter::new(&host);
    let mut selected = 0;
    let mut entries = HashMap::new();
    let mut presets = mxm_drum_machine::editor::PresetUi::at(
        mxm_drum_machine::preset::Library::at(None),
        &params,
    );
    let mut nav = mxm_ui::navigation::State::default();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1600.0, 850.0),
        )),
        ..Default::default()
    };

    let slots = page_items_for(&params)[0].key;
    mxm_ui::paging::editor::request_card(&ctx, slots);
    let mut placed = Vec::new();
    for pass in 0..4 {
        let mut output = ctx.run_ui(input.clone(), |ui| {
            panel(
                ui,
                &params,
                &telemetry,
                &setter,
                &mut selected,
                &mut entries,
                &mut presets,
                &mut nav,
                None,
                &|_| {},
            );
        });
        if pass == 3 {
            placed.clear();
            for clipped in &output.shapes {
                collect_placed(&clipped.shape, &mut placed);
            }
        }
        output.textures_delta.clear();
    }

    for glyph in ["M", "S"] {
        let mut columns: Vec<f32> = placed
            .iter()
            .filter(|(text, _)| text == glyph)
            .map(|(_, pos)| pos.x)
            .collect();
        assert_eq!(
            columns.len(),
            16,
            "expected sixteen {glyph:?} controls, painted {columns:?}"
        );
        columns.sort_by(f32::total_cmp);
        // One x for each column of cells, each holding the same number of slots: a ragged control
        // starts a column of its own and leaves the counts unequal.
        let mut counts: Vec<usize> = Vec::new();
        for pair in columns.windows(2) {
            if counts.is_empty() {
                counts.push(1);
            }
            if pair[1] - pair[0] < 1.0 {
                *counts.last_mut().unwrap() += 1;
            } else {
                counts.push(1);
            }
        }
        assert!(
            counts.iter().all(|c| *c == counts[0]) && 16 % counts.len() == 0,
            "{glyph:?} columns are ragged: {columns:?}"
        );
    }
}
