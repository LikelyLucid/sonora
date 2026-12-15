use std::cell::RefCell;
use std::rc::Rc;

use crate::chrome::Tool;
use gpui::prelude::*;
use gpui::{App, div};
use ui::{
    ActiveTheme as _, Button, Filter, FilterChange, Label, MenuItem, Mode, Picker, Popovers,
    RangeScrubber, RangeState, Sort, SortAxis, Text,
};

const FILTERS: &str = "filters";
const SORTS: &str = "sorts";
const VIEWS: &str = "view-toggle";

#[derive(Default)]
pub(crate) struct Sliders(RefCell<Vec<(&'static str, RangeState)>>);

impl Sliders {
    fn state(&self, key: &'static str) -> RangeState {
        let mut cache = self.0.borrow_mut();
        if let Some((_, state)) = cache.iter().find(|(known, _)| *known == key) {
            return state.clone();
        }

        let state = RangeState::new(key);
        cache.push((key, state.clone()));
        state
    }
}

pub(crate) fn sort_items(
    axes: Vec<SortAxis>,
    rank: impl Fn(&'static str, &mut App) + 'static,
) -> impl Iterator<Item = MenuItem> {
    let rank = Rc::new(rank);

    axes.into_iter().map(move |axis| {
        let key = axis.key;
        let rank = rank.clone();
        let arrow = axis
            .order
            .filter(|_| axis.directed)
            .map(|order| match order {
                Sort::Ascending => "icons/chevron-up.svg",
                Sort::Descending => "icons/chevron-down.svg",
            });

        MenuItem::new(key, axis.label)
            .selected(axis.order.is_some())
            .when_some(arrow, MenuItem::icon)
            .on_click(move |_, _, cx| rank(key, cx))
    })
}

pub(crate) fn sorts(
    group: &Popovers,
    axes: Vec<SortAxis>,
    rank: impl Fn(&'static str, &mut App) + 'static,
    cx: &App,
) -> Tool {
    let theme = *cx.theme();
    let sorted = axes.iter().any(|axis| axis.order.is_some());
    let picker = Picker::icon(SORTS, group, "icons/arrow-up-down.svg")
        .tooltip("tool-sort")
        .sticky()
        .tint(match sorted {
            true => theme.primary,
            false => theme.muted_foreground,
        })
        .items(sort_items(axes, rank));
    Tool::new(SORTS, picker)
}

pub(crate) fn filters(
    group: &Popovers,
    sliders: &Sliders,
    axes: Vec<Filter>,
    filter_fn: impl Fn(FilterChange, &mut App) + 'static,
    cx: &App,
) -> Tool {
    Tool::new(
        FILTERS,
        filter_picker(
            Picker::icon(FILTERS, group, "icons/funnel.svg").tooltip("tool-filters"),
            sliders,
            axes,
            filter_fn,
            cx,
        ),
    )
}

pub(crate) fn filter_picker(
    picker: Picker,
    sliders: &Sliders,
    axes: Vec<Filter>,
    filter_fn: impl Fn(FilterChange, &mut App) + 'static,
    cx: &App,
) -> Picker {
    let theme = *cx.theme();
    let narrowed = axes.iter().any(|axis| axis.narrowed());
    let filter_fn = Rc::new(filter_fn);

    let items = axes.iter().map(|axis| match axis {
        Filter::Range(axis) => {
            let key = axis.key;
            let unit = axis.unit;
            let copy = axis.clone();
            let filter_fn = filter_fn.clone();
            let state = sliders.state(key);

            MenuItem::new(key, axis.label.clone()).content(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .py_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(Label::new(axis.label.clone()).eyebrow())
                            .child(
                                Label::new(format!(
                                    "{} - {}",
                                    unit.say(axis.value.0),
                                    unit.say(axis.value.1)
                                ))
                                .spoken(gpui::SharedString::from(format!("{key}-range")))
                                .text_size(theme.text(Text::Small))
                                .text_color(theme.muted_foreground),
                            ),
                    )
                    .child(
                        RangeScrubber::new(&state, axis.share())
                            .name(axis.label.clone())
                            .values(unit.say(axis.value.0), unit.say(axis.value.1))
                            .stops(axis.stops())
                            .colors(theme.progress_bar, theme.muted, theme.foreground)
                            .on_change(move |share: &(f32, f32), _, cx| {
                                filter_fn(FilterChange::Range(key, copy.at(*share)), cx);
                            }),
                    ),
            )
        }
        Filter::Flag(axis) => {
            let key = axis.key;
            let on = axis.on;
            let filter_fn = filter_fn.clone();

            MenuItem::new(key, axis.label.clone())
                .selected(on)
                .on_click(move |_, _, cx| filter_fn(FilterChange::Flag(key, !on), cx))
        }
    });

    let reset = filter_fn.clone();

    picker
        .sticky()
        .width(Picker::WIDE)
        .tint(match narrowed {
            true => theme.primary,
            false => theme.muted_foreground,
        })
        .items(items)
        .item(MenuItem::separator("filters-end"))
        .item(
            MenuItem::new("filters-reset", i18n::t!("filter-reset"))
                .on_click(move |_, _, cx| reset(FilterChange::Reset, cx)),
        )
}

pub(crate) fn adjustments(group: &Popovers) -> Picker {
    Picker::icon(FILTERS, group, "icons/sliders-horizontal.svg")
        .name(format!(
            "{} / {}",
            i18n::t!("tool-filters"),
            i18n::t!("tool-sort")
        ))
        .item(MenuItem::new("filter-heading", i18n::t!("tool-filters")).disabled())
}

pub(crate) fn combined(
    picker: Picker,
    axes: Vec<SortAxis>,
    rank: impl Fn(&'static str, &mut App) + 'static,
) -> Tool {
    Tool::new(
        FILTERS,
        picker
            .item(MenuItem::separator("sort-start"))
            .item(MenuItem::new("sort-heading", i18n::t!("tool-sort")).disabled())
            .items(sort_items(axes, rank)),
    )
}

pub(crate) fn views(
    group: &Popovers,
    mode: Mode,
    shift: impl Fn(Mode, &mut App) + 'static,
) -> Tool {
    let next = match mode {
        Mode::List => Mode::Grid,
        Mode::Grid => Mode::List,
    };
    let group = group.clone();

    Tool::new(
        VIEWS,
        Button::new(VIEWS)
            .icon(next.icon())
            .tooltip(next.key())
            .small()
            .ghost()
            .on_click(move |_, _, cx| {
                group.close();
                shift(next, cx);
            }),
    )
}
