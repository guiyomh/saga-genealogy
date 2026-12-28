//! The maps of a list: of the place selected, of all the places, of the migrations.

use gpui::prelude::*;
use gpui::{AnyElement, Context, Entity, Role, div, img, px, rgb};
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;

use crate::i18n::tr;
use crate::places::migration_view::{MigrationEvent, MigrationView, Shown};
use crate::places::osm_map::TileId;
use crate::places::{osm_map, place_map};
use crate::records::list::view::{ListEvent, ListView};
use crate::ui::theme;

impl ListView {
    /// The map tiles of the selected place: those not at hand are fetched on a background thread, one at a time, then drawn.
    pub(super) fn ensure_tiles(&mut self, cx: &mut Context<Self>) {
        let Some((lat, long)) = self.detail.as_ref().and_then(|d| d.map) else {
            return;
        };
        let missing: Vec<TileId> =
            osm_map::tiles(lat, long, self.map_zoom, osm_map::WIDTH, osm_map::HEIGHT)
                .into_iter()
                .map(|p| p.id)
                .filter(|id| !self.map_tiles.contains_key(id) && self.map_asked.insert(*id))
                .collect();
        if missing.is_empty() {
            return;
        }
        let cache = self.map_cache.clone();
        let download = self.map_download;
        let task = cx.background_executor().spawn(async move {
            missing
                .into_iter()
                .filter_map(|id| osm_map::fetch_with(&cache, id, download).map(|path| (id, path)))
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let found = task.await;
            if found.is_empty() {
                return;
            }
            let _ = this.update(cx, |this, cx| {
                this.map_tiles.extend(found);
                cx.notify();
            });
        })
        .detach();
    }

    /// Give the tab of the migrations the ancestors of its person, when it is the one shown.
    pub(super) fn load_migrations(&mut self, db: &DbGeneric, cx: &mut Context<Self>) {
        if !self.model.shows_migrations() {
            if let Some(view) = &self.migrations {
                view.update(cx, |view, cx| view.pause(cx));
            }
            return;
        }
        let person = self
            .migrations_of
            .clone()
            .filter(|h| db.has_handle(ObjKey::Person, h))
            .or_else(|| db.get_default_handle())
            .and_then(|h| db.get_person_from_handle(&h).ok());
        let shown = Shown {
            name: person
                .as_ref()
                .and_then(|p| saga_calc::display_name::displayer().display(p).ok())
                .unwrap_or_default(),
            data: person
                .as_ref()
                .and_then(|p| p.handle.as_deref())
                .map(|h| saga_calc::migrations::collect(db, h))
                .unwrap_or_default(),
            person: person.and_then(|p| p.handle).unwrap_or_default(),
            people: saga_usecases::merge::people_choices(db, ""),
        };
        let view = match &self.migrations {
            Some(view) => view.clone(),
            None => {
                let (cache, download) = (self.map_cache.clone(), self.map_download);
                let view = cx.new(|cx| MigrationView::new(cache, download, cx));
                cx.subscribe(&view, |this, _, event: &MigrationEvent, cx| {
                    let MigrationEvent::Choose(person) = event;
                    this.migrations_of = Some(person.clone());
                    this.invalidate();
                    cx.emit(ListEvent::Reload);
                })
                .detach();
                self.migrations = Some(view.clone());
                view
            }
        };
        view.update(cx, |view, cx| view.show(shown, cx));
    }

    /// The tab of the migrations, once shown.
    pub fn migrations(&self) -> Option<&Entity<MigrationView>> {
        self.migrations.as_ref()
    }

