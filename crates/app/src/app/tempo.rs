//! Tempo changes stay in ticks. Moving a marker never moves a note.
use egui::{DragValue, Ui};
use ss14midi_core::model::{Division, MetaEvent, MetaKind};
use ss14midi_core::timing::DEFAULT_TEMPO;
use super::StudioApp;
use crate::{i18n::tr, views::overview::fmt_time_ms, widgets};

#[derive(Clone, Copy)]
enum Change {
    Scale(f64),
    Set(u64, u32),
    Remove(u64),
}

impl StudioApp {
    pub(super) fn tempo_panel(&mut self, ui: &mut Ui, id: u64) {
        let Some(entry) = self.entry(id) else { return };
        let song = &entry.working;
        if !matches!(song.division, Division::Ticks(_)) {
            ui.label(tr("Время задано в кадрах SMPTE", "SMPTE frame timing"));
            return;
        }
        let map = song.tempo_map();
        let cursor = map.us_to_tick(self.position_us() as f64).min(song.end_tick());
        let markers: Vec<_> = song.meta.iter().filter_map(|m| match m.kind {
            MetaKind::Tempo(t) if t > 0 => Some((m.tick,t)),
            _ => None,
        }).collect();
        let tempo = markers.iter().rev().find(|m| m.0 <= cursor).map_or(DEFAULT_TEMPO, |m| m.1);
        let bpm = |t: u32| 60_000_000.0 / t as f64;
        let mut action = None;
        let mut jump = None;
        let running = self.player.is_playing();
        let key = ui.id().with(("tempo", id, entry.revision));
        let mut value = ui.ctx().data(|d| d.get_temp::<f64>(key)).unwrap_or_else(|| bpm(tempo));
        let title = format!("{}   {:.2} BPM     ·     {}  {}", tr("Темп", "Tempo"), bpm(tempo),
            tr("Маркеров", "Markers"), markers.len());
        egui::CollapsingHeader::new(title).id_salt(("bpm",id)).show(ui, |ui| {
            ui.add_enabled_ui(!entry.busy && !self.ab_original, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(tr("Вся композиция", "Entire song"));
                    for (label,factor) in [("×0.5",0.5),("×2",2.0)] {
                        if widgets::button(ui,label).clicked() { action = Some(Change::Scale(factor)); }
                    }
                    ui.label(tr("Переходы темпа сохраняются", "Keeps tempo changes"));
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(fmt_time_ms(map.tick_to_sec(cursor)));
                    if ui.add(DragValue::new(&mut value).range(4.0..=999.0).speed(0.1).suffix(" BPM")).changed() {
                        ui.ctx().data_mut(|d| d.insert_temp(key,value));
                    }
                    if widgets::button_ex(ui,tr("Задать с курсора", "Set at cursor"), !running,false).clicked() {
                        action = Some(Change::Set(cursor,(60_000_000.0/value).round() as u32));
                    }
                });
                egui::ScrollArea::vertical().max_height(122.0).id_salt(("markers",id))
                    .show_rows(ui,28.0,markers.len(),|ui,range| {
                        for i in range {
                            let (tick,t) = markers[i];
                            ui.horizontal(|ui| {
                                if ui.link(fmt_time_ms(map.tick_to_sec(tick))).clicked() {
                                    jump = Some(map.tick_to_us_f(tick).ceil() as u64);
                                    ui.ctx().data_mut(|d| d.insert_temp(key,bpm(t)));
                                }
                                ui.label(format!("{:.2} BPM",bpm(t)));
                                if widgets::button(ui,tr("Удалить", "Remove")).clicked() {
                                    action = Some(Change::Remove(tick));
                                }
                            });
                        }
                    });
            });
            if self.ab_original { ui.label(tr("Для правки выберите «Результат»", "Select Result to edit")); }
        });
        if let Some(us) = jump { self.seek(us); }
        if let Some(change) = action {
            self.edit(tr("Изменение темпа", "Tempo change"), |song,_| {
                match change {
                    Change::Scale(factor) => {
                        if !markers.iter().any(|m| m.0 == 0) {
                            song.meta.insert(0, MetaEvent { tick: 0, kind: MetaKind::Tempo(DEFAULT_TEMPO) });
                        }
                        for m in &mut song.meta {
                            if let MetaKind::Tempo(t) = &mut m.kind {
                                *t = (*t as f64 / factor).round().clamp(1.0, 16_777_215.0) as u32;
                            }
                        }
                    }
                    Change::Set(tick,_) | Change::Remove(tick) => {
                        song.meta.retain(|m| m.tick != tick || !matches!(m.kind, MetaKind::Tempo(_)));
                        if let Change::Set(_,t) = change {
                            song.meta.push(MetaEvent { tick, kind: MetaKind::Tempo(t) });
                            song.meta.sort_by_key(|m| m.tick);
                        }
                    }
                }
            });
            if let Some(e) = self.entry(id) {
                let us = e.working.tempo_map().tick_to_us_f(cursor).ceil() as u64;
                self.seek(us);
            }
        }
        ui.add_space(6.0);
    }
}
