//! Stage 6 framework prototype on GPUI and gpui-component: a person list with search, the person sheet and an ancestor tree, read from a `.saga` tree. Throwaway code, no editing.
//!
//! Usage: `saga-proto-gpui <tree.saga>`. Measures and findings: `port/plans/etape-6-framework.md`.
//!
//! Environment switches:
//! - `SAGA_PROTO_BENCH=1`: run a scripted session (steady scroll, fling, search, navigation), print its measures and quit.
//! - `SAGA_PROTO_LAZY=1`: build the list without the events pass; lifespans are read for the visible rows only.
//! - `SAGA_PROTO_INDEX_ONLY=1`: build the list without any UI and print the time (the data layer alone).
//! - `SAGA_PROTO_TRACE=1`, `SAGA_PROTO_FONTDIAG=1`: traces used to find the missing text (see the plan).

mod data;

use std::ops::Range;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use gpui::{
    App, Bounds, Context, Entity, FontWeight, Hsla, SharedString, Window, WindowBounds,
    WindowOptions, div, point, prelude::*, px, rgb, size, uniform_list,
};
use gpui::{ScrollStrategy, UniformListScrollHandle};
use gpui_component::Root;
use gpui_component::input::{Input, InputEvent, InputState};
use saga_db::DbGeneric;

use data::{Index, Link, Sheet};

const BG: u32 = 0xf4f5f2;
const PANEL: u32 = 0xffffff;
const TEAL: u32 = 0x0f6a62;
const INK: u32 = 0x1d2521;
const MUTED: u32 = 0x6b7570;
const LINE: u32 = 0xdfe3de;
const MALE: u32 = 0x3b6ea8;
const FEMALE: u32 = 0xa8456b;
const ROW_H: f32 = 30.;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Sheet,
    Tree,
}

struct Bench {
    start: Instant,
    frames: Vec<Duration>,
    last: Option<Instant>,
    scroll_px: f32,
    phase: u32,
    report: Vec<String>,
}

struct SagaProto {
    path: PathBuf,
    db: Option<DbGeneric>,
    index: Option<Index>,
    filtered: Vec<usize>,
    search: Entity<InputState>,
    list_scroll: UniformListScrollHandle,
    current: Option<Sheet>,
    pedigree: Vec<Option<Link>>,
    history: Vec<String>,
    history_pos: usize,
    tab: Tab,
    status: String,
    lazy_lifespans: std::collections::HashMap<usize, SharedString>,
    bench: Option<Bench>,
    t0: Instant,
}

fn gender_color(g: i64) -> u32 {
    match g {
        1 => MALE,
        0 => FEMALE,
        _ => MUTED,
    }
}