    /// The map of the tab, when it is one: made the first time, given the places of the rows kept, in their order.
    pub(super) fn sync_map(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<Entity<place_map::PlaceMap>> {
        let all = self.map_places.as_ref()?;
        let map = match &self.map {
            Some(map) => map.clone(),
            None => {
                let cache = self.map_cache.clone();
                let download = self.map_download;
                let map = cx.new(|_| {
                    let mut map = place_map::PlaceMap::new();
                    map.cache = cache;
                    map.download = download;
                    map
                });
                cx.subscribe(&map, |this, _, event: &place_map::MapEvent, cx| {
                    if let place_map::MapEvent::Selected(handle) = event {
                        this.select(handle, cx);
                    }
                })
                .detach();
                self.map = Some(map.clone());
                map
            }
        };
        let places: Vec<place_map::MapPlace> = self
            .state
            .visible
            .iter()
            .filter_map(|&i| all.get(&self.state.rows[i].handle).cloned())
            .collect();
        let selected = self.selected.clone();
        let changed = map.read(cx).places() != places.as_slice();
        if changed {
            map.update(cx, |map, cx| map.set_places(places, selected, cx));
        } else {
            map.update(cx, |map, cx| map.set_places_selected(selected, cx));
        }
        Some(map)
    }

    /// The map of the tab, when it is one.
    pub fn map(&self) -> Option<&Entity<place_map::PlaceMap>> {
        self.map.as_ref()
    }

    /// Whether a map tile is at hand, to draw.
    pub fn has_tile(&self, id: TileId) -> bool {
        self.map_tiles.contains_key(&id)
    }

    pub(super) fn render_map(
        &self,
        lat: f64,
        long: f64,
        title: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let zoom = self.map_zoom;
        let tiles = osm_map::tiles(lat, long, zoom, osm_map::WIDTH, osm_map::HEIGHT);
        let button = |id: &'static str, label: &'static str, help: String, step: i8| {
            div()
                .id(id)
                .debug_selector(move || id.to_owned())
                .role(Role::Button)
                .aria_label(help)
                .w(px(24.))
                .h(px(24.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_sm()
                .bg(rgb(theme::PANEL))
                .border_1()
                .border_color(rgb(theme::LINE))
                .text_size(px(14.))
                .text_color(rgb(theme::INK))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(theme::LINE)))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.map_zoom = this
                        .map_zoom
                        .saturating_add_signed(step)
                        .clamp(osm_map::MIN_ZOOM, osm_map::MAX_ZOOM);
                    cx.notify();
                }))
        };
        let marker = 14.;
        let link = osm_map::osm_url(lat, long, zoom);
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .id("place-map")
                    .role(Role::Image)
                    .aria_label(tr("Map of %s").replace("%s", title))
                    .relative()
                    .w(px(osm_map::WIDTH as f32))
                    .h(px(osm_map::HEIGHT as f32))
                    .flex_none()
                    .overflow_hidden()
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(theme::LINE))
                    .bg(rgb(0xece8df))
                    .children(tiles.into_iter().filter_map(|t| {
                        let path = self.map_tiles.get(&t.id)?;
                        Some(
                            img(path.clone())
                                .absolute()
                                .left(px(t.left as f32))
                                .top(px(t.top as f32))
                                .w(px(osm_map::TILE as f32))
                                .h(px(osm_map::TILE as f32)),
                        )
                    }))
                    .child(
                        div()
                            .absolute()
                            .left(px(((osm_map::WIDTH - marker) / 2.) as f32))
                            .top(px(((osm_map::HEIGHT - marker) / 2.) as f32))
                            .w(px(marker as f32))
                            .h(px(marker as f32))
                            .rounded_full()
                            .bg(rgb(0xd1432f))
                            .border_2()
                            .border_color(rgb(0xffffff)),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(6.))
                            .right(px(6.))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(button("place-map-zoom-in", "+", tr("Zoom in"), 1))
                            .child(button("place-map-zoom-out", "−", tr("Zoom out"), -1)),
                    )
                    .child(
                        div()
                            .id("place-map-attribution")
                            .debug_selector(|| "place-map-attribution".to_owned())
                            .absolute()
                            .bottom_0()
                            .right_0()
                            .px_1()
                            .bg(gpui::rgba(0xffffffcc))
                            .text_size(px(10.))
                            .text_color(rgb(theme::INK))
                            .cursor_pointer()
                            .child(tr(osm_map::ATTRIBUTION))
                            .on_click(|_, _, cx| cx.open_url(osm_map::COPYRIGHT_URL)),
                    ),
            )
            .child(
                div()
                    .id("place-map-open")
                    .debug_selector(|| "place-map-open".to_owned())
                    .role(Role::Link)
                    .text_size(px(12.))
                    .text_color(rgb(theme::ACCENT))
                    .cursor_pointer()
                    .hover(|d| d.underline())
                    .child(tr("Open in OpenStreetMap"))
                    .on_click(move |_, _, cx| cx.open_url(&link)),
            )
            .into_any_element()
    }
}
