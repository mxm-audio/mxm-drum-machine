//! The Kit card: the sixteen slots as a grid of their sounds, each cell its slot's waveform with the
//! slot's controls inside it — mxm-kit's `mxm_drum_shell::kit`, which `mxm-model-drums` draws too.
//! What is this machine's is how a slot is struck for its trace (the engine, alone, at the slot's
//! patch), the trace's signature, and the model selector, its list grouped by machine.

use std::collections::HashMap;

use egui::{Rect, Ui};
use mxm_drum_machine_dsp::model::{AVAILABLE_MODELS, ModelId, available};
use mxm_drum_shell::kit::{self as shell_kit, Toggle, Trace, Traces};
use mxm_ui::theme::Tokens;
use nice_plug::prelude::*;

use super::{
    SLOT_NAME_KEYS, SLOT_WAVE_KEYS, explanation, model_name, model_selector_ids, preview_patch,
    preview_signature, render_sound_preview,
};
use crate::params::{MxmDrumMachineParams, SlotParams, at, slot_ids};

fn traces() -> Traces {
    Traces::new("mxm-drum-machine")
}

/// Whether a slot is heard: not muted, and soloed when anything is.
fn heard(params: &MxmDrumMachineParams, slot: usize) -> bool {
    let soloing = params.slots.iter().any(|s| s.solo.value());
    let p = &params.slots[slot];
    !p.mute.value() && (!soloing || p.solo.value())
}

/// A slot's trace, rendered off the frame when its sound changed; nothing for a slot playing no
/// model this build has.
fn trace(ctx: &egui::Context, params: &SlotParams, slot: usize) -> Option<Trace> {
    let patch = preview_patch(params);
    let plays = patch.model != ModelId::OFF && available(patch.model).is_some();
    let signature = preview_signature(patch);
    traces().get(ctx, slot, plays.then_some(signature), move || {
        render_sound_preview(patch, signature)
    })
}

/// Renders every slot's waveform into the cache at once — for a test's pictures, which draw a few
/// frames and would otherwise catch the cache half filled.
#[cfg(test)]
pub fn warm(ctx: &egui::Context, params: &MxmDrumMachineParams) {
    for (index, slot) in params.slots.iter().enumerate() {
        let patch = preview_patch(slot);
        if patch.model == ModelId::OFF || available(patch.model).is_none() {
            continue;
        }
        traces().put(
            ctx,
            index,
            render_sound_preview(patch, preview_signature(patch)),
        );
    }
}

/// Draws slot `index`'s cell into `rect` (`mxm_drum_shell::kit::show`).
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    tokens: &Tokens,
    rect: Rect,
    params: &MxmDrumMachineParams,
    index: usize,
    selected_slot: &mut usize,
    peak: f32,
    setter: &ParamSetter<'_>,
    entries: &mut HashMap<&'static str, Option<String>>,
    text_editing: bool,
    audition: &dyn Fn(usize),
) {
    let slot = &params.slots[index];
    let current = slot.model_id();
    let name = model_name(current);
    let ids = slot_ids(index);
    let cell = shell_kit::Cell {
        index,
        name_key: SLOT_NAME_KEYS[index],
        wave_key: SLOT_WAVE_KEYS[index],
        mute: Toggle {
            id: ids[at::MUTE],
            param: &slot.mute,
            help: "Silence this slot without cutting off the drum's motion.",
        },
        solo: Toggle {
            id: ids[at::SOLO],
            param: &slot.solo,
            help: "Hear this slot on its own and select it for editing.",
        },
        model: &name,
        heard: heard(params, index) && available(current).is_some(),
        peak,
        trace: trace(ui.ctx(), slot, index),
    };
    shell_kit::show(
        ui,
        tokens,
        rect,
        params,
        &cell,
        selected_slot,
        setter,
        entries,
        text_editing,
        audition,
        |ui| model_selector(ui, tokens, index, slot, setter),
    );
}

/// A slot's model selector: every available model, grouped by machine, and the current id after
/// them when it is not one of them. Returns whether a model was chosen.
fn model_selector(
    ui: &mut Ui,
    tokens: &Tokens,
    slot: usize,
    slot_params: &SlotParams,
    setter: &ParamSetter<'_>,
) -> bool {
    let current = slot_params.model_id();
    let (ids, mut selected) = model_selector_ids(current, &AVAILABLE_MODELS);
    let mut labels: Vec<&str> = AVAILABLE_MODELS.iter().map(|spec| spec.label).collect();
    let mut groups: Vec<&str> = AVAILABLE_MODELS.iter().map(|spec| spec.group).collect();
    let unavailable = model_name(current);
    if ids.len() > AVAILABLE_MODELS.len() {
        labels.push(&unavailable);
        groups.push("Unavailable");
    }
    let default = AVAILABLE_MODELS
        .iter()
        .position(|spec| i32::from(spec.id.raw()) == slot_params.model.default_plain_value())
        .unwrap_or(0);
    let shown = labels[selected];
    let changed = mxm_ui::navigation::at(ui, slot_ids(slot)[at::MODEL], |ui| {
        mxm_ui::control::selector_sublabel_cut(
            ui,
            tokens,
            &format!("Model, slot {}", slot + 1),
            &labels,
            Some(&groups),
            &mut selected,
            None,
            Some(default),
            shown,
            &format!(
                "Choose the drum sound for this slot. {}",
                explanation(current)
            ),
            // One search for the sixteen, so several slots are assigned from one query.
            egui::Id::new("mxm-drum-machine-model-search"),
        )
    });
    if changed && selected < AVAILABLE_MODELS.len() {
        setter.begin_set_parameter(&slot_params.model);
        setter.set_parameter(&slot_params.model, i32::from(ids[selected].raw()));
        setter.end_set_parameter(&slot_params.model);
        return true;
    }
    false
}