impl SagaProto {
    fn new(
        path: PathBuf,
        t0: Instant,
        bench: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search a name or an ID"));
        cx.subscribe_in(
            &search,
            window,
            |this, state, ev: &InputEvent, _window, cx| {
                if let InputEvent::Change = ev {
                    let q = state.read(cx).value().to_lowercase();
                    this.filter(&q);
                    cx.notify();
                }
            },
        )
        .detach();

        // Read the tree away from the UI thread; the window shows at once.
        let load_path = path.clone();
        let lazy = std::env::var_os("SAGA_PROTO_LAZY").is_some();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let t = Instant::now();
            eprintln!("[trace] loading");
            let db = match data::open(&load_path) {
                Ok(db) => db,
                Err(e) => {
                    let _ = tx.send(Err(e));
                    return;
                }
            };
            let index = data::build_index(&db, lazy);
            let _ = tx.send(Ok::<_, String>((index, t.elapsed())));
        });
        cx.spawn(async move |this, cx| {
            let result = loop {
                match rx.try_recv() {
                    Ok(r) => break r,
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(Duration::from_millis(10))
                            .await
                    }
                    Err(_) => break Err("loader thread died".into()),
                }
            };
            this.update(cx, |this, cx| this.loaded(result, cx)).ok();
        })
        .detach();

        Self {
            path,
            db: None,
            index: None,
            filtered: Vec::new(),
            search,
            list_scroll: UniformListScrollHandle::new(),
            current: None,
            pedigree: Vec::new(),
            history: Vec::new(),
            history_pos: 0,
            tab: Tab::Sheet,
            status: "Opening the tree…".into(),
            lazy_lifespans: Default::default(),
            bench: bench.then(|| Bench {
                start: t0,
                frames: Vec::new(),
                last: None,
                scroll_px: 0.,
                phase: 0,
                report: Vec::new(),
            }),
            t0,
        }
    }

    fn loaded(&mut self, result: Result<(Index, Duration), String>, cx: &mut Context<Self>) {
        match result {
            Ok((index, took)) => {
                let t = Instant::now();
                self.db = data::open(&self.path).ok();
                let reopen = t.elapsed();
                self.status = format!(
                    "{} people — opened in {} ms",
                    index.rows.len(),
                    took.as_millis()
                );
                self.filtered = (0..index.rows.len()).collect();
                let first = index.rows.first().map(|r| r.handle.clone());
                self.index = Some(index);
                if let Some(b) = self.bench.as_mut() {
                    b.report.push(format!(
                        "tree_open_ms {} (index on a background thread)",
                        took.as_millis()
                    ));
                    b.report.push(format!(
                        "db_reopen_ui_thread_ms {:.1}",
                        reopen.as_secs_f64() * 1000.
                    ));
                    b.report.push(format!(
                        "tree_ready_since_main_ms {}",
                        self.t0.elapsed().as_millis()
                    ));
                }
                if let Some(h) = first {
                    self.go(&h, true);
                }
            }
            Err(e) => self.status = format!("Cannot open the tree: {e}"),
        }
        cx.notify();
    }

    fn filter(&mut self, q: &str) {
        let Some(index) = &self.index else { return };
        self.filtered = if q.is_empty() {
            (0..index.rows.len()).collect()
        } else {
            index
                .rows
                .iter()
                .enumerate()
                .filter(|(_, r)| r.key.contains(q))
                .map(|(i, _)| i)
                .collect()
        };
    }

    fn go(&mut self, handle: &str, record: bool) {
        let Some(db) = &self.db else { return };
        self.current = data::sheet(db, handle);
        self.pedigree = data::pedigree(db, handle, 4);
        if record {
            self.history
                .truncate(self.history_pos + usize::from(!self.history.is_empty()));
            self.history.push(handle.to_owned());
            self.history_pos = self.history.len() - 1;
        }
        if let (Some(index), Some(_)) = (&self.index, &self.current) {
            if let Some(row) = index.by_handle.get(handle) {
                if let Some(pos) = self.filtered.iter().position(|i| i == row) {
                    self.list_scroll.scroll_to_item(pos, ScrollStrategy::Center);
                }
            }
        }
    }

    fn back(&mut self) {
        if self.history_pos > 0 {
            self.history_pos -= 1;
            let h = self.history[self.history_pos].clone();
            self.go(&h, false);
        }
    }

    fn forward(&mut self) {
        if self.history_pos + 1 < self.history.len() {
            self.history_pos += 1;
            let h = self.history[self.history_pos].clone();
            self.go(&h, false);
        }
    }

    /// One step of the scripted session, run once per frame.
    fn bench_step(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(b) = self.bench.as_mut() else { return };
        if b.phase == 0 {
            eprintln!("[trace] first render {:?}", b.start.elapsed());
        }
        let now = Instant::now();
        if b.phase == 0 {
            b.report.push(format!(
                "first_frame_since_main_ms {}",
                b.start.elapsed().as_millis()
            ));
            b.phase = 1;
        }
        if self.index.is_none() {
            window.request_animation_frame();
            return;
        }
        match b.phase {
            1 => {
                // Scroll the full list at a steady 4,000 px/s for 6 s, one step per frame.
                if let Some(last) = b.last {
                    b.frames.push(now - last);
                    b.scroll_px += 4000. * (now - last).as_secs_f32();
                }
                b.last = Some(now);
                self.list_scroll
                    .0
                    .borrow()
                    .base_handle
                    .set_offset(point(px(0.), px(-b.scroll_px)));
                if b.frames.iter().sum::<Duration>() > Duration::from_secs(6) {
                    let mut f: Vec<f64> =
                        b.frames.iter().map(|d| d.as_secs_f64() * 1000.).collect();
                    f.sort_by(f64::total_cmp);
                    let pct = |p: f64| f[((f.len() - 1) as f64 * p) as usize];
                    let over = |ms: f64| f.iter().filter(|x| **x > ms).count();
                    b.report.push(format!(
                        "scroll frames {} p50_ms {:.2} p95_ms {:.2} p99_ms {:.2} max_ms {:.2} over_16.7ms {} over_33ms {} rows_scrolled {:.0}",
                        f.len(), pct(0.5), pct(0.95), pct(0.99), f[f.len() - 1], over(16.7), over(33.4), b.scroll_px / ROW_H
                    ));
                    b.frames.clear();
                    b.last = None;
                    b.phase = 10;
                }
            }
            10 => {
                // Fling: 60,000 px/s (about 33 new rows a frame at 60 Hz) for 6 s.
                if let Some(last) = b.last {
                    b.frames.push(now - last);
                    b.scroll_px += 60000. * (now - last).as_secs_f32();
                }
                b.last = Some(now);
                self.list_scroll
                    .0
                    .borrow()
                    .base_handle
                    .set_offset(point(px(0.), px(-b.scroll_px)));
                if b.frames.iter().sum::<Duration>() > Duration::from_secs(6) {
                    let mut f: Vec<f64> =
                        b.frames.iter().map(|d| d.as_secs_f64() * 1000.).collect();
                    f.sort_by(f64::total_cmp);
                    let pct = |p: f64| f[((f.len() - 1) as f64 * p) as usize];
                    let over = |ms: f64| f.iter().filter(|x| **x > ms).count();
                    b.report.push(format!(
                        "fling frames {} p50_ms {:.2} p95_ms {:.2} p99_ms {:.2} max_ms {:.2} over_16.7ms {} over_33ms {} rows_scrolled {:.0}",
                        f.len(), pct(0.5), pct(0.95), pct(0.99), f[f.len() - 1], over(16.7), over(33.4), b.scroll_px / ROW_H
                    ));
                    b.phase = 2;
                }
            }
            2 => {
                let mut out = Vec::new();
                for q in ["m", "ma", "mar", "mart", "martin", "I0500", ""] {
                    let t = Instant::now();
                    self.filter(&q.to_lowercase());
                    out.push(format!(
                        "'{q}'={}rows/{:.1}ms",
                        self.filtered.len(),
                        t.elapsed().as_secs_f64() * 1000.
                    ));
                }
                let b = self.bench.as_mut().unwrap();
                b.report.push(format!("search {}", out.join(" ")));
                // Walk 200 steps through relatives, building the sheet and the 4-generation pedigree each time.
                let t = Instant::now();
                let mut steps = 0;
                let mut worst = Duration::ZERO;
                for i in 0..200 {
                    let next = self.current.as_ref().and_then(|s| {
                        let mut c: Vec<&Link> = s
                            .father
                            .iter()
                            .chain(s.mother.iter())
                            .chain(s.siblings.iter())
                            .collect();
                        c.extend(
                            s.unions
                                .iter()
                                .flat_map(|u| u.spouse.iter().chain(u.children.iter())),
                        );
                        (!c.is_empty()).then(|| c[i % c.len()].handle.clone())
                    });
                    let Some(h) = next else { break };
                    let s = Instant::now();
                    self.go(&h, true);
                    worst = worst.max(s.elapsed());
                    steps += 1;
                }
                let b = self.bench.as_mut().unwrap();
                b.report.push(format!(
                    "navigate steps {steps} mean_ms {:.2} max_ms {:.2}",
                    t.elapsed().as_secs_f64() * 1000. / steps.max(1) as f64,
                    worst.as_secs_f64() * 1000.
                ));
                self.tab = Tab::Tree;
                b.phase = 3;
            }
            _ => {
                for line in &b.report {
                    println!("{line}");
                }
                cx.quit();
                return;
            }
        }
        window.request_animation_frame();
    }

    fn render_list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.current.as_ref().map(|s| s.handle.clone());
        div()
            .flex()
            .flex_col()
            .w(px(320.))
            .h_full()
            .bg(rgb(PANEL))
            .border_r_1()
            .border_color(rgb(LINE))
            .child(div().p_3().child(Input::new(&self.search)))
            .child(
                div()
                    .px_3()
                    .pb_2()
                    .text_xs()
                    .text_color(rgb(MUTED))
                    .child(format!("{} people", self.filtered.len())),
            )
            .child(
                uniform_list(
                    "people",
                    self.filtered.len(),
                    cx.processor(move |this, range: Range<usize>, _window, cx| {
                        let first = range.start;
                        let Some(index) = &this.index else {
                            return Vec::new();
                        };
                        let mut lifespans = Vec::new();
                        for i in range.clone() {
                            let r = this.filtered[i];
                            let row = &index.rows[r];
                            let text: SharedString = if !row.lifespan.is_empty()
                                || std::env::var_os("SAGA_PROTO_LAZY").is_none()
                            {
                                row.lifespan.clone().into()
                            } else if let Some(t) = this.lazy_lifespans.get(&r) {
                                t.clone()
                            } else {
                                let t: SharedString = this
                                    .db
                                    .as_ref()
                                    .map(|db| data::lifespan(db, &row.handle))
                                    .unwrap_or_default()
                                    .into();
                                this.lazy_lifespans.insert(r, t.clone());
                                t
                            };
                            lifespans.push(text);
                        }
                        let index = this.index.as_ref().unwrap();
                        range
                            .map(|i| {
                                let row = &index.rows[this.filtered[i]];
                                let selected = current.as_deref() == Some(row.handle.as_str());
                                let handle = row.handle.clone();
                                div()
                                    .id(i)
                                    .h(px(ROW_H))
                                    .px_3()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .text_sm()
                                    .cursor_pointer()
                                    .when(selected, |d| d.bg(rgb(0xdcebe8)))
                                    .hover(|d| d.bg(rgb(0xeef2ee)))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.go(&handle, true);
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .size(px(8.))
                                            .rounded_full()
                                            .bg(rgb(gender_color(row.gender))),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_color(rgb(INK))
                                            .child(format!("{}, {}", row.surname, row.given)),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(MUTED))
                                            .child(lifespans[i - first].clone()),
                                    )
                            })
                            .collect()
                    }),
                )
                .track_scroll(&self.list_scroll)
                .flex_1(),
            )
    }

    fn person_chip(
        &self,
        link: &Link,
        cx: &mut Context<Self>,
        id: SharedString,
    ) -> impl IntoElement {
        let handle = link.handle.clone();
        div()
            .id(id)
            .flex()
            .items_center()
            .gap_2()
            .px_3()
            .py_2()
            .rounded_md()
            .border_1()
            .border_color(rgb(LINE))
            .bg(rgb(PANEL))
            .cursor_pointer()
            .hover(|d| d.border_color(rgb(TEAL)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.go(&handle, true);
                cx.notify();
            }))
            .child(
                div()
                    .w(px(3.))
                    .h(px(28.))
                    .rounded_sm()
                    .bg(rgb(gender_color(link.gender))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(INK))
                            .child(link.name.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(MUTED))
                            .child(link.lifespan.clone()),
                    ),
            )
    }

    fn section(title: &str) -> gpui::Div {
        div()
            .mt_5()
            .mb_2()
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(TEAL))
            .child(title.to_uppercase())
    }

    fn render_sheet(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let Some(s) = &self.current else {
            return div()
                .p_8()
                .text_color(rgb(MUTED))
                .child(self.status.clone())
                .into_any_element();
        };
        let mut body = div()
            .id("sheet")
            .flex_1()
            .h_full()
            .overflow_y_scroll()
            .p_8()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(
                        div()
                            .size(px(64.))
                            .rounded_full()
                            .bg(rgb(0xe3e8e3))
                            .border_2()
                            .border_color(rgb(gender_color(s.gender))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_2xl()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(INK))
                                    .child(format!("{} {}", s.given, s.surname)),
                            )
                            .child(
                                div()
                                    .mt_1()
                                    .px_2()
                                    .rounded_sm()
                                    .bg(rgb(0xe3ece9))
                                    .text_xs()
                                    .text_color(rgb(TEAL))
                                    .child(s.gramps_id.clone()),
                            ),
                    ),
            )
            .child(Self::section("Events"));
        let mut events = div()
            .flex()
            .flex_col()
            .rounded_md()
            .border_1()
            .border_color(rgb(LINE))
            .bg(rgb(PANEL));
        for (i, e) in s.events.iter().enumerate() {
            events = events.child(
                div()
                    .flex()
                    .gap_4()
                    .px_4()
                    .py_2()
                    .when(i > 0, |d| d.border_t_1().border_color(rgb(LINE)))
                    .text_sm()
                    .child(
                        div()
                            .w(px(110.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(INK))
                            .child(e.kind.clone()),
                    )
                    .child(div().w(px(150.)).text_color(rgb(INK)).child(e.date.clone()))
                    .child(
                        div()
                            .flex_1()
                            .text_color(rgb(MUTED))
                            .child(format!("{} {}", e.place, e.description)),
                    ),
            );
        }
        body = body.child(events).child(Self::section("Parents"));
        let mut parents = div().flex().gap_3();
        for (n, p) in [&s.father, &s.mother].into_iter().flatten().enumerate() {
            parents = parents.child(self.person_chip(p, cx, format!("parent-{n}").into()));
        }
        body = body.child(parents);
        if !s.siblings.is_empty() {
            let mut sib = div().flex().flex_wrap().gap_3();
            for (n, p) in s.siblings.iter().enumerate() {
                sib = sib.child(self.person_chip(p, cx, format!("sib-{n}").into()));
            }
            body = body.child(Self::section("Siblings")).child(sib);
        }
        for (u, union) in s.unions.iter().enumerate() {
            let mut block = div()
                .flex()
                .flex_col()
                .gap_2()
                .p_3()
                .rounded_md()
                .bg(rgb(0xeaeee9));
            block = block.child(
                div()
                    .text_xs()
                    .text_color(rgb(MUTED))
                    .child(union.kind.clone()),
            );
            if let Some(sp) = &union.spouse {
                block = block.child(self.person_chip(sp, cx, format!("sp-{u}").into()));
            }
            let mut kids = div().flex().flex_wrap().gap_2().pl_6();
            for (n, c) in union.children.iter().enumerate() {
                kids = kids.child(self.person_chip(c, cx, format!("ch-{u}-{n}").into()));
            }
            body = body
                .child(Self::section(&format!("Family {}", u + 1)))
                .child(block.child(kids));
        }
        body.into_any_element()
    }

    fn render_tree(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        // Four generations left to right; slot n of generation g sits at row (2k+1) of 2^(4-g) rows.
        let (bw, bh, gap_x, total_h) = (200., 48., 60., 640.);
        let mut canvas = div().relative().w(px(4. * (bw + gap_x))).h(px(total_h));
        for (n, slot) in self.pedigree.iter().enumerate().skip(1) {
            let g = usize::BITS - 1 - n.leading_zeros();
            let k = n - (1 << g);
            let rows = 1usize << g;
            let cy = total_h * (2 * k + 1) as f32 / (2 * rows) as f32;
            let x = g as f32 * (bw + gap_x);
            if g > 0 {
                // Elbow line to the child box.
                let child_cy = total_h * (2 * (k / 2) + 1) as f32 / rows as f32;
                let mid = x - gap_x / 2.;
                canvas = canvas
                    .child(
                        div()
                            .absolute()
                            .left(px(mid))
                            .top(px(cy.min(child_cy)))
                            .w(px(1.5))
                            .h(px((cy - child_cy).abs()))
                            .bg(rgb(0xb9c2bc)),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(mid))
                            .top(px(cy))
                            .w(px(gap_x / 2.))
                            .h(px(1.5))
                            .bg(rgb(0xb9c2bc)),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(x - gap_x))
                            .top(px(child_cy))
                            .w(px(gap_x / 2.))
                            .h(px(1.5))
                            .bg(rgb(0xb9c2bc)),
                    );
            }
            let boxed = match slot {
                Some(l) => {
                    let handle = l.handle.clone();
                    div()
                        .id(SharedString::from(format!("anc-{n}")))
                        .cursor_pointer()
                        .bg(rgb(PANEL))
                        .border_1()
                        .border_color(rgb(if n == 1 { TEAL } else { LINE }))
                        .hover(|d| d.border_color(rgb(TEAL)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.go(&handle, true);
                            cx.notify();
                        }))
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .top_0()
                                .bottom_0()
                                .w(px(3.))
                                .bg(rgb(gender_color(l.gender))),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(INK))
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .child(l.name.clone()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(MUTED))
                                .child(l.lifespan.clone()),
                        )
                }
                None => div()
                    .id(SharedString::from(format!("anc-{n}")))
                    .border_1()
                    .border_dashed()
                    .border_color(rgb(LINE))
                    .text_xs()
                    .text_color(rgb(MUTED))
                    .child("Unknown"),
            };
            canvas = canvas.child(
                boxed
                    .absolute()
                    .left(px(x))
                    .top(px(cy - bh / 2.))
                    .w(px(bw))
                    .h(px(bh))
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .flex()
                    .flex_col()
                    .justify_center(),
            );
        }
        div()
            .id("tree")
            .flex_1()
            .h_full()
            .overflow_scroll()
            .p_8()
            .child(canvas)
            .into_any_element()
    }
}

impl Render for SagaProto {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.bench_step(window, cx);
        if std::env::var_os("SAGA_PROTO_FONTDIAG").is_some() && self.index.is_some() {
            let ts = window.text_system().clone();
            eprintln!(
                "[diag] fonts installed: {} {:?}",
                ts.all_font_names().len(),
                ts.all_font_names().iter().take(5).collect::<Vec<_>>()
            );
            let id = ts.resolve_font(&window.text_style().font());
            eprintln!(
                "[diag] resolved {:?} -> {:?}",
                window.text_style().font_family,
                ts.get_font_for_id(id).map(|f| f.family)
            );
            let style = window.text_style();
            eprintln!(
                "[diag] text style family={:?} size={:?} color={:?}",
                style.font_family, style.font_size, style.color
            );
            let line = ts.shape_line("Hello Saga".into(), px(14.), &[style.to_run(10)], None);
            eprintln!(
                "[diag] shaped width={:?} glyph runs={}",
                line.width,
                line.runs.len()
            );
            if std::env::var_os("SAGA_PROTO_FONTDIAG_STAY").is_none() {
                cx.quit();
            }
        }
        if std::env::var_os("SAGA_PROTO_TRACE").is_some() {
            eprintln!(
                "[trace] render loaded={} rows={} current={:?}",
                self.index.is_some(),
                self.filtered.len(),
                self.current.as_ref().map(|s| s.given.clone())
            );
        }
        let tab_button = |label: &'static str, tab: Tab, active: bool, cx: &mut Context<Self>| {
            div()
                .id(label)
                .px_3()
                .py_1()
                .rounded_md()
                .text_sm()
                .cursor_pointer()
                .when(active, |d| d.bg(rgb(TEAL)).text_color(gpui::white()))
                .when(!active, |d| {
                    d.text_color(rgb(INK)).hover(|d| d.bg(rgb(0xe3e8e3)))
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.tab = tab;
                    cx.notify();
                }))
                .child(label)
        };
        let nav_button =
            |label: &'static str, enabled: bool, back: bool, cx: &mut Context<Self>| {
                div()
                    .id(label)
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .text_sm()
                    .text_color(if enabled {
                        Hsla::from(rgb(INK))
                    } else {
                        Hsla::from(rgb(0xb9c2bc))
                    })
                    .when(enabled, |d| {
                        d.cursor_pointer().hover(|d| d.bg(rgb(0xe3e8e3)))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if back {
                            this.back()
                        } else {
                            this.forward()
                        }
                        cx.notify();
                    }))
                    .child(label)
            };
        let can_back = self.history_pos > 0;
        let can_fwd = self.history_pos + 1 < self.history.len();
        let toolbar = div()
            .flex()
            .items_center()
            .gap_2()
            .h(px(48.))
            .px_4()
            .border_b_1()
            .border_color(rgb(LINE))
            .bg(rgb(PANEL))
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(TEAL))
                    .mr_4()
                    .child("Saga"),
            )
            .child(nav_button("◀", can_back, true, cx))
            .child(nav_button("▶", can_fwd, false, cx))
            .child(div().w(px(16.)))
            .child(tab_button("Person", Tab::Sheet, self.tab == Tab::Sheet, cx))
            .child(tab_button("Tree", Tab::Tree, self.tab == Tab::Tree, cx))
            .child(div().flex_1())
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(MUTED))
                    .child(self.status.clone()),
            );
        let main = match self.tab {
            Tab::Sheet => self.render_sheet(cx),
            Tab::Tree => self.render_tree(cx),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(BG))
            .child(toolbar)
            .when(std::env::var_os("SAGA_PROTO_FONTDIAG").is_some(), |d| {
                d.child(
                    gpui::canvas(
                        |_, _, _| (),
                        |bounds, _, window, cx| {
                            let style = window.text_style();
                            let line = window.text_system().shape_line(
                                "Glyph test".into(),
                                px(14.),
                                &[style.to_run(10)],
                                None,
                            );
                            let r = line.paint(
                                bounds.origin,
                                px(20.),
                                gpui::TextAlign::Left,
                                None,
                                window,
                                cx,
                            );
                            eprintln!("[diag] paint result {r:?} scale={}", window.scale_factor());
                        },
                    )
                    .h(px(20.))
                    .w(px(200.)),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_1()
                    .overflow_hidden()
                    .child(self.render_list(cx))
                    .child(main),
            )
    }
}

fn main() {
    let t0 = Instant::now();
    let path = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            eprintln!("usage: saga-proto-gpui <tree.saga>");
            std::process::exit(2);
        });
    let bench = std::env::var_os("SAGA_PROTO_BENCH").is_some();
    if std::env::var_os("SAGA_PROTO_INDEX_ONLY").is_some() {
        // Data layer alone, on the main thread, no UI: what the framework adds or not.
        let t = Instant::now();
        let db = data::open(&path).expect("open");
        let index = data::build_index(&db, std::env::var_os("SAGA_PROTO_LAZY").is_some());
        println!(
            "index_only rows {} ms {}",
            index.rows.len(),
            t.elapsed().as_millis()
        );
        return;
    }
    gpui_platform::application().run(move |cx: &mut App| {
        eprintln!("[trace] app running {:?}", t0.elapsed());
        gpui_component::init(cx);
        let bounds = Bounds::centered(None, size(px(1280.), px(820.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |window, cx| {
                let view = cx.new(|cx| SagaProto::new(path.clone(), t0, bench, window, cx));
                cx.new(|cx| Root::new(view, window, cx))
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
